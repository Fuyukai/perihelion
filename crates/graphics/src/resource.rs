use crate::{
    Object, Plane,
    bytes::{half, halves, word},
};

/// Tiles in a row of a background.
pub(crate) const ROW: i32 = 32;

/// A moment at which an animation changes its picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// Step at which the picture appears.
    pub step: u16,
    /// Number of the picture.
    pub picture: u16,
}

/// A sequence of pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Animation {
    /// Whether it starts again after its last step.
    pub repeats: bool,
    /// The pictures, in order.
    pub keys: Vec<Key>,
}

impl Animation {
    /// Returns the picture that shows after a number of steps.
    pub fn picture(&self, age: u32) -> Option<u16> {
        let last = u32::from(self.keys.last()?.step);
        let step = if self.repeats {
            age % (last + 1)
        } else {
            age.min(last)
        };

        let key = self.keys.iter().rfind(|key| u32::from(key.step) <= step)?;
        Some(key.picture)
    }

    /// Returns the pictures that have shown until now, the latest one last.
    ///
    /// Pictures can leave out what is the same as before, so that all of them are needed to
    /// know what shows. Those before the last repetition are not among them.
    pub fn pictures(&self, age: u32) -> impl Iterator<Item = u16> {
        let steps = self.keys.last().map_or(0, |key| u32::from(key.step)) + 1;
        let is_again = self.repeats && age >= steps;
        let step = if self.repeats { age % steps } else { age };

        let before = self.keys.iter().filter(move |_| is_again);
        let now = self
            .keys
            .iter()
            .take_while(move |key| u32::from(key.step) <= step);
        before.chain(now).map(|key| key.picture)
    }

    /// Reads the animations of a file.
    fn read(file: &[u8], table: usize, count: usize, keys: usize) -> Option<Vec<Self>> {
        (0..count)
            .map(|index| {
                let header = word(file, table + index * 8)?;
                let first = usize::from(half(file, header + 6)?);
                let keys = (first..first + usize::from(half(file, header + 4)?))
                    .map(|key| {
                        Some(Key {
                            step: half(file, keys + key * 8)?,
                            picture: half(file, keys + key * 8 + 2)?,
                        })
                    })
                    .collect::<Option<_>>()?;

                Some(Self {
                    repeats: half(file, header)? == 1,
                    keys,
                })
            })
            .collect()
    }
}

/// A background, with pictures that can be put on it (`.bgd`).
#[derive(Debug, Clone)]
pub struct Backdrop {
    /// Its colours.
    pub palette: Vec<u16>,
    /// Its animations.
    pub animations: Vec<Animation>,
    pub(crate) tiles: Vec<u8>,
    pub(crate) map: Vec<u16>,
    /// Tiles in a row of the map.
    pub(crate) columns: usize,
    pub(crate) pictures: Vec<Vec<[u16; 2]>>,
}

impl Backdrop {
    /// Reads a file.
    pub fn parse(file: &[u8]) -> Option<Self> {
        let tiles = word(file, 0x18)?;
        let tiles = file.get(tiles..tiles + usize::from(half(file, 0x0a)?))?;
        let pictures = (0..word(file, 0x24)?)
            .map(|index| {
                let entry = word(file, 0x28)? + index * 8;
                let cells = halves(file, word(file, entry)?, word(file, entry + 4)? * 2)?;
                Some(cells.as_chunks().0.to_vec())
            })
            .collect::<Option<_>>()?;

        Some(Self {
            palette: halves(file, word(file, 0x1c)?, usize::from(half(file, 0x10)? / 2))?,
            animations: Animation::read(
                file,
                word(file, 0x30)?,
                word(file, 0x2c)?,
                word(file, 0x34)?,
            )?,
            tiles: tiles.to_vec(),
            map: halves(file, word(file, 0x20)?, usize::from(half(file, 0x16)? / 2))?,
            columns: half(file, 0x12)?.into(),
            pictures,
        })
    }

