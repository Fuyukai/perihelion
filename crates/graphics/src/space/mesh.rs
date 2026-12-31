use std::{ops::Range, sync::Arc};

use bytemuck::{Pod, Zeroable};

use super::geometry::{Attributes, Polygon, Vertex, Viewport, has_varied_alpha, is_translucent};
use super::sketch::{Form, Sketch};
use super::surface::{GRID, triangles};
use super::{Backing, TextureMemory};
use crate::{
    Relay,
    flat::{HEIGHT, WIDTH},
};

/// A corner of triangles, together with the look of all of each.
///
/// Shaders read it as it is in memory.
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct Corner {
    /// Position in the visible space of the whole screen, with the distance from the viewer last.
    pub place: [f32; 4],
    /// Components of the colour, up to 511.
    pub shade: [f32; 3],
    /// Point of the texture, in texels.
    pub texture: [f32; 2],
    /// Attributes of the polygon, as the hardware packs them.
    pub attributes: u32,
    /// Description of the texture, as the hardware packs it.
    pub picture: u32,
    /// Where the colours of the texture start, counted in colours.
    pub palette: u32,
}

/// Triangles next to each other in a mesh that cover what is behind them in part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Veil {
    /// Their places in the order of the mesh.
    pub corners: Range<u32>,
    /// Their group. Of those in the same one, only the first shows.
    pub group: u8,
    /// Whether they hide what is drawn behind them later.
    pub sets_depth: bool,
    /// Whether points of their textures can be opaque.
    pub has_opaque_points: bool,
}

/// A picture in three dimensions as triangles.
#[derive(Debug, Clone)]
pub struct Mesh {
    /// Corners of all triangles.
    pub corners: Vec<Corner>,
    /// The numbers of the corners of each triangle, one after another. The opaque ones come first.
    pub order: Vec<u32>,
    /// Number of places in the order that belong to opaque triangles.
    pub opaque: u32,
    /// The other triangles, in the order in which they are drawn.
    pub veils: Vec<Veil>,
    /// Textures.
    pub textures: Arc<TextureMemory>,
    /// The texture that shows an earlier picture, if there is one.
    pub relay: Option<Relay>,
    /// What lies behind all triangles.
    pub backing: Backing,
}

impl Mesh {
    /// Collects what was sketched, some of which are polygons. Without flat art, all of it stays
    /// between the pixels of the original.
    pub(super) fn new(
        sketch: Sketch,
        polygons: &[Polygon],
        textures: &Arc<TextureMemory>,
        backing: &Backing,
        has_flat_art: bool,
    ) -> Self {
        let mut mesh = Self {
            corners: sketch.corners,
            order: Vec::with_capacity(sketch.pieces.len() * 6),
            opaque: 0,
            veils: Vec::new(),
            textures: Arc::clone(textures),
            relay: None,
            backing: backing.clone(),
        };
        let has_pixels = has_flat_art
            && polygons
                .iter()
                .any(|polygon| Sheet::new(polygon).is_some_and(|sheet| sheet.has_pixels()));
        for piece in &sketch.pieces {
            let start = mesh.order.len() as u32;
            match piece.form {
                Form::Triangle(corners) => mesh.order.extend(corners),
                Form::Quad([a, b, c, d]) => mesh.order.extend([a, b, c, a, c, d]),
                Form::Grid(first) => {
                    let numbers = GRID.as_flattened().iter();
                    mesh.order.extend(numbers.map(|at| first + at));
                }
                Form::Polygon(number) => mesh.add(&polygons[number], has_pixels),
            }
            mesh.cover(start, piece.attributes, piece.texture);
        }

        mesh
    }

    /// Adds a polygon, which is in a scene that shows texels as pixels, or in another one.
    fn add(&mut self, polygon: &Polygon, has_pixels: bool) {
        if polygon.vertices.iter().any(|vertex| vertex.place[3] == 0) {
            return;
        }

        let first = self.corners.len() as u32;
        if faces_screen(polygon) {
            let corners = corners(polygon, has_pixels);
            let fan = (1..corners.len() as u32 - 1).flat_map(|at| [0, at, at + 1]);
            self.order.extend(fan.map(|at| first + at));
            self.corners.extend(corners);
        } else {
            let palette = first_colour(polygon.texture, polygon.palette);
            triangles(polygon, |points, triangles| {
                let first = self.corners.len() as u32;
                let numbers = triangles.as_flattened().iter();
                self.order.extend(numbers.map(|at| first + at));
                self.corners.extend(points.iter().map(|point| Corner {
                    place: whole_screen(&polygon.viewport, point.place),
                    shade: point.shade.map(|part| part as f32),
                    texture: point.texture.map(|part| part as f32 / 16.0),
                    attributes: polygon.attributes.0,
                    picture: polygon.texture,
                    palette,
                }));
            });
        }
    }

