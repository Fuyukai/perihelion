use std::ops::Range;

use super::edge::{Blend, Coverage, Edge};
use super::geometry::{Geometry, Polygon};
use super::texture::{Texture, TextureMemory};
use crate::bands::{Rows, draw_rows, split};
use crate::flat::{Colour, HEIGHT, WIDTH};

const OPAQUE: u8 = 31;
const FARTHEST: i32 = 0xff_ffff;
/// Group of what lies behind all polygons.
const LAST_GROUP: u8 = 63;

/// Depths this close count as equal for polygons that are drawn over others.
const OVERLAY_RANGE: i32 = 0xff;

/// What lies behind all polygons, and settings that hold for the whole picture.
#[derive(Debug, Clone)]
pub struct Backing {
    /// Colour, with five bits for each component.
    pub colour: u16,
    /// How opaque it is, up to 31.
    pub alpha: u8,
    /// Colours that are added to highlighted polygons, from dark to bright.
    pub highlights: [u16; 32],
    /// Colours of the lines around polygons, if there are any. Each is for eight groups.
    pub outlines: Option<[u16; 8]>,
    /// Fog in front of the polygons that it can cover, if there is any.
    pub fog: Option<Fog>,
}

/// Fog, which covers more of what is farther away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fog {
    /// Colour, with five bits for each component.
    pub colour: u16,
    /// How opaque things become in it, up to 31.
    pub alpha: u8,
    /// Depth at which it starts.
    pub start: i32,
    /// How often the distance between two densities is halved.
    pub halvings: u32,
    /// How dense it is at regular distances, up to 127.
    pub densities: [u8; 32],
}

impl Fog {
    /// Covers a pixel at a depth.
    fn cover(&self, pixel: SpacePixel, depth: i32) -> SpacePixel {
        const FULL: u32 = 128;

        let density = self.density(depth);
        let mix = |fog: u8, own: u8| {
            ((u32::from(fog) * density + u32::from(own) * (FULL - density)) >> 7) as u8
        };

        let colour = expand(self.colour);
        SpacePixel {
            colour: std::array::from_fn(|at| mix(colour[at], pixel.colour[at])),
            alpha: mix(self.alpha, pixel.alpha),
        }
    }

    /// Returns how much of a pixel is covered, of 128 parts.
    fn density(&self, depth: i32) -> u32 {
        const STEP: u32 = 1 << 17;

        // Before the first density and after the last one, the same goes on.
        let density = |index: usize| u32::from(self.densities[index.clamp(1, 32) - 1]);
        let way = (depth - self.start).max(0).cast_unsigned() >> 2 << self.halvings;
        let index = (way / STEP).min(32) as usize;
        let part = if index == 32 { 0 } else { way % STEP };

        let density = (density(index) * (STEP - part) + density(index + 1) * part) / STEP;
        if density >= 127 { 128 } else { density }
    }
}

/// A pixel of a picture in three dimensions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpacePixel {
    /// Colour.
    pub colour: Colour,
    /// How opaque it is, up to 31.
    pub alpha: u8,
}

/// The pixels of a picture in three dimensions, row by row.
pub type SpaceFrame = Vec<SpacePixel>;

/// What is known of a pixel while the picture is drawn.
#[derive(Debug, Clone, Copy)]
struct Cell {
    pixel: SpacePixel,
    depth: i32,
    /// Group of the last opaque polygon.
    group: u8,
    /// Whether the back of an opaque polygon is visible.
    is_back: bool,
    /// Whether fog can cover it.
    in_fog: bool,
    /// Group of the last translucent polygon, which hides others of the same group.
    veil: Option<u8>,
    /// How much of the pixel is covered, of 32 parts, if it is at an edge.
    edge: Option<u8>,
}

/// Draws the polygons that the geometry engine has completed.
pub fn draw(geometry: &Geometry, textures: &TextureMemory, backing: &Backing) -> SpaceFrame {
    draw_polygons(&geometry.shown, textures, backing, Rows::ALL)
}

/// The rows that are kept while some of a picture are drawn. Lines around polygons also depend on
/// the rows next to each.
#[derive(Debug, Clone, Copy)]
struct Field {
    rows: Rows,
    /// How many rows are kept on each side of one that is drawn.
    margin: usize,
}

impl Field {
    fn new(rows: Rows, has_outlines: bool) -> Self {
        Self {
            rows,
            // Without gaps between them, the rows are next to each other anyway.
            margin: usize::from(has_outlines && rows.step > 1),
        }
    }

    /// Returns how many rows are kept for each that is drawn.
    const fn group(self) -> usize {
        1 + 2 * self.margin
    }

