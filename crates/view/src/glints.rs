use std::collections::VecDeque;

use perihelion_game::{GameData, Glints};
use perihelion_graphics::{Frame, Object, Picture, SpriteSheet, WIDTH};

use crate::{ViewError, props::parse};

/// How bright glints and what is behind them are.
const GLOW: [i32; 2] = [5, 16];

/// Draws glints on the white spots of earlier pictures.
#[derive(Debug)]
pub struct GlintView {
    sheet: SpriteSheet,
    /// The last two pictures of each screen, as the hardware copies them.
    shown: [VecDeque<Vec<u16>>; 2],
}

impl GlintView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        let path = "/data/Cg/obd/debugfont.obd".to_owned();

        Ok(Self {
            sheet: parse(data, path, SpriteSheet::parse)?,
            shown: Default::default(),
        })
    }

    /// Keeps a screen, whose bright spots glint in the second picture after it.
    pub fn watch(&mut self, frame: &Frame, layer: usize) {
        const DELAY: usize = 2;

        let shown = &mut self.shown[layer];
        shown.push_back(frame.reduced(1));
        if shown.len() > DELAY {
            shown.pop_front();
        }
    }

    /// Returns a picture of a screen with only the glints on it.
    pub fn picture(&self, glints: &Glints, layer: usize) -> Picture {
        let mut picture = Picture {
            object_tiles: self.sheet.tiles.clone(),
            objects: self.objects(glints, layer),
            object_glow: Some(GLOW),
            ..Picture::default()
        };
        picture.object_palette.load(0, &self.sheet.palette);
        picture
    }

    /// Adds the glints on a screen to a picture that has sprites of its own.
    pub fn add_to(&self, picture: &mut Picture, glints: &Glints, layer: usize) {
        const TILE_BYTES: usize = 32;
        const BANK_COLOURS: usize = 16;
        /// The bank after those that the other sprites use.
        const BANK: u8 = 15;

        let first_tile = picture.object_tiles.len().div_ceil(TILE_BYTES);
        picture.object_tiles.resize(first_tile * TILE_BYTES, 0);
        picture.object_tiles.extend(&self.sheet.tiles);

        let colours = &self.sheet.palette;
        let colours = &colours[..colours.len().min(BANK_COLOURS)];
        picture.object_palette.load(BANK, colours);
        picture
            .objects
            .extend(self.objects(glints, layer).into_iter().map(|glint| Object {
                tile: glint.tile + first_tile as u16,
                bank: glint.bank + u16::from(BANK),
                ..glint
            }));
    }

    fn objects(&self, glints: &Glints, layer: usize) -> Vec<Object> {
        const FIRST: usize = 0x40;
        const COUNT: usize = 7;
        const STEP: usize = 8;
        const WHITE: u16 = 0x7fff;

        let shown = self.shown[layer].front().filter(|_| glints.is_on_screen());
        let is_white = |x: usize, y: i32| {
            let at = y as usize * WIDTH + x;
            shown
                .and_then(|shown| shown.get(at))
                .is_some_and(|colour| colour & WHITE == WHITE)
                || glints.is_dazzled()
        };

        glints
            .starts
            .iter()
            .flat_map(|[start, y]| (*start as usize..WIDTH).step_by(STEP).map(move |x| (x, *y)))
            .filter(|(x, y)| is_white(*x, *y))
            .flat_map(|(x, y)| {
                let looks = FIRST + x / 4 % COUNT;
                self.sheet.picture(looks, [x as i32, y])
            })
            .collect()
    }
}
