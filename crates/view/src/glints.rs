use std::{collections::VecDeque, sync::Arc};

use perihelion_game::{GameData, Glints};
use perihelion_graphics::{Glitter, GlitterLooks, Object, Picture, Rows, SpriteSheet, WIDTH};

use crate::{Shot, ViewError, props::parse};

/// How bright glints and what is behind them are.
const GLOW: [i32; 2] = [5, 16];
/// The first picture of a glint.
const FIRST: usize = 0x40;

/// Draws glints on the white spots of earlier pictures.
#[derive(Debug)]
pub struct GlintView {
    sheet: SpriteSheet,
    /// The same sprites for the graphics card.
    looks: Arc<GlitterLooks>,
    /// The last two pictures of each screen, as the hardware copies them.
    shown: [VecDeque<Arc<Shot>>; 2],
}

impl GlintView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        let path = "/data/Cg/obd/debugfont.obd".to_owned();
        let sheet = parse(data, path, SpriteSheet::parse)?;

        Ok(Self {
            looks: Arc::new(looks(&sheet)),
            sheet,
            shown: Default::default(),
        })
    }

    /// Keeps a screen, whose bright spots glint in the second picture after it.
    pub fn watch(&mut self, shot: &Arc<Shot>, layer: usize) {
        const DELAY: usize = 2;

        let shown = &mut self.shown[layer];
        shown.push_back(Arc::clone(shot));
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

    /// Returns the glints on a screen that only the graphics card can find, if there are any.
    pub fn glitter(&self, glints: &Glints, layer: usize) -> Option<Glitter> {
        let shown = self.shown[layer].front()?;

        Some(Glitter {
            source: shown.keepsake().filter(|_| glints.is_on_screen())?,
            starts: glints.starts.clone(),
            glow: GLOW,
            looks: Arc::clone(&self.looks),
        })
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
        const STEP: usize = Glitter::STEP;
        const WHITE: u16 = 0x7fff;

        let shown = self.shown[layer]
            .front()
            .filter(|shot| glints.is_on_screen() && shot.keepsake().is_none());
        // The rows of a search are all equally far apart.
        let shown = shown.zip(glints.starts.first()).map(|(shot, [_, y])| {
            let first = *y as usize % STEP;
            let rows = Rows {
                first,
                step: STEP,
                columns: 1,
            };
            shot.rows(rows).texture(1)
        });
        let is_white = |x: usize, y: i32| {
            let at = y as usize / STEP * WIDTH + x;
            shown
                .as_ref()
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
                let looks = FIRST + x / 4 % Glitter::LOOKS;
                self.sheet.picture(looks, [x as i32, y])
            })
            .map(|glint| Object {
                is_brief: true,
                ..glint
            })
            .collect()
    }
}

/// Puts the sprites of glints next to each other.
fn looks(sheet: &SpriteSheet) -> GlitterLooks {
    const SIZE: usize = Glitter::SIZE;

    let mut looks = [[0; 4]; Glitter::LOOKS * SIZE * SIZE];
    for (look, cutout) in sheet.cutouts().skip(FIRST).take(Glitter::LOOKS).enumerate() {
        for (at, index) in cutout.pixels.iter().enumerate() {
            let colour = index.and_then(|index| sheet.palette.get(usize::from(index)));
            let Some(colour) = colour else {
                continue;
            };
            let [red, green, blue] = [0, 5, 10].map(|shift| ((colour >> shift & 31) << 1) as u8);
            let row = at / SIZE * Glitter::LOOKS * SIZE;
            looks[row + look * SIZE + at % SIZE] = [red, green, blue, 1];
        }
    }

    looks
}