    /// Returns the lines that belong to a part of the screen.
    fn lines(self, part: &Range<usize>) -> Range<i32> {
        let shift = self.rows.first as i32 - self.margin as i32;
        part.start as i32 + shift..part.end as i32 + shift
    }

    /// Returns the place of a line among the rows that are kept, if it is one.
    fn find(self, line: usize) -> Option<usize> {
        let line = (line + self.margin).checked_sub(self.rows.first)?;
        let [group, row] = [line / self.rows.step, line % self.rows.step];

        (row < self.group()).then_some(group * self.group() + row)
    }

    /// Tells whether a row that is kept is also drawn.
    const fn is_drawn(self, row: usize) -> bool {
        row % self.group() == self.margin
    }
}

/// Draws some rows of a picture with polygons.
pub(super) fn draw_polygons(
    polygons: &[Polygon],
    textures: &TextureMemory,
    backing: &Backing,
    rows: Rows,
) -> SpaceFrame {
    let empty = Cell {
        pixel: SpacePixel {
            colour: expand(backing.colour),
            alpha: backing.alpha,
        },
        depth: FARTHEST,
        group: LAST_GROUP,
        is_back: false,
        in_fog: false,
        veil: None,
        edge: None,
    };

    let field = Field::new(rows, backing.outlines.is_some());
    let mut canvas = Canvas {
        field,
        layers: [(); 2].map(|()| vec![empty; WIDTH * rows.count() * field.group()]),
    };
    let [front, behind] = &mut canvas.layers;
    let parts = split(front).zip(split(behind));
    draw_rows(parts, |part, (front, behind)| {
        let mut band = Band {
            lines: field.lines(&part),
            first: part.start / rows.step * field.group(),
            field,
            layers: [front, behind],
        };
        for polygon in polygons {
            band.fill(&Brush {
                polygon,
                texture: Texture::new(textures, polygon.texture, polygon.palette),
                highlights: &backing.highlights,
            });
        }
    });

    if let Some(colours) = &backing.outlines {
        canvas.outline(colours);
    }
    if let Some(fog) = &backing.fog {
        canvas.cloud(fog);
    }
    canvas.finish()
}

/// Converts a colour of five bits for each component.
fn expand(colour: u16) -> Colour {
    [0, 5, 10].map(|shift| match (colour >> shift & 31) as u8 {
        0 => 0,
        part => part * 2 + 1,
    })
}

/// The look of a polygon.
struct Brush<'scene> {
    polygon: &'scene Polygon,
    texture: Option<Texture<'scene>>,
    highlights: &'scene [u16; 32],
}

impl Brush<'_> {
    /// Returns the pixel for a colour and a point of the texture.
    fn pixel(&self, shade: [i32; 3], point: [i32; 2]) -> SpacePixel {
        let attributes = self.polygon.attributes;
        let own_alpha = attributes.alpha();
        let mut shade = shade.map(|part| (part >> 3) as u8);

        let highlight = attributes.is_highlight().then(|| {
            shade = [shade[0]; 3];
            expand(self.highlights[usize::from(shade[0] >> 1)])
        });

        let mut pixel = SpacePixel {
            colour: shade,
            alpha: own_alpha,
        };
        if let Some(texture) = &self.texture {
            let (colour, alpha) = texture.texel(point);
            let colour = expand(colour);

            pixel = if attributes.is_decal() {
                SpacePixel {
                    colour: cover(colour, shade, alpha),
                    alpha: own_alpha,
                }
            } else {
                SpacePixel {
                    colour: std::array::from_fn(|at| multiply(colour[at], shade[at], 6)),
                    alpha: multiply(alpha, own_alpha, 5),
                }
            };
        }

        if let Some(highlight) = highlight {
            for (part, extra) in pixel.colour.iter_mut().zip(highlight) {
                *part = (*part + extra).min(63);
            }
        }
        if own_alpha == 0 {
            pixel.alpha = OPAQUE;
        }

        pixel
    }

    /// Returns how opaque the pixel for a point of the texture is.
    fn alpha(&self, point: impl FnOnce() -> [i32; 2]) -> u8 {
        let own_alpha = self.polygon.attributes.alpha();
        if own_alpha == 0 {
            return OPAQUE;
        }

        match &self.texture {
            Some(texture) if !self.polygon.attributes.is_decal() && !texture.is_solid() => {
                multiply(texture.texel(point()).1, own_alpha, 5)
            }
            _ => own_alpha,
        }
    }

    /// Tells whether a pixel of the polygon is visible in front of another.
    fn is_visible(&self, cell: &Cell, depth: i32) -> bool {
        if self.polygon.attributes.is_overlay() {
            return (cell.depth - depth).abs() <= OVERLAY_RANGE;
        }

        let wins_ties = self.polygon.is_front && cell.is_back && cell.veil.is_none();
        depth < cell.depth || (wins_ties && depth == cell.depth)
    }
}

