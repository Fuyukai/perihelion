//! Turns the surfaces of models into triangles for a graphics card.

use super::command::{Command, ONE, Primitive};
use super::geometry::{
    FARTHEST, Geometry, POLYGON_LIMIT, Polygon, VERTEX_LIMIT, Vertex, facing, is_translucent,
};
use super::mesh::{Corner, first_colour, whole_screen};
use super::shell::{Plan, ShellPoint, Strip};
use super::surface::{Point, SIDE, grid_point, grid_row, is_uneven};

/// Stands for a corner that is not in the mesh yet.
const MISSING: u32 = u32::MAX;

/// How far from the middle of the screen points can be for graphics cards, where its edge is at one.
const MARGIN: i64 = 16;

/// Polygons on their way into a mesh.
#[derive(Debug, Clone, Default)]
pub(super) struct Sketch {
    pub corners: Vec<Corner>,
    pub pieces: Vec<Piece>,
    /// Room for the points of a strip, and for the colours of a surface.
    points: Vec<Placed>,
    paints: Vec<Option<Paint>>,
}

/// A polygon on its way into a mesh.
#[derive(Debug, Clone, Copy)]
pub(super) struct Piece {
    pub form: Form,
    pub attributes: u32,
    pub texture: u32,
    /// Its first line on the screen, and the one after its last.
    lines: [i32; 2],
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Form {
    /// The numbers of its corners in the mesh.
    Triangle([u32; 3]),
    /// The numbers of its corners in the mesh.
    Quad([u32; 4]),
    /// The number of the first corner of many small triangles.
    Grid(u32),
    /// The number of a polygon that takes more work, such as one at the edge of the screen.
    Polygon(usize),
}

/// A point of a strip on the screen.
#[derive(Debug, Clone, Copy)]
struct Placed {
    place: [i32; 4],
    is_inside: bool,
    /// Whether graphics cards can cut off what lies beside the screen here.
    is_near: bool,
    /// Position on the screen, once something visible needs it.
    screen: [i32; 2],
    is_projected: bool,
    corner: u32,
}

/// A colour, and how it is drawn.
#[derive(Debug, Clone, Copy)]
struct Paint {
    colour: [i32; 3],
    shade: [i32; 3],
}

/// The polygon of a strip before the current one, with which that one can share two corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Last {
    None,
    Whole,
    Polygon,
}

impl Sketch {
    /// Adds a polygon by its number.
    pub fn add(&mut self, number: usize, polygon: &Polygon) {
        self.pieces.push(Piece {
            form: Form::Polygon(number),
            attributes: polygon.attributes.0,
            texture: polygon.texture,
            lines: polygon.lines(),
        });
    }

    /// Puts opaque polygons first, by their last and first line.
    pub fn sort(&mut self) {
        let mut opaque = Vec::with_capacity(self.pieces.len());
        let mut translucent = Vec::new();
        for (at, piece) in self.pieces.iter().enumerate() {
            if piece.is_translucent() {
                translucent.push(*piece);
            } else {
                let [top, bottom] = piece.lines;
                opaque.push((bottom, top, at));
            }
        }
        opaque.sort_unstable();

        let sorted = opaque.into_iter().map(|(_, _, at)| self.pieces[at]);
        self.pieces = sorted.chain(translucent).collect();
    }
}

impl Piece {
    pub fn is_translucent(&self) -> bool {
        is_translucent(self.attributes, self.texture)
    }
}

impl Geometry {
    /// Carries out the commands of a surface, and adds its polygons to a sketch.
    pub(super) fn draw_plan(&mut self, plan: &Plan, sketch: &mut Sketch) {
        let Some(first) = plan.strips.first() else {
            return;
        };

        self.run(&Command::Begin(first.primitive));
        self.run(&Command::Restore(plan.slot));
        let before = (self.paint_now(), self.texture_point);
        sketch.paints.clear();
        sketch.paints.resize(plan.paints.len(), None);

        for strip in &plan.strips {
            self.run(&Command::Begin(strip.primitive));
            self.draw_strip(plan, strip, before, sketch);
        }

        if let Some(paint) = plan.paints.last() {
            self.run(paint);
        }
        if let Some(point) = plan.last_point() {
            self.corner = point.corner;
            self.texture_point = texture(point, before.1);
        }
    }

