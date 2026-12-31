use super::clip::{clip, is_outside};
use super::command::{Command, Matrix, MatrixMode, ONE, Primitive};
use super::shell::{Plan, Shell};
use super::sketch::Sketch;
use super::viewpoint::Viewpoint;
use crate::flat::{HEIGHT, WIDTH};

/// The hardware has room for no more polygons and vertices than this.
pub(super) const POLYGON_LIMIT: usize = 2048;
pub(super) const VERTEX_LIMIT: usize = 6144;
/// The largest distance that the hardware can tell apart from others.
pub(super) const FARTHEST: i32 = 0xff_ffff;

/// A corner of a polygon.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Vertex {
    /// Position in the visible space, with the distance from the viewer last.
    pub place: [i32; 4],
    /// Components of the colour, with 12 bits after the point.
    pub colour: [i32; 3],
    /// Components of the colour as they are drawn, with four bits after the point.
    pub shade: [i32; 3],
    /// Point of the texture, in sixteenths.
    pub texture: [i32; 2],
    /// Whether clipping made this vertex.
    pub clipped: bool,
    /// Position on the screen.
    pub screen: [i32; 2],
    /// Distance, scaled so that those of the polygon fit into 16 bits.
    pub distance: i32,
    /// Distance as it is compared with that of other polygons.
    pub depth: i32,
}

impl Vertex {
    /// Returns the colour as it is drawn, with four bits after the point.
    fn drawn_colour(&self) -> [i32; 3] {
        shade(self.colour.map(|part| part >> 12))
    }
}

/// How lights are worked out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Lighting {
    /// As in the hardware, with its rounding.
    #[default]
    Hardware,
    /// Without steps, so that nothing flickers while it turns.
    Even,
}

/// Attributes of a polygon, as the hardware packs them.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Attributes(pub u32);

impl Attributes {
    pub fn is_lit(self, light: usize) -> bool {
        self.0 >> light & 1 != 0
    }

    pub fn shows_back(self) -> bool {
        self.0 & 0x40 != 0
    }

    pub fn shows_front(self) -> bool {
        self.0 & 0x80 != 0
    }

    /// Whether the texture replaces the colour, instead of being multiplied with it.
    pub fn is_decal(self) -> bool {
        self.0 & 0x10 != 0
    }

    /// Whether the table of shades adds highlights.
    pub fn is_highlight(self) -> bool {
        self.0 & 0x30 == 0x20
    }

    /// Whether translucent pixels change the depth.
    pub fn sets_depth(self) -> bool {
        self.0 & 0x800 != 0
    }

    pub fn crosses_far_end(self) -> bool {
        self.0 & 0x1000 != 0
    }

    /// Whether it is drawn over pixels of about the same depth only.
    pub fn is_overlay(self) -> bool {
        self.0 & 0x4000 != 0
    }

    /// Whether fog can cover it.
    pub fn has_fog(self) -> bool {
        self.0 & 0x8000 != 0
    }

    pub fn alpha(self) -> u8 {
        (self.0 >> 16 & 31) as u8
    }

    pub fn group(self) -> u8 {
        (self.0 >> 24 & 63) as u8
    }
}

/// A polygon, ready to be drawn.
#[derive(Debug, Clone)]
pub(super) struct Polygon {
    pub vertices: Vec<Vertex>,
    pub attributes: Attributes,
    pub texture: u32,
    pub palette: u16,
    /// The part of the screen that the polygon is in.
    pub viewport: Viewport,
    pub is_front: bool,
    /// The highest and the lowest vertex.
    pub ends: [usize; 2],
    /// The vertices before clipping, if it has changed them.
    uncut: Vec<Vertex>,
}

impl Polygon {
    /// Returns the vertices before clipping.
    pub fn whole(&self) -> &[Vertex] {
        if self.uncut.is_empty() {
            &self.vertices
        } else {
            &self.uncut
        }
    }

    /// Returns the first line, and the one after the last.
    pub fn lines(&self) -> [i32; 2] {
        self.ends.map(|end| self.vertices[end].screen[1])
    }

    pub fn is_translucent(&self) -> bool {
        is_translucent(self.attributes.0, self.texture)
    }
}

/// Tells whether each point of a texture has an alpha of its own.
pub(super) fn has_varied_alpha(texture: u32) -> bool {
    matches!(texture >> 26 & 7, 1 | 6)
}