/// Multiplies two numbers, of which the highest possible one stands for one.
fn multiply(a: u8, b: u8, bits: u32) -> u8 {
    (((u16::from(a) + 1) * (u16::from(b) + 1) - 1) >> bits) as u8
}

/// Puts the colour of a texture over that of a polygon.
fn cover(texture: Colour, shade: Colour, alpha: u8) -> Colour {
    match alpha {
        0 => shade,
        OPAQUE => texture,
        _ => std::array::from_fn(|at| {
            let sum = u16::from(texture[at]) * u16::from(alpha)
                + u16::from(shade[at]) * u16::from(OPAQUE - alpha);
            (sum >> 5) as u8
        }),
    }
}

/// Mixes two numbers in 32 parts.
fn mix(top: u8, bottom: u8, parts: u16) -> u8 {
    ((u16::from(top) * parts + u16::from(bottom) * (32 - parts)) >> 5) as u8
}

/// Values at one end of a line.
#[derive(Debug, Clone, Copy)]
struct End {
    place: i32,
    distance: i32,
    depth: i32,
    shade: [i32; 3],
    texture: [i32; 2],
}

/// One side of a polygon, which follows its vertices from the top to the bottom.
struct Side<'polygon> {
    polygon: &'polygon Polygon,
    is_right: bool,
    from: usize,
    to: usize,
    edge: Edge,
}

impl<'polygon> Side<'polygon> {
    fn new(polygon: &'polygon Polygon, is_right: bool) -> Self {
        let [top, bottom] = polygon.lines();
        let start = if top == bottom {
            outermost(polygon, is_right)
        } else {
            polygon.ends[0]
        };

        let mut side = Self {
            polygon,
            is_right,
            from: start,
            to: start,
            edge: edge(polygon, is_right, [start; 2], top),
        };
        if top != bottom {
            side.to = side.following(start);
            side.follow(top);
            side.edge = edge(polygon, is_right, [side.from, side.to], top);
        }

        side
    }

    fn following(&self, vertex: usize) -> usize {
        let count = self.polygon.vertices.len();
        let step = if self.is_right == self.polygon.is_front {
            count - 1
        } else {
            1
        };
        (vertex + step) % count
    }

    /// Passes the vertices above a line. Returns whether there were any.
    fn follow(&mut self, line: i32) -> bool {
        let mut has_moved = false;
        while line >= self.polygon.vertices[self.to].screen[1] && self.from != self.polygon.ends[1]
        {
            self.from = self.to;
            self.to = self.following(self.to);
            has_moved = true;
        }

        has_moved
    }

    /// Goes to the next line.
    fn advance(&mut self, line: i32) {
        self.edge.advance();
        if self.follow(line) {
            self.edge = edge(self.polygon, self.is_right, [self.from, self.to], line);
        }
    }

    fn end(&self) -> End {
        let [from, to] = [self.from, self.to];
        let [first, second] = [from, to].map(|at| &self.polygon.vertices[at]);
        let blend = &self.edge.blend;

        End {
            place: self.edge.place(),
            distance: blend.value(first.distance, second.distance),
            depth: blend.depth(first.depth, second.depth),
            shade: std::array::from_fn(|at| blend.value(first.shade[at], second.shade[at])),
            texture: std::array::from_fn(|at| blend.value(first.texture[at], second.texture[at])),
        }
    }
}

fn edge(polygon: &Polygon, is_right: bool, vertices: [usize; 2], line: i32) -> Edge {
    let points = vertices.map(|at| polygon.vertices[at].screen);
    Edge::new(
        is_right,
        points,
        vertices.map(|at| polygon.vertices[at].distance),
        line,
    )
}

/// Finds the vertex at one end of a polygon that is a single line.
///
/// The hardware looks at the first two vertices and the last one only.
fn outermost(polygon: &Polygon, is_right: bool) -> usize {
    let sign = if is_right { -1 } else { 1 };
    [0, 1, polygon.vertices.len() - 1]
        .into_iter()
        .min_by_key(|at| polygon.vertices[*at].screen[0] * sign)
        .unwrap_or_default()
}

/// The visible pixels, and those right behind them, which show through at edges.
struct Canvas {
    field: Field,
    layers: [Vec<Cell>; 2],
}