    fn draw_strip(
        &mut self,
        plan: &Plan,
        strip: &Strip,
        before: (Paint, [i32; 2]),
        sketch: &mut Sketch,
    ) {
        let whole = self.position.then(&self.projection);
        let is_whole_screen = self.viewport.is_whole_screen();
        sketch.points.clear();
        sketch.points.extend(strip.points.iter().map(|point| {
            let [x, y, z] = point.corner.map(i64::from);
            let place = whole.apply([x, y, z, ONE.into()]);
            let distance = place[3];
            let is_ahead =
                (1..=FARTHEST).contains(&distance) && (-distance..=distance).contains(&place[2]);
            let reaches = |limit: i64| {
                let limit = i64::from(distance) * limit;
                let mut sides = place[..2].iter().map(|side| i64::from(*side));
                is_ahead && sides.all(|side| (-limit..=limit).contains(&side))
            };

            Placed {
                place,
                is_inside: reaches(1),
                is_near: is_whole_screen && reaches(MARGIN),
                screen: [0; 2],
                is_projected: false,
                corner: MISSING,
            }
        }));

        let count = strip.points.len();
        match strip.primitive {
            Primitive::Triangles => {
                for at in (0..count / 3).map(|at| at * 3) {
                    self.draw_polygon(
                        plan,
                        strip,
                        before,
                        [at, at + 1, at + 2],
                        Last::None,
                        sketch,
                    );
                }
            }
            Primitive::Quads => {
                for at in (0..count / 4).map(|at| at * 4) {
                    let corners = [at, at + 1, at + 2, at + 3];
                    self.draw_polygon(plan, strip, before, corners, Last::None, sketch);
                }
            }
            Primitive::TriangleStrip => {
                let mut last = Last::None;
                for at in 0..count.saturating_sub(2) {
                    let corners = if at % 2 == 1 {
                        [at + 1, at, at + 2]
                    } else {
                        [at, at + 1, at + 2]
                    };
                    last = self.draw_polygon(plan, strip, before, corners, last, sketch);
                    self.group_count += 1;
                }
            }
            Primitive::QuadStrip => {
                let mut last = Last::None;
                for at in (0..(count / 2).saturating_sub(1)).map(|at| at * 2) {
                    let corners = [at, at + 1, at + 3, at + 2];
                    last = self.draw_polygon(plan, strip, before, corners, last, sketch);
                    self.group_count += 1;
                }
            }
        }
    }

    /// Adds a polygon between some points of a strip, if any of it is visible.
    fn draw_polygon<const COUNT: usize>(
        &mut self,
        plan: &Plan,
        strip: &Strip,
        before: (Paint, [i32; 2]),
        corners: [usize; COUNT],
        last: Last,
        sketch: &mut Sketch,
    ) -> Last {
        let places = corners.map(|at| sketch.points[at].place);
        let facing = facing([&places[0], &places[1], &places[2]]);
        if self.hides(facing) {
            return Last::None;
        }

        let is_slanted = places.iter().any(|place| place[3] != places[0][3]);
        let is_whole = is_slanted && corners.iter().all(|at| sketch.points[*at].is_inside);
        if !is_whole {
            let vertices = corners.map(|at| {
                let point = &strip.points[at];
                let placed = sketch.points[at];
                let paint = self.paint_of(plan, point, before.0, &mut sketch.paints);
                Vertex {
                    place: placed.place,
                    colour: paint.colour.map(|part| (part << 12) + 0xfff),
                    shade: paint.shade,
                    texture: texture(point, before.1),
                    screen: placed.screen,
                    ..Vertex::default()
                }
            });
            let last = self.draw_rest(vertices, facing, last, sketch);
            if last == Last::Polygon
                && is_slanted
                && corners.iter().all(|at| sketch.points[*at].is_near)
            {
                let form = self.form(plan, strip, before, corners, sketch);
                if let Some(piece) = sketch.pieces.last_mut() {
                    piece.form = form;
                }
            }
            return last;
        }

        let shares = match last {
            Last::None => false,
            Last::Whole => true,
            Last::Polygon => self.shared_vertices(COUNT).is_some(),
        };
        let added = COUNT - if shares { 2 } else { 0 };
        if self.polygon_count >= POLYGON_LIMIT || self.vertex_count + COUNT > VERTEX_LIMIT {
            return Last::None;
        }

        self.vertex_count += added;
        self.polygon_count += 1;
        let mut lines = [i32::MAX, i32::MIN];
        for (at, place) in corners.into_iter().zip(places) {
            let placed = &mut sketch.points[at];
            if !placed.is_projected {
                placed.screen = self.project(place);
                placed.is_projected = true;
            }

            let [top, bottom] = lines;
            lines = [top.min(placed.screen[1]), bottom.max(placed.screen[1])];
        }

        let form = self.form(plan, strip, before, corners, sketch);
        sketch.pieces.push(Piece {
            form,
            attributes: self.attributes.0,
            texture: self.texture,
            lines,
        });
        Last::Whole
    }

