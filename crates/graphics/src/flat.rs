use std::ops::Range;

use crate::SpaceFrame;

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
#[derive(Debug, Clone)]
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

/// A background.
#[derive(Debug, Clone)]
pub struct Plane {
    /// Planes and sprites with a lower number cover those with a higher one.
    pub priority: u8,
    /// How far the picture moves to the left and up.
    pub scroll: [i32; 2],
    /// How bright the plane shows together with what is right behind it, and how bright that
    /// shows, in sixteenths. The plane hides everything behind it without this.
    pub glow: Option<[i32; 2]>,
    /// The part of the screen in which it shows, as columns and rows, if not everywhere.
    pub window: Option<[Range<usize>; 2]>,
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
            glow: None,
            window: None,
            map: vec![0; cells.max(MAP_SIZE * MAP_SIZE)],
            blocks: columns.div_ceil(MAP_SIZE).max(1),
            bank,
            tiles,
        }
    }

    /// Returns the bank and the index of the colour of a pixel, unless it is transparent.
    fn pixel(&self, x: usize, y: usize) -> Option<(u16, u8)> {
        const BLOCK_SIZE: usize = MAP_SIZE * 8;

        if let Some([columns, rows]) = &self.window
            && !(columns.contains(&x) && rows.contains(&y))
        {
            return None;
        }

        let columns = self.blocks * MAP_SIZE;
        let rows = self.map.len() / columns;
        let [x, y] =
            [(x, self.scroll[0], columns), (y, self.scroll[1], rows)].map(|(at, scroll, tiles)| {
                let extent = i32::try_from(tiles * 8).unwrap_or(i32::MAX);
                let at = i32::try_from(at).unwrap_or(i32::MAX);
                usize::try_from((at + scroll).rem_euclid(extent)).unwrap_or_default()
            });

        let block = y / BLOCK_SIZE * self.blocks + x / BLOCK_SIZE;
        let row = block * MAP_SIZE + y % BLOCK_SIZE / 8;
        let entry = *self.map.get(row * MAP_SIZE + x % BLOCK_SIZE / 8)?;
        let x = if entry & 0x400 != 0 { 7 - x % 8 } else { x % 8 };
        let y = if entry & 0x800 != 0 { 7 - y % 8 } else { y % 8 };
        let index = texel(&self.tiles, usize::from(entry & 0x3ff), x, y);

        (index != 0).then_some((entry >> 12, index))
    }
}

/// A sprite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
        }
    }

    /// Tells whether a row of the screen passes through the sprite.
    fn covers_row(&self, y: usize) -> bool {
        distance(y, self.y, self.size[1] * 8, 256).is_some()
    }

    /// Returns the index of the colour of a pixel, unless it is transparent.
    fn pixel(&self, tiles: &[u8], x: usize, y: usize) -> Option<u8> {
        let size = self.size.map(|tiles| tiles * 8);
        let mut x = distance(x, self.x, size[0], 512)?;
        let mut y = distance(y, self.y, size[1], 256)?;
        if self.mirrored[0] {
            x = size[0] - 1 - x;
        }
        if self.mirrored[1] {
            y = size[1] - 1 - y;
        }

        let tile = usize::from(self.tile) + y / 8 * self.size[0] + x / 8;
        let index = texel(tiles, tile, x % 8, y % 8);

        (index != 0).then_some(index)
    }
}

/// Measures how far a position is into an extent, on an axis that wraps around at a span.
fn distance(at: usize, start: i32, extent: usize, span: i32) -> Option<usize> {
    let distance = i32::try_from(at).ok()? - start;
    let distance = usize::try_from(distance.rem_euclid(span)).ok()?;

    (distance < extent).then_some(distance)
}

/// Reads a pixel of a tile with 16 colours. Tiles that do not exist are transparent.
fn texel(tiles: &[u8], tile: usize, x: usize, y: usize) -> u8 {
    let pair = tiles
        .get(tile * TILE_SIZE + y * 4 + x / 2)
        .copied()
        .unwrap_or_default();

    pair >> (x % 2 * 4) & 15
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

/// The parts of a screen that are not in three dimensions.
#[derive(Debug, Clone, Default)]
pub struct Picture {
    /// Colours of the planes. The first one fills the screen where nothing else is.
    pub plane_palette: Palette,
    /// Colours of the sprites.
    pub object_palette: Palette,
    /// Tiles of the sprites.
    pub object_tiles: Vec<u8>,
    /// Planes, each with its fade. The first covers the others if they have the same priority.
    pub planes: Vec<(Plane, Fade)>,
    /// Sprites. The first covers the others.
    pub objects: Vec<Object>,
    /// The part of the screen in which sprites show, as columns and rows, if not everywhere.
    pub object_window: Option<[Range<usize>; 2]>,
    /// How bright sprites show together with what is behind them, and how bright that shows, in
    /// sixteenths. They hide everything behind them without this.
    pub object_glow: Option<[i32; 2]>,
    /// Priority of the scene in three dimensions, which any plane of the same priority is behind.
    pub scene_priority: u8,
    /// How far that scene moves to the left.
    pub scene_shift: i32,
    /// Fade of that scene.
    pub scene_fade: Fade,
    /// Sixteenths of the way to white, for the whole screen.
    pub whiteness: i32,
}

/// What a pixel belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Sprites,
    Plane(usize),
}