/// Tells whether polygons with some attributes and a texture cover what is behind them in part.
pub(super) fn is_translucent(attributes: u32, texture: u32) -> bool {
    has_varied_alpha(texture) || (1..31).contains(&Attributes(attributes).alpha())
}

/// The part of the screen that the visible space is shown in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Viewport {
    /// Its left column and its first line.
    pub starts: [u32; 2],
    /// Its width and height.
    pub extents: [u32; 2],
}

impl Viewport {
    pub fn is_whole_screen(&self) -> bool {
        self.starts == [0; 2] && self.extents == [WIDTH as u32, HEIGHT as u32]
    }

    /// Returns its width for a height of one.
    fn aspect(&self) -> f64 {
        let [width, height] = self.extents.map(f64::from);
        width / height
    }

    /// Creates one from its left, lower, right, and upper end. Lines are counted from below.
    fn new(ends: [u8; 4]) -> Self {
        let [left, bottom, right, top] = ends.map(u32::from);
        let [bottom, top] = [bottom, top].map(|line| 191_u32.wrapping_sub(line) & 255);

        Self {
            starts: [left, top],
            extents: [
                (right + 1).wrapping_sub(left) & 511,
                (bottom + 1).wrapping_sub(top) & 255,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Light {
    /// Where it shines, before any rounding, with 12 bits after the point.
    exact: [i32; 3],
    direction: [i32; 3],
    /// How narrow highlights are.
    sharpness: i32,
    colour: [i32; 3],
}

#[derive(Debug, Clone, Copy, Default)]
struct Material {
    diffuse: [i32; 3],
    ambient: [i32; 3],
    specular: [i32; 3],
    emission: [i32; 3],
}

/// Turns commands into polygons on the screen.
#[derive(Debug, Clone)]
pub struct Geometry {
    mode: MatrixMode,
    pub(super) projection: Matrix,
    saved_projection: Matrix,
    texture_matrix: Matrix,
    saved_texture: Matrix,
    pub(super) position: Matrix,
    pub(super) direction: Matrix,
    /// Turns corners into places in the visible space, until one of its parts changes.
    whole: Option<Matrix>,
    /// Where the scene is seen from, if not from its own camera.
    viewpoint: Option<Viewpoint>,
    slots: [[Matrix; 2]; 32],
    slot: u8,

    pub(super) lighting: Lighting,
    /// Whether only the state matters, and no polygons.
    is_blind: bool,
    lights: [Light; 4],
    material: Material,
    pub(super) viewport: Viewport,

    pub(super) corner: [i16; 3],
    pub(super) colour: [i32; 3],
    /// The same colour as it is drawn, with four bits after the point.
    pub(super) shade: [i32; 3],
    pub(super) texture_point: [i32; 2],
    next_attributes: Attributes,
    pub(super) attributes: Attributes,
    pub(super) texture: u32,
    pub(super) palette: u16,

    primitive: Primitive,
    pending: Vec<Vertex>,
    /// Number of polygons since the group started.
    pub(super) group_count: usize,
    /// The last polygon, if the next one of the strip can share its vertices.
    pub(super) neighbour: Option<usize>,

    pub(super) vertex_count: usize,
    pub(super) polygon_count: usize,
    pub(super) building: Vec<Polygon>,
    /// Takes the polygons if they are for a graphics card.
    pub(super) sketch: Option<Sketch>,
    pub(super) shown: Vec<Polygon>,
}

impl Default for Geometry {
    fn default() -> Self {
        Self {
            mode: MatrixMode::Projection,
            projection: Matrix::IDENTITY,
            saved_projection: Matrix::IDENTITY,
            texture_matrix: Matrix::IDENTITY,
            saved_texture: Matrix::IDENTITY,
            position: Matrix::IDENTITY,
            direction: Matrix::IDENTITY,
            whole: None,
            viewpoint: None,
            slots: [[Matrix::IDENTITY; 2]; 32],
            slot: 0,
            lighting: Lighting::default(),
            is_blind: false,
            lights: [Light::default(); 4],
            material: Material::default(),
            viewport: Viewport::new([0, 0, 255, 191]),
            corner: [0; 3],
            colour: [0; 3],
            shade: [0; 3],
            texture_point: [0; 2],
            next_attributes: Attributes::default(),
            attributes: Attributes::default(),
            texture: 0,
            palette: 0,
            primitive: Primitive::Triangles,
            pending: Vec::new(),
            group_count: 0,
            neighbour: None,
            vertex_count: 0,
            polygon_count: 0,
            building: Vec::new(),
            sketch: None,
            shown: Vec::new(),
        }
    }
}

impl Geometry {
    /// Chooses where the scene is seen from, if not from its own camera.
    pub(super) fn look_from(&mut self, viewpoint: Option<Viewpoint>) {
        self.viewpoint = viewpoint;
        self.whole = None;
    }

    /// Carries out commands whose polygons nobody needs, so that later ones continue from there.
    pub(super) fn skim(&mut self, commands: &[Command]) {
        self.is_blind = true;
        for command in commands {
            self.run(command);
        }
        self.is_blind = false;
    }

    /// Carries out a command.
    pub fn run(&mut self, command: &Command) {
        match *command {
            Command::Nothing | Command::Name(_) | Command::End => {}
            Command::Mode(mode) => self.mode = mode,
            Command::Pop(count) => self.pop(count),
            Command::Store(slot) => self.store(slot),
            Command::Restore(slot) => self.restore(slot),
            Command::Load(ref matrix) => self.change(|_| **matrix),
            Command::Multiply(ref matrix) => self.change(|old| matrix.then(old)),
            Command::Scale(scale) => self.scale(scale),
            Command::Colour(colour) => self.paint(components(colour.into())),
            Command::Normal(normal) => match self.lighting {
                Lighting::Hardware => self.light(normal),
                Lighting::Even => self.light_evenly(normal),
            },
            Command::TexturePoint(point) => self.texture_point = point.map(i32::from),
            Command::Vertex(corner) => {
                for (old, new) in self.corner.iter_mut().zip(corner) {
                    *old = new.unwrap_or(*old);
                }
                self.add_vertex();
            }
            Command::VertexBy(distance) => {
                for (old, change) in self.corner.iter_mut().zip(distance) {
                    *old = old.wrapping_add(change);
                }
                self.add_vertex();
            }
            Command::Attributes(attributes) => self.next_attributes = Attributes(attributes),
            Command::Texture(texture) => self.texture = texture,
            Command::TexturePalette(palette) => self.palette = palette,
            Command::DiffuseAmbient(colours) => {
                self.material.diffuse = components(colours);
                self.material.ambient = components(colours >> 16);
                if colours & 0x8000 != 0 {
                    self.paint(self.material.diffuse);
                }
            }
            Command::SpecularEmission(colours) => {
                self.material.specular = components(colours);
                self.material.emission = components(colours >> 16);
            }
            Command::LightDirection(light, direction) => self.aim(light, direction),
            Command::LightColour(light, colour) => {
                self.lights[usize::from(light)].colour = components(colour.into());
            }
            Command::Begin(primitive) => {
                self.primitive = primitive;
                self.attributes = self.next_attributes;
                self.pending.clear();
                self.group_count = 0;
                self.neighbour = None;
            }
            Command::Shell(ref shell) => self.run_shell(shell),
            Command::Swap => self.swap(),
            Command::Viewport(viewport) => {
                self.viewport = Viewport::new(viewport);
                self.whole = None;
            }
        }
    }

    fn run_shell(&mut self, shell: &Shell) {
        if self.is_blind {
            shell.outcome().iter().for_each(|command| self.run(command));
            return;
        }

        // From another viewpoint, too much of a surface can be out of sight.
        let plan = shell.plan.as_ref().filter(|_| self.viewpoint.is_none());
        if let Some(plan) = plan
            && let Some(mut sketch) = self.sketch.take()
        {
            if self.misses(plan) {
                self.skim(shell.outcome());
                self.sketch = Some(sketch);
                return;
            }

            self.draw_plan(plan, &mut sketch);
            self.sketch = Some(sketch);
            return;
        }

        shell
            .commands()
            .iter()
            .for_each(|command| self.run(command));
    }

    /// Tells whether a surface is out of view as a whole.
    fn misses(&mut self, plan: &Plan) -> bool {
        self.run(&Command::Restore(plan.slot));
        let whole = self.position.then(&self.projection);
        let places = plan.hull().map(|corner| {
            let [x, y, z] = corner.map(i64::from);
            whole.apply([x, y, z, ONE.into()])
        });

        is_outside(places.into_iter())
    }

    fn change(&mut self, change: impl Fn(&Matrix) -> Matrix) {
        self.whole = None;
        match self.mode {
            MatrixMode::Projection => self.projection = change(&self.projection),
            MatrixMode::Texture => self.texture_matrix = change(&self.texture_matrix),
            MatrixMode::Position => self.position = change(&self.position),
            MatrixMode::PositionAndDirection => {
                self.position = change(&self.position);
                self.direction = change(&self.direction);
            }
        }
    }

    fn scale(&mut self, scale: [i32; 3]) {
        let mut matrix = Matrix::IDENTITY;
        for (at, factor) in scale.into_iter().enumerate() {
            matrix.0[at][at] = factor;
        }

        let direction = self.direction;
        self.change(|old| matrix.then(old));
        self.direction = direction;
    }

    fn pop(&mut self, count: i8) {
        self.whole = None;
        match self.mode {
            MatrixMode::Projection => self.projection = self.saved_projection,
            MatrixMode::Texture => self.texture_matrix = self.saved_texture,
            MatrixMode::Position | MatrixMode::PositionAndDirection => {
                self.slot = self.slot.wrapping_add_signed(count.wrapping_neg()) & 63;
                self.restore(self.slot & 31);
            }
        }
    }

    fn store(&mut self, slot: u8) {
        match self.mode {
            MatrixMode::Projection => self.saved_projection = self.projection,
            MatrixMode::Texture => self.saved_texture = self.texture_matrix,
            MatrixMode::Position | MatrixMode::PositionAndDirection => {
                self.slots[usize::from(slot)] = [self.position, self.direction];
            }
        }
    }

    fn restore(&mut self, slot: u8) {
        self.whole = None;
        match self.mode {
            MatrixMode::Projection => self.projection = self.saved_projection,
            MatrixMode::Texture => self.texture_matrix = self.saved_texture,
            MatrixMode::Position | MatrixMode::PositionAndDirection => {
                [self.position, self.direction] = self.slots[usize::from(slot)];
            }
        }
    }

    /// Turns a direction by the current matrix, without dropping the bits after the point.
    fn turn(&self, direction: [i16; 3]) -> [i32; 3] {
        std::array::from_fn(|column| {
            (0..3).fold(0_i32, |sum, row| {
                let part = i32::from(direction[row]).wrapping_mul(self.direction.0[row][column]);
                sum.wrapping_add(part)
            })
        })
    }

    fn aim(&mut self, light: u8, direction: [i16; 3]) {
        let turned = self.turn(direction);
        let light = &mut self.lights[usize::from(light)];

        light.exact = turned;
        light.direction = turned.map(|part| eleven_bits(-(part >> 12)));
        light.sharpness = match 0x200 - eleven_bits(turned[2] >> 12) {
            0 => 0,
            divisor => (1 << 18) / divisor,
        };
    }

    /// Sets the colour of the next vertices.
    fn paint(&mut self, colour: [i32; 3]) {
        self.colour = colour;
        self.shade = shade(colour);
    }

    /// Sets the colour of the next vertices from the lights.
    fn light(&mut self, normal: [i16; 3]) {
        let normal = self.turn(normal).map(|part| eleven_bits(part >> 12));
        let mut sums = self.material.emission.map(|part| part << 14);

        for (at, light) in self.lights.iter().enumerate() {
            if !self.attributes.is_lit(at) {
                continue;
            }

            let facing: i32 = (0..3)
                .map(|at| (light.direction[at] * normal[at]) >> 9)
                .sum();
            let (diffuse, shine) = if facing > 0 {
                (
                    eleven_bits(facing),
                    shine(facing + normal[2], light.sharpness),
                )
            } else {
                (0, 0)
            };

            for (at, sum) in sums.iter_mut().enumerate() {
                let reflected =
                    self.material.specular[at] * shine + (self.material.ambient[at] << 9);
                *sum += (self.material.diffuse[at] * light.colour[at] * diffuse) & 0xf_ffff;
                *sum += reflected * light.colour[at];
            }
        }

        self.paint(sums.map(|sum| (sum >> 14).min(31)));
    }

    /// Sets the colour of the next vertices from the lights, without rounding it.
    ///
    /// The hardware shows a highlight in full as soon as the light reaches a corner, and drops it
    /// where it would be brightest. Here it grows with the light, and stays.
    fn light_evenly(&mut self, normal: [i16; 3]) {
        /// How far a corner faces the light when its highlight has grown to its full strength.
        const DAWN: f64 = 32.0;
        /// The number that stands for one in directions, and in the strength of lights.
        const WHOLE: f64 = 512.0;
        const BRIGHTEST: f64 = 511.0;

        let exact = |parts: [i32; 3]| parts.map(|part| f64::from(part) / 4096.0);
        let normal = exact(self.turn(normal));
        let mut sums = [0.0; 3];

        for (at, light) in self.lights.iter().enumerate() {
            if !self.attributes.is_lit(at) {
                continue;
            }

            let direction = exact(light.exact);
            let facing: f64 = (0..3).map(|at| -direction[at] * normal[at] / WHOLE).sum();
            let diffuse = facing.max(0.0);
            let mirrored = (facing + normal[2]).clamp(-2.0 * WHOLE, 2.0 * WHOLE);
            let divisor = WHOLE - direction[2];
            let shine = if divisor > 0.0 {
                (mirrored * mirrored / divisor - WHOLE).clamp(0.0, BRIGHTEST)
            } else {
                0.0
            };
            let shine = shine * (diffuse / DAWN).min(1.0);

            for (at, sum) in sums.iter_mut().enumerate() {
                let [diffuse_part, ambient, specular, colour] = [
                    self.material.diffuse[at],
                    self.material.ambient[at],
                    self.material.specular[at],
                    light.colour[at],
                ]
                .map(f64::from);
                let reflected = diffuse_part * diffuse + specular * shine + ambient * WHOLE;
                *sum += reflected * colour / f64::from(1 << 14);
            }
        }

        let sums: [f64; 3] = std::array::from_fn(|at| {
            // The hardware drops what is less than a whole number, which is half of one on average.
            let sum = (sums[at] - 0.5).max(sums[at] / 2.0);
            (sum + f64::from(self.material.emission[at])).min(31.0)
        });
        self.colour = sums.map(|sum| sum as i32);
        // Whole numbers become the same as in the hardware.
        self.shade = sums.map(|sum| (sum * 32.0).min(sum * 16.0 + 15.0) as i32);
    }

    fn add_vertex(&mut self) {
        if self.is_blind {
            return;
        }

        let corner = self.corner.map(i64::from);
        let [position, projection] = [&self.position, &self.projection];
        let aspect = self.viewport.aspect();
        let whole = self.whole.get_or_insert_with(|| match &self.viewpoint {
            Some(viewpoint) => viewpoint.look(position, projection, aspect),
            None => position.then(projection),
        });

        let mut place = whole.apply([corner[0], corner[1], corner[2], ONE.into()]);
        if self.viewpoint.is_some() {
            // Skies end right before the far end, and would lose their other side.
            place[2] = place[2].min(place[3]);
        }

        self.pending.push(Vertex {
            place,
            colour: self.colour.map(|part| (part << 12) + 0xfff),
            shade: self.shade,
            texture: self.texture_point,
            ..Vertex::default()
        });

        let needed = match self.primitive {
            Primitive::Triangles | Primitive::TriangleStrip => 3,
            Primitive::Quads | Primitive::QuadStrip => 4,
        };
        if self.pending.len() < needed {
            return;
        }

        let mut corners = [Vertex::default(); 4];
        let corners = &mut corners[..needed];
        corners.copy_from_slice(&self.pending);
        match self.primitive {
            Primitive::Triangles | Primitive::Quads => self.pending.clear(),
            Primitive::TriangleStrip => {
                self.pending.remove(0);
                if self.group_count % 2 == 1 {
                    corners.swap(0, 1);
                }
            }
            Primitive::QuadStrip => {
                self.pending.drain(..2);
                corners.swap(2, 3);
            }
        }

        self.neighbour = self.add_polygon(corners);
        if let (Some(sketch), Some(number)) = (&mut self.sketch, self.neighbour) {
            sketch.add(number, &self.building[number]);
        }
        self.group_count += 1;
    }

    /// Adds a polygon if any of it is visible.
    ///
    /// Returns its number if the next polygon of a strip can share its vertices.
    fn add_polygon(&mut self, corners: &mut [Vertex]) -> Option<usize> {
        let facing = facing([0, 1, 2].map(|at| &corners[at].place));
        if self.hides(facing) {
            return None;
        }

        let kept = self.share_vertices(corners);
        self.keep_polygon(corners, kept, facing)
    }

    /// Tells whether polygons that face in a direction are left out.
    pub(super) fn hides(&self, facing: i64) -> bool {
        (facing < 0 && !self.attributes.shows_front())
            || (facing > 0 && !self.attributes.shows_back())
    }

    /// Takes the vertices that a polygon of a strip has in common with the last one from there, and
    /// returns how many there are.
    pub(super) fn share_vertices(&self, corners: &mut [Vertex]) -> usize {
        let Some(shared) = self.shared_vertices(corners.len()) else {
            return 0;
        };

        corners[..shared.len()].copy_from_slice(&shared);
        shared.len()
    }

    /// Adds a polygon that faces the viewer if any of it is visible, and returns its number.
    ///
    /// The first `kept` of its corners come from the last one.
    pub(super) fn keep_polygon(
        &mut self,
        corners: &[Vertex],
        kept: usize,
        facing: i64,
    ) -> Option<usize> {
        let whole = corners.len();
        let mut vertices = clip(corners, kept, self.attributes.crosses_far_end());
        let is_full = self.polygon_count >= POLYGON_LIMIT
            || self.vertex_count + vertices.len() > VERTEX_LIMIT;
        // Scenes are only sure to fit, and to be near enough, as their own cameras see them.
        let is_lost = match self.viewpoint {
            Some(_) => vertices.iter().any(|vertex| vertex.place[3] > FARTHEST),
            None => is_full,
        };
        if vertices.is_empty() || is_lost {
            return None;
        }

        for vertex in &mut vertices[kept..] {
            vertex.place[3] &= FARTHEST;
            vertex.screen = self.project(vertex.place);
            if vertex.clipped {
                vertex.shade = vertex.drawn_colour();
            }
        }

        self.vertex_count += vertices.len() - if vertices.len() == whole { kept } else { 0 };
        self.polygon_count += 1;
        measure_distances(&mut vertices);
        let is_same =
            |(vertex, corner): (&Vertex, &Vertex)| !vertex.clipped && vertex.place == corner.place;
        let is_whole = vertices.len() == whole && vertices.iter().zip(corners.iter()).all(is_same);
        self.building.push(Polygon {
            attributes: self.attributes,
            texture: self.texture,
            palette: self.palette,
            viewport: self.viewport,
            is_front: facing <= 0,
            ends: ends(&vertices),
            vertices,
            uncut: if is_whole {
                Vec::new()
            } else {
                corners.to_vec()
            },
        });

        Some(self.building.len() - 1)
    }

    /// Returns the two vertices that a polygon of a strip has in common with the last one.
    pub(super) fn shared_vertices(&self, count: usize) -> Option<[Vertex; 2]> {
        let shared = match self.primitive {
            Primitive::Triangles | Primitive::Quads => return None,
            Primitive::TriangleStrip if self.group_count % 2 == 1 => [2, 1],
            Primitive::TriangleStrip => [0, 2],
            Primitive::QuadStrip => [3, 2],
        };

        let last = &self.building.get(self.neighbour?)?.vertices;
        if last.len() != count || shared.iter().any(|at| last[*at].clipped) {
            return None;
        }

        Some(shared.map(|at| last[at]))
    }

    /// Returns the position of a vertex on the screen.
    pub(super) fn project(&self, place: [i32; 4]) -> [i32; 2] {
        let distance = place[3] as u32;
        if distance == 0 {
            return [0; 2];
        }

        let Viewport { starts, extents } = self.viewport;

        // The divider has 32 bits, so distant vertices lose some accuracy.
        let excess = u32::from(distance > 0xffff);
        let sides = [place[0], place[1].wrapping_neg()];
        let [x, y] = std::array::from_fn(|at| {
            let side = (sides[at] as u32).wrapping_add(distance) >> excess;
            side.wrapping_mul(extents[at]) / (distance >> excess << 1) + starts[at]
        });

        [(x & 511) as i32, (y & 255) as i32]
    }

    /// Sorts the polygons: opaque ones first, and by their last and first line.
    fn swap(&mut self) {
        self.vertex_count = 0;
        self.polygon_count = 0;
        self.neighbour = None;

        let polygons = std::mem::take(&mut self.building);
        if let Some(sketch) = &mut self.sketch {
            sketch.sort();
            self.shown = polygons;
            return;
        }

        let (translucent, mut opaque): (Vec<_>, Vec<_>) =
            polygons.into_iter().partition(Polygon::is_translucent);
        opaque.sort_by_key(|polygon| {
            let [top, bottom] = polygon.lines();
            (bottom, top)
        });

        opaque.extend(translucent);
        self.shown = opaque;
    }
}

/// Splits a colour into its components of five bits.
fn components(colour: u32) -> [i32; 3] {
    [0, 5, 10].map(|shift| (colour >> shift & 31) as i32)
}

/// Returns a colour as it is drawn, with four bits after the point.
fn shade(colour: [i32; 3]) -> [i32; 3] {
    colour.map(|part| match part {
        0 => 0,
        part => (part << 4) + 15,
    })
}

/// Drops all but the lowest eleven bits, the first of which is the sign.
fn eleven_bits(value: i32) -> i32 {
    value << 21 >> 21
}

/// Returns the strength of a highlight.
fn shine(facing: i32, sharpness: i32) -> i32 {
    let facing = eleven_bits(facing);
    let level = ((((facing * facing) >> 10 & 0x3ff) * sharpness) >> 8) - 0x200;
    if level < 0 {
        return 0;
    }

    (level << 18 >> 18).clamp(0, 0x1ff)
}

/// Returns a negative number if the front of a polygon is visible, and a positive one for its back.
pub(super) fn facing(places: [&[i32; 4]; 3]) -> i64 {
    let away =
        |corner: usize, axis: usize| i64::from(places[corner][axis].wrapping_sub(places[1][axis]));
    let cross = |a: usize, b: usize| away(0, a) * away(2, b) - away(0, b) * away(2, a);

    let mut normal = [cross(1, 3), cross(3, 0), cross(0, 1)];
    while normal.iter().any(|part| i32::try_from(*part).is_err()) {
        normal = normal.map(|part| part >> 4);
    }

    let place = places[1];
    [place[0], place[1], place[3]]
        .into_iter()
        .zip(normal)
        .map(|(place, normal)| i64::from(place) * normal)
        .sum()
}

/// Sets the distance of each vertex, scaled to 16 bits, and the depth that remains of it.
fn measure_distances(vertices: &mut [Vertex]) {
    let all = vertices.iter().fold(0, |all, vertex| all | vertex.place[3]);
    let bits = (32 - all.leading_zeros()).next_multiple_of(4);

    for vertex in vertices {
        let distance = vertex.place[3];
        [vertex.distance, vertex.depth] = if bits < 16 {
            [distance << (16 - bits), distance]
        } else {
            let scaled = distance >> (bits - 16);
            [scaled, scaled << (bits - 16)]
        };
    }
}

/// Returns the highest and the lowest vertex. The rightmost one counts as lowest among equals.
fn ends(vertices: &[Vertex]) -> [usize; 2] {
    let mut ends = [0; 2];
    for (at, vertex) in vertices.iter().enumerate() {
        let [x, y] = vertex.screen;
        if y < vertices[ends[0]].screen[1] {
            ends[0] = at;
        }

        let lowest = vertices[ends[1]].screen;
        if [y, x] > [lowest[1], lowest[0]] {
            ends[1] = at;
        }
    }

    ends
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns how much the shade of a corner changes at most while a light rises over it from
    /// behind, where highlights are strong.
    fn largest_step(lighting: Lighting) -> i32 {
        const DIFFUSE_WHITE: u32 = 0x7fff;
        const SPECULAR_WHITE: u32 = 0x7fff;
        const LIT: u32 = 0xc1;

        let mut geometry = Geometry {
            lighting,
            ..Geometry::default()
        };
        geometry.run(&Command::LightColour(0, 0x7fff));
        geometry.run(&Command::DiffuseAmbient(DIFFUSE_WHITE));
        geometry.run(&Command::SpecularEmission(SPECULAR_WHITE));
        geometry.run(&Command::Attributes(LIT));
        geometry.run(&Command::Begin(Primitive::Triangles));

        let shades = (-50..50).map(|height| {
            geometry.run(&Command::LightDirection(0, [-445 - height, 0, 250]));
            geometry.run(&Command::Normal([250, 0, 445]));
            geometry.shade[0]
        });
        let shades: Vec<_> = shades.collect();
        let steps = shades.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        steps.max().unwrap_or_default()
    }

    #[test]
    fn even_light_rises_without_a_jump() {
        assert!(largest_step(Lighting::Hardware) > 100);
        assert!(largest_step(Lighting::Even) < 20);
    }
}