/// Some rows of the pixels, into which polygons are drawn.
struct Band<'canvas> {
    /// The lines of the screen that they are among.
    lines: Range<i32>,
    /// Number of the first row.
    first: usize,
    field: Field,
    layers: [&'canvas mut [Cell]; 2],
}

impl Band<'_> {
    fn fill(&mut self, brush: &Brush) {
        let polygon = brush.polygon;
        let [top, bottom] = polygon.lines();
        let is_broken = polygon.vertices.iter().any(|vertex| vertex.place[3] == 0);
        if is_broken || bottom > HEIGHT as i32 {
            return;
        }

        let lines = top..bottom.max(top + 1).min(self.lines.end);
        let first = self.lines.start;
        if lines.end <= first || lines.is_empty() {
            return;
        }

        let mut left = Side::new(polygon, false);
        let mut right = Side::new(polygon, true);
        for line in lines {
            if line > top {
                left.advance(line);
                right.advance(line);
            }
            if line < first {
                continue;
            }
            let Some(row) = self.field.find(line as usize) else {
                continue;
            };

            self.fill_line(
                brush,
                [&left, &right],
                row,
                line == top || line == bottom - 1,
            );
        }
    }

    fn fill_line(&mut self, brush: &Brush, sides: [&Side; 2], row: usize, is_rim: bool) {
        let mut ends = sides.map(Side::end);
        let edges = sides.map(|side| &side.edge);

        // An upright edge on the right does not include its own pixel.
        let has_width = !edges[0].is_upright() || ends[0].place != ends[1].place;
        if edges[1].is_upright() && has_width && ends[1].place != 0 {
            ends[1].place -= 1;
        }

        let crossed = ends[0].place > ends[1].place;
        let mut spans = edges.map(|edge| edge.span(crossed));
        if crossed {
            ends.reverse();
            spans.reverse();
        }

        let [start, end] = ends;
        let [(left_width, left_cover), (right_width, right_cover)] = spans;
        let limit = (end.place + 1).min(WIDTH as i32);
        let left_limit = (start.place + left_width).min(limit);
        let right_start = (end.place - right_width + 1).min(limit).max(left_limit);
        let is_wire = brush.polygon.attributes.alpha() == 0;

        let mut blend =
            Blend::along_line([start.place, end.place + 1], [start.distance, end.distance]);
        let mut left_cover = Slope::new(left_cover, false);
        let mut right_cover = Slope::new(right_cover, true);

        let row_start = (row - self.first) * WIDTH;
        let is_drawn = self.field.is_drawn(row);
        let between = self.field.rows.columns as i32 - 1;

        for x in start.place..limit {
            // How much of a pixel is covered depends on the ones before it, but only if it is drawn.
            let is_needed = x & between == 0;
            if !is_needed && !is_drawn {
                continue;
            }

            let mut inside = None;
            let cover = if x < left_limit {
                Some(&mut left_cover)
            } else if x >= right_start {
                Some(&mut right_cover)
            } else if is_wire && !is_rim {
                continue;
            } else {
                is_rim.then(|| inside.insert(Slope::new(Coverage::Even(OPAQUE), false)))
            };

            blend.go_to(x);
            let depth = blend.depth(start.depth, end.depth);
            let at = row_start + x as usize;
            self.put(brush, at, depth, cover, || {
                let point = || {
                    std::array::from_fn(|at| {
                        i32::from(blend.value(start.texture[at], end.texture[at]) as i16)
                    })
                };
                // The lines around polygons only depend on where the pixels next to them are.
                if !(is_needed && is_drawn) {
                    return SpacePixel {
                        alpha: brush.alpha(point),
                        ..SpacePixel::default()
                    };
                }

                let shade = std::array::from_fn(|at| blend.value(start.shade[at], end.shade[at]));
                brush.pixel(shade, point())
            });
        }
    }

    /// Draws a pixel, if it is visible.
    fn put(
        &mut self,
        brush: &Brush,
        at: usize,
        depth: i32,
        cover: Option<&mut Slope>,
        pixel: impl FnOnce() -> SpacePixel,
    ) {
        // At an edge, the pixel can also show from behind the visible one.
        let layer = if brush.is_visible(&self.layers[0][at], depth) {
            0
        } else if self.layers[0][at].edge.is_some() && brush.is_visible(&self.layers[1][at], depth)
        {
            1
        } else {
            return;
        };

        let pixel = pixel();
        if pixel.alpha == 0 {
            return;
        }

        if pixel.alpha < OPAQUE {
            let shows_behind = layer == 0 && self.layers[0][at].edge.is_some();
            self.layers[layer][at].veil(brush, pixel, depth);
            if shows_behind {
                self.layers[1][at].veil(brush, pixel, depth);
            }
            return;
        }

        if cover.is_some() && layer == 0 {
            self.layers[1][at] = self.layers[0][at];
        }
        self.layers[layer][at] = Cell {
            pixel,
            depth,
            group: brush.polygon.attributes.group(),
            is_back: !brush.polygon.is_front,
            in_fog: brush.polygon.attributes.has_fog(),
            veil: None,
            edge: cover.map(Slope::next),
        };
    }
}