    /// Adds the corners of a polygon between some points of a strip.
    fn form<const COUNT: usize>(
        &mut self,
        plan: &Plan,
        strip: &Strip,
        before: (Paint, [i32; 2]),
        corners: [usize; COUNT],
        sketch: &mut Sketch,
    ) -> Form {
        let places = corners.map(|at| sketch.points[at].place);
        if is_crooked(&corners, &places, strip, before.1) {
            return self.draw_grid(plan, strip, before, &corners, sketch);
        }

        let mut numbers = [0; COUNT];
        for (number, at) in numbers.iter_mut().zip(corners) {
            *number = self.corner_of(plan, &strip.points[at], before, at, sketch);
        }
        match numbers[..] {
            [a, b, c, d] => Form::Quad([a, b, c, d]),
            _ => Form::Triangle([numbers[0], numbers[1], numbers[2]]),
        }
    }

    /// Returns the number of the corner at a point of a strip, which is only added once.
    fn corner_of(
        &mut self,
        plan: &Plan,
        point: &ShellPoint,
        before: (Paint, [i32; 2]),
        at: usize,
        sketch: &mut Sketch,
    ) -> u32 {
        let placed = sketch.points[at];
        if placed.corner != MISSING {
            return placed.corner;
        }

        let paint = self.paint_of(plan, point, before.0, &mut sketch.paints);
        let number = sketch.corners.len() as u32;
        sketch.corners.push(Corner {
            place: whole_screen(&self.viewport, placed.place.map(f64::from)),
            shade: paint.shade.map(|part| part as f32),
            texture: texture(point, before.1).map(|part| part as f32 / 16.0),
            attributes: self.attributes.0,
            picture: self.texture,
            palette: first_colour(self.texture, self.palette),
        });
        sketch.points[at].corner = number;
        number
    }

    /// Adds the corners of many small triangles that hide the crease of a quadrilateral.
    fn draw_grid(
        &mut self,
        plan: &Plan,
        strip: &Strip,
        before: (Paint, [i32; 2]),
        corners: &[usize],
        sketch: &mut Sketch,
    ) -> Form {
        let mut ends = [Point::default(); 4];
        for (end, at) in ends.iter_mut().zip(corners) {
            let point = &strip.points[*at];
            let paint = self.paint_of(plan, point, before.0, &mut sketch.paints);
            *end = Point {
                place: sketch.points[*at].place.map(f64::from),
                shade: paint.shade.map(f64::from),
                texture: texture(point, before.1).map(f64::from),
            };
        }

        let first = sketch.corners.len() as u32;
        let palette = first_colour(self.texture, self.palette);
        for row in 0..SIDE {
            let [left, right] = grid_row(&ends, row);
            for column in 0..SIDE {
                let point = grid_point(&left, &right, column);
                sketch.corners.push(Corner {
                    place: whole_screen(&self.viewport, point.place),
                    shade: point.shade.map(|part| part as f32),
                    texture: point.texture.map(|part| part as f32 / 16.0),
                    attributes: self.attributes.0,
                    picture: self.texture,
                    palette,
                });
            }
        }
        Form::Grid(first)
    }

    /// Adds a polygon in the way that suits all of them.
    fn draw_rest<const COUNT: usize>(
        &mut self,
        mut vertices: [Vertex; COUNT],
        facing: i64,
        last: Last,
        sketch: &mut Sketch,
    ) -> Last {
        let kept = match last {
            Last::None => 0,
            Last::Whole => 2,
            Last::Polygon => self.share_vertices(&mut vertices),
        };

        self.neighbour = self.keep_polygon(&vertices, kept, facing);
        let Some(number) = self.neighbour else {
            return Last::None;
        };
        sketch.add(number, &self.building[number]);
        Last::Polygon
    }

    /// Returns the colour of a point, which is only worked out once.
    fn paint_of(
        &mut self,
        plan: &Plan,
        point: &ShellPoint,
        before: Paint,
        paints: &mut [Option<Paint>],
    ) -> Paint {
        let Some(number) = point.paint.map(usize::from) else {
            return before;
        };
        if let Some(paint) = paints[number] {
            return paint;
        }

        self.run(&plan.paints[number]);
        let paint = self.paint_now();
        paints[number] = Some(paint);
        paint
    }

    const fn paint_now(&self) -> Paint {
        Paint {
            colour: self.colour,
            shade: self.shade,
        }
    }
}

/// Returns the point of the texture, in sixteenths of a texel.
fn texture(point: &ShellPoint, before: [i32; 2]) -> [i32; 2] {
    point.texture.map_or(before, |point| point.map(i32::from))
}

/// Tells whether a polygon is a quadrilateral that needs many triangles.
fn is_crooked(corners: &[usize], places: &[[i32; 4]], strip: &Strip, before: [i32; 2]) -> bool {
    let (&[a, b, c, d], &[e, f, g, h]) = (corners, places) else {
        return false;
    };

    let textures = [a, b, c, d].map(|at| texture(&strip.points[at], before).map(f64::from));
    is_uneven([e, f, g, h].map(|place| place.map(f64::from)), textures)
}
