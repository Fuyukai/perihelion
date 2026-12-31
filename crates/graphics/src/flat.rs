use std::{collections::BTreeSet, iter, ops::Range, sync::Arc};

use bytemuck::{Pod, Zeroable};

use crate::{
    SpaceFrame,
    bands::{Rows, draw_rows, split},
};

/// Width of a screen in pixels.
pub const WIDTH: usize = 256;
/// Height of a screen in pixels.
pub const HEIGHT: usize = 192;

const TILE_SIZE: usize = 32;
const BANK_SIZE: usize = 16;
/// Tiles along each side of the blocks that maps are made of.
const MAP_SIZE: usize = 32;

/// The hardware handles no more sprites than this.
const OBJECT_LIMIT: usize = 128;

/// A colour with six bits for each of red, green, and blue.
pub type Colour = [u8; 3];

/// 256 colours in 16 banks, with five bits for each component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette([u16; 256]);

impl Default for Palette {
    fn default() -> Self {
        Self([0; 256])
    }
}

impl Palette {
    /// Sets colours, starting with a bank.
    pub fn load(&mut self, bank: u8, colours: &[u16]) {
        let start = usize::from(bank) * BANK_SIZE;
        for (colour, new) in self.0[start..].iter_mut().zip(colours) {
            *colour = *new;
        }
    }

    fn colour(&self, bank: u16, index: u8) -> Colour {
        expand(self.0[usize::from(bank & 15) * BANK_SIZE + usize::from(index)])
    }
}

/// Converts a palette entry.
fn expand(colour: u16) -> Colour {
    let component = |shift: u16| {
        let five = colour >> shift & 0x1f;
        u8::try_from(five << 1).unwrap_or_default()
    };

    [component(0), component(5), component(10)]
}

/// How far a list has moved that a map has only a part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct List {
    /// Height of the rows that have gone by, and that the map does not have.
    pub passed: i32,
    /// Vertical scroll at which the first row on the map is at the top.
    pub start: i32,
}

/// A background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    /// Planes and sprites with a lower number cover those with a higher one.
    pub priority: u8,
    /// How far the picture moves to the left and up.
    pub scroll: [i32; 2],
    /// The list on it, if its map only has the rows in view.
    pub list: Option<List>,
    /// How bright the plane shows together with what is right behind it, and how bright that
    /// shows, in sixteenths. The plane hides everything behind it without this.
    pub glow: Option<[i32; 2]>,
    /// The part of the screen in which it shows, if not everywhere.
    pub window: Option<Window>,
    pub(crate) map: Vec<u16>,
    /// Number of blocks of the map that are next to each other.
    blocks: usize,
    /// The bank of the palette in which its colours start.
    pub(crate) bank: u8,
    pub(crate) tiles: Vec<u8>,
}

impl Plane {
    /// Creates a plane whose map has a number of tiles in a row, and of cells in total.
    ///
    /// Smaller ones than a screen are filled up.
    pub(crate) fn new(
        tiles: Vec<u8>,
        [columns, cells]: [usize; 2],
        priority: u8,
        bank: u8,
    ) -> Self {
        Self {
            priority,
            scroll: [0; 2],
            list: None,
            glow: None,
            window: None,
            map: vec![0; cells.max(MAP_SIZE * MAP_SIZE)],
            blocks: columns.div_ceil(MAP_SIZE).max(1),
            bank,
            tiles,
        }
    }

    /// Draws on the picture at a cell of the map, without changing it anywhere else.
    ///
    /// `change` gets the column and the row of every pixel, and its colour in the bank of the cell.
    pub fn draw(&mut self, [x, y]: [usize; 2], change: impl Fn([usize; 2], u8) -> u8) {
        const TILE_LIMIT: usize = 0x400;

        let new = self.tiles.len().div_ceil(TILE_SIZE);
        let Some(cell) = self.map.get_mut(y * MAP_SIZE + x) else {
            return;
        };
        if new >= TILE_LIMIT {
            return;
        }

        let (tile, across, down) = (*cell & 0x3ff, *cell & 0x400 != 0, *cell & 0x800 != 0);
        let mut bytes = [0; TILE_SIZE];
        for (row, column) in (0..8).flat_map(|row| (0..8).map(move |column| (row, column))) {
            let from = [
                if across { 7 - column } else { column },
                if down { 7 - row } else { row },
            ];
            let old = texel(&self.tiles, tile.into(), from[0], from[1]);
            bytes[row * 4 + column / 2] |= (change([column, row], old) & 15) << (column % 2 * 4);
        }

        *cell = *cell & 0xf000 | new as u16;
        self.tiles.resize(new * TILE_SIZE, 0);
        self.tiles.extend(bytes);
    }