/// The foremost pixel of planes and sprites.
#[derive(Debug, Clone, Copy)]
struct Cover {
    priority: u8,
    colour: Colour,
    glow: Option<[i32; 2]>,
    source: Source,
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

    /// Returns a smaller copy, as textures have it. It has one of `step` rows and columns.
    pub fn reduced(&self, step: usize) -> Vec<u16> {
        const VISIBLE: u16 = 1 << 15;

        self.pixels
            .as_chunks::<WIDTH>()
            .0
            .iter()
            .step_by(step)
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
    /// Draws the picture over a scene in three dimensions.
    pub fn draw(&self, scene: &SpaceFrame) -> Frame {
        let mut pixels = Vec::with_capacity(WIDTH * HEIGHT);
        for y in 0..HEIGHT {
            let [columns, rows] = self.object_window.clone().unwrap_or([0..WIDTH, 0..HEIGHT]);
            let objects: Vec<_> = self
                .objects
                .iter()
                .take(OBJECT_LIMIT)
                .filter(|object| rows.contains(&y) && object.covers_row(y))
                .collect();

            for x in 0..WIDTH {
                let objects = if columns.contains(&x) {
                    &objects[..]
                } else {
                    &[]
                };
                let behind = || self.scene_colour(scene, x, y);
                let front = self.pixel(objects, [x, y], None);
                let colour = front
                    .filter(|front| front.priority < self.scene_priority)
                    .and_then(|front| {
                        let glow = front.glow?;
                        let next = self.pixel(objects, [x, y], Some(front.source));
                        let next = self.foremost(next, behind)?;
                        Some(mix([front.colour, next], glow))
                    })
                    .or_else(|| self.foremost(front, behind));
                let colour = colour.unwrap_or_else(|| self.plane_palette.colour(0, 0));
                pixels.push(colour);
            }
        }

        Frame {
            pixels,
            whiteness: self.whiteness,
        }
    }

    /// Returns the colour of the scene in three dimensions, unless it is transparent.
    fn scene_colour(&self, scene: &SpaceFrame, x: usize, y: usize) -> Option<Colour> {
        let x = x.checked_add_signed(self.scene_shift.try_into().ok()?)?;
        let pixel = scene.get(y * WIDTH + x).filter(|_| x < WIDTH)?;

        (pixel.alpha != 0).then(|| self.scene_fade.apply(pixel.colour))
    }

    /// Returns the colour of a pixel or of the scene in three dimensions, whichever is in front.
    fn foremost(
        &self,
        cover: Option<Cover>,
        scene: impl FnOnce() -> Option<Colour>,
    ) -> Option<Colour> {
        match cover {
            Some(cover) if cover.priority < self.scene_priority => Some(cover.colour),
            cover => scene().or(cover.map(|cover| cover.colour)),
        }
    }

    /// Returns the foremost pixel of planes and sprites, leaving out one of the sources.
    ///
    /// Only the given sprites are considered.
    fn pixel(
        &self,
        objects: &[&Object],
        [x, y]: [usize; 2],
        without: Option<Source>,
    ) -> Option<Cover> {
        let object = objects
            .iter()
            .filter(|_| without != Some(Source::Sprites))
            .filter_map(|object| Some((object, object.pixel(&self.object_tiles, x, y)?)))
            .min_by_key(|(object, _)| object.priority);
        let plane = self
            .planes
            .iter()
            .enumerate()
            .filter(|(number, _)| without != Some(Source::Plane(*number)))
            .filter_map(|(number, (plane, fade))| Some((plane, fade, number, plane.pixel(x, y)?)))
            .min_by_key(|(plane, ..)| plane.priority);

        if let Some((object, index)) = object
            && plane
                .as_ref()
                .is_none_or(|(plane, ..)| object.priority <= plane.priority)
        {
            return Some(Cover {
                priority: object.priority,
                colour: self.object_palette.colour(object.bank, index),
                glow: self.object_glow,
                source: Source::Sprites,
            });
        }

        plane.map(|(plane, fade, number, (bank, index))| {
            let colour = self.plane_palette.colour(bank, index);
            Cover {
                priority: plane.priority,
                colour: fade.apply(colour),
                glow: plane.glow,
                source: Source::Plane(number),
            }
        })
    }
}
