use perihelion_game::{Dialogue, GameData, Glyph};
use perihelion_graphics::{Backdrop, Fade, Object, Picture, SpriteSheet};

use crate::ViewError;

const PLATE_ROW: i32 = 15;
const PLATE_BANK: u8 = 0;
const PORTRAIT_BANK: u8 = 1;
/// Black, which shows where a shake moves the cutscene away.
const BACKDROP: u16 = 0;

const PLATE_PRIORITY: u8 = 0;
const PORTRAIT_PRIORITY: u8 = 2;

const WINDOW: usize = 1;
const CHOICE_BOX: usize = 2;
const PRESSED_BOX: usize = 3;
const RESUME: usize = 9;
const PROMPT: usize = 10;
const MARK_TOP: i32 = 4;
const BOX_LEFT: i32 = 24;

/// Sprites in front of the window that are kept for characters.
const GLYPH_LIMIT: usize = 107;
const FIRST_GLYPH: u16 = 0x103;
const GLYPH_WIDTH: i32 = 8;

/// Draws the parts of the dialogue scene that are not in three dimensions.
#[derive(Debug)]
pub struct StageView {
    plates: Backdrop,
    sheet: SpriteSheet,
    portrait: Option<(i16, Backdrop)>,
}

impl StageView {
    /// Loads the pictures that the scene always needs.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const SHEET: &str = "/data/Cg/obd/T000OBJ.obd";

        Ok(Self {
            plates: load(data, "TA000BG1")?,
            sheet: SpriteSheet::parse(data.file(SHEET)?)
                .ok_or_else(|| ViewError::Format(SHEET.to_owned()))?,
            portrait: None,
        })
    }

    /// Returns the lower screen without its cutscene.
    pub fn picture(&mut self, data: &GameData, dialogue: &Dialogue) -> Result<Picture, ViewError> {
        let stage = &dialogue.stage;
        let mut picture = Picture {
            object_tiles: self.sheet.tiles.clone(),
            objects: self.objects(data, dialogue),
            ..Picture::default()
        };
        picture.object_palette.load(0, &self.sheet.palette);

        let mut plates = self.plates.plane(PLATE_PRIORITY, PLATE_BANK);
        for plate in &stage.plates {
            let animation = self.plates.animations.get(usize::from(plate.animation));
            if let Some(shown) = animation.and_then(|animation| animation.picture(0)) {
                self.plates
                    .paint(&mut plates, shown, [plate.column, PLATE_ROW]);
            }
        }
        picture.plane_palette.load(PLATE_BANK, &self.plates.palette);
        picture.plane_palette.load(0, &[BACKDROP]);
        picture.planes.push((plates, Fade::default()));

        if let Some(darkness) = stage.figure.darkness() {
            let portrait = self.portrait(data, stage.figure.number)?;
            let mut plane = portrait.plane(PORTRAIT_PRIORITY, PORTRAIT_BANK);
            plane.scroll = stage.figure_shift;
            plane.scroll[0] += stage.figure.offset;

            // Only one thing can fade at a time, and the cutscene comes first.
            let steady = dialogue.layers[0].is_steady();
            let fade = Fade(if steady { -darkness } else { 0 });

            picture.plane_palette.load(PORTRAIT_BANK, &portrait.palette);
            picture.planes.push((plane, fade));
        }

        Ok(picture)
    }

    fn portrait(&mut self, data: &GameData, number: i16) -> Result<&Backdrop, ViewError> {
        let portrait = match self.portrait.take() {
            Some(portrait) if portrait.0 == number => portrait,
            _ => {
                let name = format!("v{:03}_{:02}", number / 100, number % 100);
                (number, load(data, &name)?)
            }
        };

        Ok(&self.portrait.insert(portrait).1)
    }

    fn objects(&self, data: &GameData, dialogue: &Dialogue) -> Vec<Object> {
        let stage = &dialogue.stage;
        let mut objects: Vec<_> = stage
            .glyphs
            .iter()
            .take(GLYPH_LIMIT)
            .map(|glyph| character(glyph, data.font.width(glyph.code)))
            .collect();

        // The game puts everything else on the screen twice, one step of its animation apart.
        for step in 0..2 {
            let mut show = |animation, age, at| {
                objects.extend(self.sheet.objects(animation, age + step, at));
            };

            if let Some(age) = stage.resume {
                show(RESUME, age, [0, MARK_TOP]);
            }
            if stage.window {
                show(WINDOW, 0, [0, MARK_TOP]);
            }
            if let Some(age) = stage.prompt {
                show(PROMPT, age, [0, MARK_TOP]);
            }
            for row in 0..stage.boxes.min(4) {
                let (animation, age) = match stage.pressed {
                    Some((pressed, age)) if pressed == row => (PRESSED_BOX, age),
                    _ => (CHOICE_BOX, 0),
                };
                show(animation, age, [BOX_LEFT, 68 - stage.boxes * 16 + row * 32]);
            }
        }

        objects
    }
}

/// Returns the sprite of a character.
fn character(glyph: &Glyph, width: i32) -> Object {
    Object {
        x: glyph.x - (GLYPH_WIDTH - width) / 2,
        y: glyph.y,
        size: [1, 2],
        tile: glyph.code + FIRST_GLYPH,
        bank: u16::try_from(glyph.palette).unwrap_or_default(),
        priority: 0,
        mirrored: [false; 2],
        is_brief: false,
    }
}

/// Loads a background.
pub fn load(data: &GameData, name: &str) -> Result<Backdrop, ViewError> {
    let path = format!("/data/Cg/Bgd/{name}.bgd");
    Backdrop::parse(data.file(&path)?).ok_or(ViewError::Format(path))
}