    /// Fills in the numbers of the colours in a row of the screen, where multiples of the size of a
    /// bank are transparent.
    fn row(&self, screen_row: usize, pixels: &mut [u8; WIDTH]) {
        const BLOCK_SIZE: usize = MAP_SIZE * 8;

        let columns = self.blocks * MAP_SIZE;
        let rows = self.map.len() / columns;
        let [left, y] = [
            (0, self.scroll[0], columns),
            (screen_row, self.scroll[1], rows),
        ]
        .map(|(at, scroll, tiles)| {
            let extent = i32::try_from(tiles * 8).unwrap_or(i32::MAX);
            let at = i32::try_from(at).unwrap_or(i32::MAX);
            usize::try_from((at + scroll).rem_euclid(extent)).unwrap_or_default()
        });
        let first_block = y / BLOCK_SIZE * self.blocks;
        let line = y % BLOCK_SIZE / 8;

        pixels.fill(0);
        // The first tile can start to the left of the screen.
        let mut start = -((left % 8) as isize);
        let mut x = left / 8 * 8;
        while start < WIDTH as isize {
            let block = first_block + x / BLOCK_SIZE;
            let entry = (block * MAP_SIZE + line) * MAP_SIZE + x % BLOCK_SIZE / 8;
            let entry = self.map.get(entry).copied().unwrap_or_default();
            let y = if entry & 0x800 != 0 { 7 - y % 8 } else { y % 8 };
            let texels = texels(&self.tiles, usize::from(entry & 0x3ff), y);

            if texels != 0 {
                let bank = (entry >> 12) as u8 * BANK_SIZE as u8;
                for step in 0..8 {
                    let at = if entry & 0x400 != 0 { 7 - step } else { step };
                    let index = (texels >> (at * 4) & 15) as u8;
                    let place = start.checked_add_unsigned(step);
                    let place = place.and_then(|place| usize::try_from(place).ok());
                    if let Some(pixel) = place.and_then(|place| pixels.get_mut(place)) {
                        *pixel = bank + index;
                    }
                }
            }

            start += 8;
            x = (x + 8) % (columns * 8);
        }

        if let Some(window) = &self.window {
            for (x, pixel) in pixels.iter_mut().enumerate() {
                if !window.shows(x, screen_row) {
                    *pixel = 0;
                }
            }
        }
    }
}

/// A sprite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Object {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width and height in tiles.
    pub size: [usize; 2],
    /// Number of its first tile.
    pub tile: u16,
    /// Bank of the palette.
    pub bank: u16,
    /// It covers planes with the same number or a higher one.
    pub priority: u8,
    /// Whether it is mirrored horizontally and vertically.
    pub mirrored: [bool; 2],
    /// Whether it is only there for one step, and has nothing to do with others that look alike.
    pub is_brief: bool,
}

impl Object {
    /// Decodes the hardware's description of a sprite.
    pub(crate) fn from_attributes([first, second, third]: [u16; 3]) -> Self {
        let long = [[2, 1], [4, 1], [4, 2], [8, 4]];
        let side = usize::from(second >> 14);
        let size = match first >> 14 {
            0 => [1 << side; 2],
            1 => long[side],
            _ => [long[side][1], long[side][0]],
        };

        Self {
            x: i32::from(second & 0x1ff),
            y: i32::from(first & 0xff),
            size,
            tile: third & 0x3ff,
            bank: third >> 12,
            priority: u8::try_from(third >> 10 & 3).unwrap_or_default(),
            mirrored: [second & 0x1000 != 0, second & 0x2000 != 0],
            is_brief: false,
        }
    }