    /// Takes in how the triangles from a place in the order on cover what is behind them.
    fn cover(&mut self, start: u32, attributes: u32, texture: u32) {
        let end = self.order.len() as u32;
        if start == end {
            return;
        }
        if !is_translucent(attributes, texture) {
            self.opaque = end;
            return;
        }

        let veil = Veil {
            corners: start..end,
            group: Attributes(attributes).group(),
            sets_depth: Attributes(attributes).sets_depth(),
            has_opaque_points: has_varied_alpha(texture),
        };
        match self.veils.last_mut() {
            Some(last) if last.continues_with(&veil) => last.corners.end = end,
            _ => self.veils.push(veil),
        }
    }
}

impl Veil {
    fn continues_with(&self, next: &Self) -> bool {
        let look = |veil: &Self| (veil.group, veil.sets_depth, veil.has_opaque_points);
        look(self) == look(next)
    }
}

/// Returns the corners of a polygon that faces the screen. In a scene that shows texels as pixels,
/// they are on whole pixels of the original.
fn corners(polygon: &Polygon, has_pixels: bool) -> Vec<Corner> {
    let sheet = Sheet::new(polygon);
    let places = match line(polygon) {
        Some(line) => line.to_vec(),
        None if has_pixels && belongs_on_pixels(polygon) => {
            polygon.vertices.iter().map(on_pixels).collect()
        }
        None => {
            let places = polygon.vertices.iter().map(|vertex| vertex.place);
            let places = places.map(|place| place.map(f64::from));
            let viewport = &polygon.viewport;
            places.map(|place| whole_screen(viewport, place)).collect()
        }
    };

    let corner = |(vertex, place): (&Vertex, [f32; 4])| Corner {
        place,
        shade: vertex.shade.map(|part| part as f32),
        texture: match &sheet {
            Some(sheet) => sheet.point(vertex, has_pixels),
            None => vertex.texture.map(texels),
        },
        attributes: polygon.attributes.0,
        picture: polygon.texture,
        palette: first_colour(polygon.texture, polygon.palette),
    };
    polygon.vertices.iter().zip(places).map(corner).collect()
}

/// Converts sixteenths of a texel.
fn texels(part: i32) -> f32 {
    part as f32 / 16.0
}

/// An upright picture on the screen, at least as large as its texture.
///
/// The original leaves out parts of pixels, so the points of the texture can start and end anywhere
/// within a texel. Larger pictures would show a part of the next one.
struct Sheet {
    /// The first and the last point of the texture, on each axis.
    ends: [[i32; 2]; 2],
    /// Pixels that it covers, on each axis.
    pixels: [i32; 2],
    /// Texels in each pixel, on each axis.
    steps: [f32; 2],
    /// What has to be taken away from points, so that texels start at whole ones.
    excess: [f32; 2],
}

impl Sheet {
    /// Returns the picture that a polygon shows, if it does.
    fn new(polygon: &Polygon) -> Option<Self> {
        if polygon.texture >> 26 & 7 == 0 || !faces_screen(polygon) || !is_upright(polygon) {
            return None;
        }

        let vertices = &polygon.vertices;
        let ends = [0, 1].map(|axis| extremes(vertices.iter().map(|vertex| vertex.texture[axis])));
        let pixels = [0, 1].map(|axis| {
            let [first, last] = extremes(vertices.iter().map(|vertex| vertex.screen[axis]));
            last - first
        });

        let is_large = (0..2).all(|axis| {
            let texels = (ends[axis][1] - ends[axis][0]) >> 4;
            texels > 1 && texels <= pixels[axis] + 1
        });
        let own = vertices.iter().find(|vertex| !vertex.clipped);
        is_large.then(|| Self {
            ends,
            pixels,
            steps: [0, 1].map(|axis| {
                let places = vertices.iter().map(|vertex| vertex.place[axis]);
                let [first, last] = extremes(places);
                let distance = vertices[0].place[3] as f32;
                let half = polygon.viewport.extents[axis] as f32 / 2.0;
                texels(ends[axis][1] - ends[axis][0]) * distance / (last - first) as f32 / half
            }),
            excess: own.map_or([0.0; 2], |vertex| {
                vertex.texture.map(|part| texels(part & 15))
            }),
        })
    }

    /// Tells whether each texel is a pixel of the original, as in writing.
    fn has_pixels(&self) -> bool {
        (0..2).all(|axis| {
            let texels = (self.ends[axis][1] - self.ends[axis][0]) >> 4;
            (texels - self.pixels[axis]).abs() <= 1
        })
    }

    /// Returns the point of the texture for a vertex.
    fn point(&self, vertex: &Vertex, has_pixels: bool) -> [f32; 2] {
        std::array::from_fn(|axis| {
            let part = vertex.texture[axis];
            let [first, last] = self.ends[axis];
            // The original never reaches the last point, only the pixel before it.
            let step = (last - first) / self.pixels[axis];
            let end = (((last - step) >> 4) + 1) as f32;
            if has_pixels && self.has_pixels() {
                let start = (first >> 4) as f32;
                let whole = start + self.pixels[axis] as f32 * self.steps[axis];
                return if part == first { start } else { end.min(whole) };
            }
            if vertex.clipped {
                return texels(part) - self.excess[axis];
            }

            if part == last {
                end
            } else {
                (part >> 4) as f32
            }
        })
    }
}