impl Canvas {
    /// Draws lines where a polygon is in front of one from another group.
    fn outline(&mut self, colours: &[u16; 8]) {
        const HALF: u8 = 16;

        let cells = &mut self.layers[0];
        let stands_out = |cells: &[Cell], at: usize| {
            let Cell { depth, group, .. } = cells[at];
            let [x, y] = [at % WIDTH, at / WIDTH];
            let neighbours = [
                (x > 0).then(|| at - 1),
                (x + 1 < WIDTH).then_some(at + 1),
                (y > 0).then(|| at - WIDTH),
                (at + WIDTH < cells.len()).then_some(at + WIDTH),
            ];

            neighbours.into_iter().any(|neighbour| {
                let (other, behind) = neighbour.map_or((LAST_GROUP, FARTHEST), |at| {
                    (cells[at].group, cells[at].depth)
                });
                group != other && depth < behind
            })
        };

        for at in 0..cells.len() {
            if !self.field.is_drawn(at / WIDTH) {
                continue;
            }
            if cells[at].edge.is_none() || !stands_out(cells, at) {
                continue;
            }

            let cell = &mut cells[at];
            cell.pixel.colour = expand(colours[usize::from(cell.group >> 3)]);
            cell.edge = Some(HALF);
        }
    }

    /// Covers everything in fog that can be.
    fn cloud(&mut self, fog: &Fog) {
        for cell in self.layers.iter_mut().flatten().filter(|cell| cell.in_fog) {
            cell.pixel = fog.cover(cell.pixel, cell.depth);
        }
    }

    /// Smooths the edges.
    fn finish(self) -> SpaceFrame {
        let [front, behind] = &self.layers;
        let rows = front.chunks(WIDTH).zip(behind.chunks(WIDTH)).enumerate();

        rows.filter(|(row, _)| self.field.is_drawn(*row))
            .flat_map(|(_, (front, behind))| front.iter().zip(behind))
            .map(|(front, behind)| match front.edge {
                None | Some(OPAQUE) => front.pixel,
                Some(0) => behind.pixel,
                Some(cover) => blend_edge(front.pixel, behind.pixel, u16::from(cover) + 1),
            })
            .collect()
    }
}

fn blend_edge(front: SpacePixel, behind: SpacePixel, parts: u16) -> SpacePixel {
    let mut colour = front.colour;
    if behind.alpha > 0 {
        colour = std::array::from_fn(|at| mix(front.colour[at], behind.colour[at], parts));
    }

    SpacePixel {
        colour,
        alpha: mix(front.alpha, behind.alpha, parts),
    }
}

impl Cell {
    /// Puts a translucent pixel over this one.
    fn veil(&mut self, brush: &Brush, pixel: SpacePixel, depth: i32) {
        let attributes = brush.polygon.attributes;
        let group = Some(attributes.group());
        if self.veil == group {
            return;
        }

        self.veil = group;
        self.is_back = !brush.polygon.is_front;
        self.in_fog &= attributes.has_fog();
        if attributes.sets_depth() {
            self.depth = depth;
        }

        let below = self.pixel;
        self.pixel = pixel;
        if below.alpha > 0 {
            let parts = u16::from(pixel.alpha) + 1;
            self.pixel.colour =
                std::array::from_fn(|at| mix(pixel.colour[at], below.colour[at], parts));
            self.pixel.alpha = pixel.alpha.max(below.alpha);
        }
    }
}

/// The part of each pixel that is covered, along an edge.
struct Slope {
    cover: Coverage,
    is_right: bool,
}

impl Slope {
    fn new(cover: Coverage, is_right: bool) -> Self {
        Self { cover, is_right }
    }

    /// Returns the part for a pixel, and goes to the next one.
    fn next(&mut self) -> u8 {
        match &mut self.cover {
            Coverage::Even(cover) => *cover,
            Coverage::Slanted { start, step } => {
                let covered = (*start >> 5).min(31);
                *start += *step;
                (if self.is_right { 31 - covered } else { covered }) as u8
            }
        }
    }
}