    /// Returns the columns and the indices of the colours that the sprite has in a row of the
    /// screen, without those that are transparent.
    fn row(&self, tiles: &[u8], y: usize) -> impl Iterator<Item = (usize, u8)> {
        let [width, height] = self.size.map(|tiles| tiles * 8);
        let start = self.x;
        let [mirrored, upside_down] = self.mirrored;
        let line =
            distance(y, self.y, height, 256).map(|y| if upside_down { height - 1 - y } else { y });

        line.into_iter().flat_map(move |y| {
            let first = usize::from(self.tile) + y / 8 * self.size[0];

            (0..width).zip(start..).filter_map(move |(x, column)| {
                let column = usize::try_from(column.rem_euclid(512)).ok()?;
                let x = if mirrored { width - 1 - x } else { x };
                let index = texel(tiles, first + x / 8, x % 8, y % 8);

                (index != 0).then_some((column, index))
            })
        })
    }
}

/// Measures how far a position is into an extent, on an axis that wraps around at a span.
fn distance(at: usize, start: i32, extent: usize, span: i32) -> Option<usize> {
    let distance = i32::try_from(at).ok()? - start;
    let distance = usize::try_from(distance.rem_euclid(span)).ok()?;

    (distance < extent).then_some(distance)
}

/// Reads a pixel of a tile with 16 colours. Tiles that do not exist are transparent.
pub(crate) fn texel(tiles: &[u8], tile: usize, x: usize, y: usize) -> u8 {
    let pair = tiles
        .get(tile * TILE_SIZE + y * 4 + x / 2)
        .copied()
        .unwrap_or_default();

    pair >> (x % 2 * 4) & 15
}

/// Reads a row of a tile with 16 colours, with the leftmost pixel in the lowest bits.
fn texels(tiles: &[u8], tile: usize, y: usize) -> u32 {
    let start = tile * TILE_SIZE + y * 4;
    u32::from_le_bytes([0, 1, 2, 3].map(|at| tiles.get(start + at).copied().unwrap_or_default()))
}

/// A change of brightness.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fade(
    /// Sixteenths of the way to black if negative, or to white.
    pub i32,
);

impl Fade {
    /// Changes a colour as the hardware does.
    pub fn apply(self, colour: Colour) -> Colour {
        colour.map(|component| {
            let component = i32::from(component);
            let changed = if self.0 < 0 {
                component - ((component * -self.0 + 7) >> 4)
            } else {
                component + (((63 - component) * self.0 + 8) >> 4)
            };

            u8::try_from(changed).unwrap_or_default()
        })
    }
}

/// Where a plane or sprites show, as columns and rows of the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names say everything")]
pub enum Window {
    Within([Range<usize>; 2]),
    Outside([Range<usize>; 2]),
}

impl Window {
    fn shows(&self, x: usize, y: usize) -> bool {
        let has = |[columns, rows]: &[Range<usize>; 2]| columns.contains(&x) && rows.contains(&y);

        match self {
            Self::Within(area) => has(area),
            Self::Outside(area) => !has(area),
        }
    }
}

/// The parts of a screen that are not in three dimensions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    /// Colours of the planes. The first one fills the screen where nothing else is.
    pub plane_palette: Palette,
    /// Colours of a whole screen row by row, which fill it in place of that first one.
    pub backdrop: Option<Arc<[u16]>>,
    /// Colours of the sprites.
    pub object_palette: Palette,
    /// Tiles of the sprites.
    pub object_tiles: Vec<u8>,
    /// Planes, each with its fade. The first covers the others if they have the same priority.
    pub planes: Vec<(Plane, Fade)>,
    /// Sprites. The first covers the others.
    pub objects: Vec<Object>,
    /// The part of the screen in which sprites show, if not everywhere.
    pub object_window: Option<Window>,
    /// How bright sprites show together with what is behind them, and how bright that shows, in
    /// sixteenths. They hide everything behind them without this.
    pub object_glow: Option<[i32; 2]>,
    /// Whether everything with a glow hides planes and sprites behind it, and only shows together
    /// with the scene in three dimensions, or with the colour that fills the screen.
    pub glows_alone: bool,
    /// Priority of the scene in three dimensions. Sprites with the same one are before it, and
    /// planes behind it.
    pub scene_priority: u8,
    /// How far that scene moves to the left.
    pub scene_shift: i32,
    /// Fade of that scene.
    pub scene_fade: Fade,
    /// Sixteenths of the way to white, for the whole screen.
    pub whiteness: i32,
}