/// Returns the lowest and the highest number.
fn extremes(numbers: impl Iterator<Item = i32>) -> [i32; 2] {
    numbers.fold([i32::MAX, i32::MIN], |[lowest, highest], number| {
        [lowest.min(number), highest.max(number)]
    })
}

/// Tells whether all of a polygon is equally far away.
fn faces_screen(polygon: &Polygon) -> bool {
    let distance = polygon.vertices[0].place[3];
    let mut vertices = polygon.vertices.iter();
    vertices.all(|vertex| vertex.place[3] == distance)
}

/// Tells whether all sides of a polygon follow the rows and columns of the screen.
fn is_upright(polygon: &Polygon) -> bool {
    let vertices = &polygon.vertices;
    let following = vertices.iter().cycle().skip(1);

    vertices.iter().zip(following).all(|(vertex, next)| {
        let [across, down] = [0, 1].map(|axis| vertex.screen[axis] != next.screen[axis]);
        !(across && down)
    })
}

/// Returns the corners of a slanted line that is thinner than a pixel of the original, which draws
/// all of them as wide as that.
fn line(polygon: &Polygon) -> Option<[[f32; 4]; 4]> {
    if !is_slanted_shape(polygon) || !faces_screen(polygon) {
        return None;
    }

    let places: Vec<_> = polygon.vertices.iter().map(|vertex| vertex.place).collect();
    let corners: [[i32; 4]; 4] = places.try_into().ok()?;
    let half = [WIDTH, HEIGHT].map(|side| side as f32 / 2.0);
    let corners = corners.map(|place| {
        let [x, y, _, distance] = whole_screen(&polygon.viewport, place.map(f64::from));
        [x / distance * half[0], y / distance * half[1]]
    });
    let length = |[x, y]: [f32; 2]| x.hypot(y);
    let between = |from: [f32; 2], to: [f32; 2]| [to[0] - from[0], to[1] - from[1]];
    let middle = |a: usize, b: usize| [0, 1].map(|at| (corners[a][at] + corners[b][at]) / 2.0);

    // The short sides are its ends.
    let is_end = |a: usize, b: usize| length(between(corners[a], corners[b])) < 1.0;
    let first = [0, 1].into_iter().find(|first| {
        let [a, b, c, d] = [0, 1, 2, 3].map(|step| (first + step) % 4);
        is_end(a, b) && is_end(c, d)
    })?;
    let [a, b, c, d] = [0, 1, 2, 3].map(|step| (first + step) % 4);
    let ends = [middle(a, b), middle(c, d)];
    let way = between(ends[0], ends[1]);
    if length(way) < 1.0 {
        return None;
    }

    let [right, up] = way.map(|part| part / length(way) / 2.0);
    let distance = polygon.vertices[0].place[3] as f32;
    let mut line = [[0.0; 4]; 4];
    for (at, [x, y], side) in [
        (a, ends[0], 1.0),
        (b, ends[0], -1.0),
        (c, ends[1], -1.0),
        (d, ends[1], 1.0),
    ] {
        let [x, y] = [x - up * side, y + right * side];
        line[at] = [
            x / half[0] * distance,
            y / half[1] * distance,
            distance / 2.0,
            distance,
        ];
    }

    Some(line)
}

/// Tells whether a polygon has no texture, and sides that do not follow the rows and columns.
fn is_slanted_shape(polygon: &Polygon) -> bool {
    polygon.texture >> 26 & 7 == 0 && !is_upright(polygon)
}

/// Tells whether a polygon belongs on whole pixels of the original if others show texels as pixels.
fn belongs_on_pixels(polygon: &Polygon) -> bool {
    // Slanted lines would lose their width.
    faces_screen(polygon) && !is_slanted_shape(polygon)
}

/// Returns the position of a vertex in the visible space of the whole screen, on the pixel where
/// the original has it.
fn on_pixels(vertex: &Vertex) -> [f32; 4] {
    let [x, y] = vertex.screen.map(|part| part as f32);
    let distance = vertex.place[3] as f32;

    [
        (x * 2.0 / WIDTH as f32 - 1.0) * distance,
        (1.0 - y * 2.0 / HEIGHT as f32) * distance,
        distance / 2.0,
        distance,
    ]
}

/// Returns where the colours of a texture start, counted in colours.
pub(super) fn first_colour(texture: u32, palette: u16) -> u32 {
    let unit = if texture >> 26 & 7 == 2 { 4 } else { 8 };
    u32::from(palette) * unit
}

/// Converts a position in the visible space of a part of the screen to that of the whole screen.
pub(super) fn whole_screen(viewport: &Viewport, [x, y, _, distance]: [f64; 4]) -> [f32; 4] {
    let [left, top] = viewport.starts.map(f64::from);
    let [width, height] = viewport.extents.map(f64::from);

    // Twice the pixels from the left and upper end of the screen, times the distance.
    let across = (x + distance) * width + 2.0 * left * distance;
    let down = (distance - y) * height + 2.0 * top * distance;

    [
        across / WIDTH as f64 - distance,
        distance - down / HEIGHT as f64,
        distance / 2.0,
        distance,
    ]
    .map(|part| part as f32)
}