    /// Returns the background as a plane whose colours start at a bank of the palette.
    pub fn plane(&self, priority: u8, bank: u8) -> Plane {
        let mut plane = Plane::new(
            self.tiles.clone(),
            [self.columns, self.map.len()],
            priority,
            bank,
        );
        for (cell, entry) in plane.map.iter_mut().zip(&self.map) {
            *cell = entry.wrapping_add(u16::from(bank) << 12);
        }

        plane
    }

    /// Replaces tiles of a plane, from the `first` on, with those of this background.
    pub fn replace_tiles(&self, plane: &mut Plane, first: usize) {
        const TILE_SIZE: usize = 32;

        let places = plane.tiles.iter_mut().skip(first * TILE_SIZE);
        for (place, tile) in places.zip(&self.tiles) {
            *place = *tile;
        }
    }

    /// Adds a tile to a picture, at a column and a row.
    ///
    /// The entry has the tile and its colours, as in the map.
    pub fn add_tile(&mut self, picture: usize, [column, row]: [u16; 2], entry: u16) {
        if let Some(cells) = self.pictures.get_mut(picture) {
            cells.push([column + row * ROW as u16, entry]);
        }
    }

    /// Puts a picture on a plane, with its corner at a tile.
    pub fn paint(&self, plane: &mut Plane, picture: u16, [x, y]: [i32; 2]) {
        let bank = u16::from(plane.bank) << 12;

        for [cell, entry] in self
            .pictures
            .get(usize::from(picture))
            .into_iter()
            .flatten()
        {
            let at = i32::from(*cell) + x + y * ROW;
            let cell = usize::try_from(at)
                .ok()
                .and_then(|at| plane.map.get_mut(at));

            if let Some(cell) = cell {
                *cell = entry.wrapping_add(bank);
            }
        }
    }
}

/// Sprites, and pictures made of them (`.obd`).
#[derive(Debug, Clone)]
pub struct SpriteSheet {
    /// Its colours.
    pub palette: Vec<u16>,
    /// Its tiles.
    pub tiles: Vec<u8>,
    /// Its animations.
    pub animations: Vec<Animation>,
    pub(crate) pictures: Vec<Vec<Object>>,
}

impl SpriteSheet {
    /// Reads a file.
    pub fn parse(file: &[u8]) -> Option<Self> {
        let tiles = word(file, 0x18)?;
        let tiles = file.get(tiles..tiles + usize::from(half(file, 0x0a)?))?;
        let pictures = (0..usize::from(half(file, 0x12)?))
            .map(|index| {
                let entry = word(file, 0x20)? + index * 8;
                let objects = halves(file, word(file, entry)?, word(file, entry + 4)? * 4)?;
                Some(
                    objects
                        .as_chunks()
                        .0
                        .iter()
                        .map(|[a, b, c, _]| Object::from_attributes([*a, *b, *c]))
                        .collect(),
                )
            })
            .collect::<Option<_>>()?;

        Some(Self {
            palette: halves(file, word(file, 0x1c)?, usize::from(half(file, 0x10)? / 2))?,
            animations: Animation::read(
                file,
                word(file, 0x24)?,
                usize::from(half(file, 0x14)?),
                word(file, 0x28)?,
            )?,
            tiles: tiles.to_vec(),
            pictures,
        })
    }

    /// Returns the sprites that an animation shows after a number of steps, moved by an offset.
    pub fn objects(
        &self,
        animation: usize,
        age: u32,
        [x, y]: [i32; 2],
    ) -> impl Iterator<Item = Object> {
        let picture = self
            .animations
            .get(animation)
            .and_then(|animation| animation.picture(age));

        picture
            .into_iter()
            .flat_map(move |picture| self.picture(picture.into(), [x, y]))
    }

    /// Returns the sprites of a picture, moved by an offset.
    pub fn picture(&self, number: usize, [x, y]: [i32; 2]) -> impl Iterator<Item = Object> {
        self.pictures
            .get(number)
            .into_iter()
            .flatten()
            .map(move |object| Object {
                x: object.x + x,
                y: object.y + y,
                ..*object
            })
    }
}