/// What planes and sprites do to a pixel of the scene in three dimensions.
///
/// Shaders read it as it is in memory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct Pane {
    /// Colour before the scene.
    pub front: Colour,
    /// How bright the front shows, in sixteenths. [`Self::BARE`] is added where no glitter shows.
    pub front_glow: u8,
    /// Colour that shows behind the scene, where that is transparent.
    pub back: Colour,
    /// How bright the scene and what is behind it show, in sixteenths.
    pub back_glow: u8,
}

impl Pane {
    /// Marks a pixel that has a sprite, or that sprites do not show on.
    pub const BARE: u8 = 0x80;

    /// Creates a pane that hides the scene.
    fn opaque(front: Colour) -> Self {
        Self {
            front,
            front_glow: 16,
            ..Self::default()
        }
    }

    /// Returns the colour that shows with a pixel of the scene, unless that is transparent.
    fn over(self, scene: Option<Colour>) -> Colour {
        let glow = [self.front_glow & !Self::BARE, self.back_glow].map(i32::from);
        mix([self.front, scene.unwrap_or(self.back)], glow)
    }
}

/// What a layer shows.
enum Content<'picture> {
    /// A plane, with its colours as pixels.
    Plane(&'picture Plane, Box<[Cover; 256]>),
    /// The sprites with a priority.
    Sprites(u8),
}

/// How a layer shows where nothing covers it.
#[derive(Debug, Clone, Copy)]
enum Finish {
    /// It is behind the scene in three dimensions.
    Behind,
    /// It hides the scene, and everything else.
    Opaque,
    /// It shows together with what is behind it, each with its brightness.
    Glow([i32; 2]),
}

/// What there is to know about a layer to combine its pixels with others.
#[derive(Debug, Clone, Copy)]
struct Look {
    finish: Finish,
    has_sprites: bool,
}

/// A pixel of a layer. It is always copied as a whole, which is much faster than part by part.
#[derive(Debug, Clone, Copy)]
#[repr(align(4))]
struct Cover {
    colour: Colour,
    /// Number of the layer, counted from one. Zero is what shows where nothing else is.
    layer: u8,
}

/// The foremost sprite of a pixel.
#[derive(Debug, Clone, Copy)]
struct Speck {
    priority: u8,
    bank: u16,
    index: u8,
}

/// Adds two colours, each with a brightness in sixteenths.
fn mix(colours: [Colour; 2], brightness: [i32; 2]) -> Colour {
    let [front, back] = colours;

    std::array::from_fn(|at| {
        let sum = i32::from(front[at]) * brightness[0] + i32::from(back[at]) * brightness[1];
        u8::try_from(((sum + 8) >> 4).min(63)).unwrap_or_default()
    })
}

/// A screen as the scenes draw it.
///
/// The original shows each one twice in a row: as it is drawn, and as a copy that keeps
/// only five bits of each component.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    /// Pixels row by row, without the brightness of the whole screen.
    pixels: Vec<Colour>,
    /// Sixteenths of the way to white, for the whole screen.
    pub whiteness: i32,
}

impl Frame {
    /// Returns the pixels as they are drawn, row by row.
    pub fn drawn(&self) -> impl Iterator<Item = Colour> {
        self.pixels.iter().map(|colour| self.whiten(*colour))
    }

    /// Returns the pixels of the copy, row by row.
    pub fn copied(&self) -> impl Iterator<Item = Colour> {
        self.pixels
            .iter()
            .map(|colour| self.whiten(colour.map(|component| component & !1)))
    }

    /// Returns some rows of a frame that has all of them.
    pub fn rows(&self, rows: Rows) -> Self {
        let picked = self
            .pixels
            .chunks(WIDTH)
            .skip(rows.first)
            .step_by(rows.step);
        Self {
            pixels: picked.flatten().copied().collect(),
            whiteness: self.whiteness,
        }
    }

    /// Returns a copy as textures have it, with one of `step` columns.
    pub fn texture(&self, step: usize) -> Vec<u16> {
        const VISIBLE: u16 = 1 << 15;

        self.pixels
            .as_chunks::<WIDTH>()
            .0
            .iter()
            .flat_map(|row| row.iter().step_by(step))
            .map(|colour| {
                let [red, green, blue] = colour.map(|component| u16::from(component >> 1));
                red | green << 5 | blue << 10 | VISIBLE
            })
            .collect()
    }

    /// Changes a colour as the brightness of the whole screen does.
    fn whiten(&self, colour: Colour) -> Colour {
        colour.map(|component| {
            let component = i32::from(component);
            let changed = component + (((63 - component) * self.whiteness) >> 4);

            u8::try_from(changed).unwrap_or_default()
        })
    }
}

impl Picture {
    /// Draws some rows of the picture, over the same rows of a scene in three dimensions.
    pub fn draw(&self, scene: &SpaceFrame, rows: Rows) -> Frame {
        let make = |pane: Pane, x, y| pane.over(self.scene_colour(scene, x, y / rows.step));
        Frame {
            pixels: self.each_pixel(rows, make),
            whiteness: self.whiteness,
        }
    }

    /// Returns what the picture does to each pixel of a scene, row by row.
    pub fn panes(&self) -> Vec<Pane> {
        let window = self.object_window.as_ref();

        self.each_pixel(Rows::ALL, |mut pane, x, y| {
            if window.is_some_and(|window| !window.shows(x, y)) {
                pane.front_glow |= Pane::BARE;
            }
            pane
        })
    }

    /// Makes something of each pixel in some rows, row by row.
    fn each_pixel<Pixel: Clone + Default + Send>(
        &self,
        rows: Rows,
        make: impl Fn(Pane, usize, usize) -> Pixel + Sync,
    ) -> Vec<Pixel> {
        let (layers, looks) = self.layers();
        let mut pixels = vec![Pixel::default(); WIDTH * rows.count()];
        draw_rows(split(&mut pixels), |part, pixels| {
            let drawn = part.filter(|y| rows.contains(*y));
            for (y, row) in drawn.zip(pixels.as_chunks_mut::<WIDTH>().0) {
                let covers = self.covers(&layers, y);
                for x in (0..WIDTH).step_by(rows.columns) {
                    row[x] = make(self.pane(&looks, covers[x]), x, y);
                }
            }
        });

        pixels
    }

    /// Returns the planes and the sprites, of which the first cover the others, and how each number of a
    /// layer shows.
    fn layers(&self) -> (Vec<Content<'_>>, Vec<Look>) {
        let finish = |is_before_scene, glow: Option<_>| match glow {
            _ if !is_before_scene => Finish::Behind,
            Some(glow) => Finish::Glow(glow),
            None => Finish::Opaque,
        };
        let priorities: BTreeSet<_> = self.objects.iter().map(|object| object.priority).collect();
        let sprites = priorities.into_iter().map(|priority| {
            let finish = finish(priority <= self.scene_priority, self.object_glow);
            (priority, None, finish)
        });
        let planes = self.planes.iter().map(|layer| {
            let plane = &layer.0;
            let finish = finish(plane.priority < self.scene_priority, plane.glow);
            (plane.priority, Some(layer), finish)
        });

        // Sprites come before planes with the same priority.
        let mut layers: Vec<_> = sprites.chain(planes).collect();
        layers.sort_by_key(|(priority, ..)| *priority);

        let rearmost = Look {
            finish: Finish::Behind,
            has_sprites: false,
        };
        let looks = layers.iter().map(|(_, plane, finish)| Look {
            finish: *finish,
            has_sprites: plane.is_none(),
        });
        let looks = iter::once(rearmost).chain(looks).collect();
        let contents = layers.iter().zip(1..).map(|((priority, plane, _), layer)| {
            let Some((plane, fade)) = plane else {
                return Content::Sprites(*priority);
            };
            let covers = self.plane_palette.0.map(|colour| Cover {
                colour: fade.apply(expand(colour)),
                layer,
            });
            Content::Plane(plane, Box::new(covers))
        });
        (contents.collect(), looks)
    }

    /// Returns the foremost layer of each pixel in a row, and the one right behind it.
    fn covers(&self, layers: &[Content<'_>], y: usize) -> [[Cover; 2]; WIDTH] {
        let sprites = self.sprites(y);
        let mut numbers = [0; WIDTH];
        let mut covers = std::array::from_fn(|x| {
            let rearmost = Cover {
                colour: self.rearmost(x, y),
                layer: 0,
            };
            [rearmost; 2]
        });

        for (at, layer) in layers.iter().enumerate().rev() {
            match layer {
                Content::Plane(plane, colours) => {
                    plane.row(y, &mut numbers);
                    for (cover, index) in covers.iter_mut().zip(numbers) {
                        if usize::from(index) % BANK_SIZE != 0 {
                            *cover = [colours[usize::from(index)], cover[0]];
                        }
                    }
                }
                Content::Sprites(priority) => {
                    for (cover, speck) in covers.iter_mut().zip(&sprites) {
                        let speck = speck.filter(|speck| speck.priority == *priority);
                        if let Some(speck) = speck {
                            let new = Cover {
                                colour: self.object_palette.colour(speck.bank, speck.index),
                                layer: at as u8 + 1,
                            };
                            *cover = [new, cover[0]];
                        }
                    }
                }
            }
        }

        covers
    }

    /// Combines the two foremost layers of a pixel.
    #[inline]
    fn pane(&self, looks: &[Look], covers: [Cover; 2]) -> Pane {
        let mut pane = self.combine(looks, covers);
        if looks[usize::from(covers[0].layer)].has_sprites {
            pane.front_glow |= Pane::BARE;
        }
        pane
    }

    #[inline]
    fn combine(&self, looks: &[Look], [front, next]: [Cover; 2]) -> Pane {
        let glow = match looks[usize::from(front.layer)].finish {
            Finish::Behind => {
                return Pane {
                    back: front.colour,
                    back_glow: 16,
                    ..Pane::default()
                };
            }
            Finish::Opaque => return Pane::opaque(front.colour),
            Finish::Glow(glow) => glow,
        };

        if self.glows_alone && next.layer != 0 {
            return Pane::opaque(front.colour);
        }
        match looks[usize::from(next.layer)].finish {
            Finish::Behind => Pane {
                front: front.colour,
                front_glow: glow[0] as u8,
                back: next.colour,
                back_glow: glow[1] as u8,
            },
            _ => Pane::opaque(mix([front.colour, next.colour], glow)),
        }
    }

    /// Returns the colour that shows where nothing else is.
    fn rearmost(&self, x: usize, y: usize) -> Colour {
        let backdrop = self.backdrop.as_ref();
        let colour = backdrop.and_then(|colours| colours.get(y * WIDTH + x));
        colour.map_or_else(|| self.plane_palette.colour(0, 0), |colour| expand(*colour))
    }

    /// Returns the foremost sprite of each pixel in a row.
    fn sprites(&self, y: usize) -> [Option<Speck>; WIDTH] {
        let mut row = [None; WIDTH];
        for object in self.objects.iter().take(OBJECT_LIMIT) {
            for (x, index) in object.row(&self.object_tiles, y) {
                let window = self.object_window.as_ref();
                if x >= WIDTH || window.is_some_and(|window| !window.shows(x, y)) {
                    continue;
                }

                if row[x].is_none_or(|speck: Speck| object.priority < speck.priority) {
                    row[x] = Some(Speck {
                        priority: object.priority,
                        bank: object.bank,
                        index,
                    });
                }
            }
        }

        row
    }

    /// Returns the colour of the scene in three dimensions, unless it is transparent. `y` counts
    /// the rows that were drawn.
    fn scene_colour(&self, scene: &SpaceFrame, x: usize, y: usize) -> Option<Colour> {
        let x = x.checked_add_signed(self.scene_shift.try_into().ok()?)?;
        let pixel = scene.get(y * WIDTH + x).filter(|_| x < WIDTH)?;

        (pixel.alpha != 0).then(|| self.scene_fade.apply(pixel.colour))
    }
}
