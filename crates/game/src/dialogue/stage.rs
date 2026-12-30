use serde::{Deserialize, Serialize};

use super::{Glyph, Item, Mark, Portrait};

/// The last character of the font that shows nothing.
pub(super) const BLANK: u16 = 1;

const NAMELESS_PLATE: u16 = 200;
const PLATE_FRAME: u16 = 201;
const EMPTY_PLATE: u16 = 0;
const NAME_LEFT: i32 = 2;

const FULL_LEVEL: i32 = 31;
const LEVEL_STEP: i32 = 2;
/// Level at which the portrait starts to show.
const VISIBLE_LEVEL: i32 = 4;
const SLIDE_START: i32 = 8;
const SLIDE_RATE: f32 = 0.35;

/// Steps that the moving marks make in one pass.
pub(super) const MARK_STEPS: u32 = 2;

/// Everything on the lower screen that is not in three dimensions.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stage {
    /// The speaker's portrait.
    pub figure: Figure,
    /// Pictures that make up the nameplate, in the order in which they are put on.
    pub plates: Vec<Plate>,
    /// Whether the window behind the text shows.
    pub window: bool,
    /// Number of choices that have a box.
    pub boxes: i32,
    /// Row of the choice that has been pressed, and the age of its look.
    pub pressed: Option<(i32, u32)>,
    /// Age of the mark that invites the player to continue, if it shows.
    pub prompt: Option<u32>,
    /// Age of the mark that shows while the dialogue is hidden.
    pub resume: Option<u32>,
    /// Characters that show.
    pub glyphs: Vec<Glyph>,
    /// How far a shake moves the portrait to the left and up.
    pub figure_shift: [i32; 2],
    /// How far a shake moves the cutscene to the left.
    pub scene_shift: i32,
    /// Whether the cutscene fades to white, and not to black.
    pub fades_to_white: bool,
    speaker: i16,
}

/// A portrait on its way onto the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Figure {
    /// Number of the nameplate, times 100, plus the number of the expression.
    pub number: i16,
    /// How far it still is to the left of its place.
    pub offset: i32,
    level: i32,
}

impl Figure {
    /// Returns the brightness in sixteenths below the full one, if the portrait shows.
    pub fn darkness(self) -> Option<i32> {
        (self.level >= VISIBLE_LEVEL).then_some(16 - self.level / 2)
    }
}

/// A picture on the nameplate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plate {
    /// Number of its animation.
    pub animation: u16,
    /// Column of its left edge, in tiles.
    pub column: i32,
}

/// What the marks and boxes depend on.
pub(super) struct Marks {
    pub hidden: bool,
    pub window: bool,
    pub prompt: bool,
    pub boxes: i32,
    pub pressed: Option<(i32, u32)>,
}

impl Stage {
    /// Shows or removes the window, the boxes, and the marks.
    pub(super) fn mark(&mut self, marks: &Marks) {
        let age = |age: Option<u32>| Some(age.map_or(0, |age| age + MARK_STEPS));

        self.window = marks.window && !marks.hidden;
        self.boxes = if marks.hidden { 0 } else { marks.boxes };
        self.pressed = marks.pressed;
        self.prompt = age(self.prompt).filter(|_| self.window && marks.prompt);
        self.resume = age(self.resume).filter(|_| marks.hidden);
    }

    /// Lets the marks move on while nothing else changes any more.
    pub(super) fn age_marks(&mut self) {
        for age in [&mut self.prompt, &mut self.resume].into_iter().flatten() {
            *age += MARK_STEPS;
        }
    }

    /// Shows the characters that the reveal has reached.
    pub(super) fn write(&mut self, items: &[Item]) {
        self.glyphs = items
            .iter()
            .filter(|item| item.delay == 0)
            .filter_map(|item| match item.mark {
                Mark::Text(glyph) => Some(glyph),
                Mark::Choice(glyph) => Some(Glyph {
                    palette: 1,
                    ..glyph
                }),
                Mark::Code(_) => None,
            })
            .filter(|glyph| glyph.code > BLANK)
            .collect();
    }

    /// Follows the speaker with the portrait and the nameplate.
    pub(super) fn follow(
        &mut self,
        speaker: i16,
        portraits: &[Option<Portrait>; 2],
        hidden: bool,
        style: i32,
    ) {
        let slot = portraits
            .iter()
            .position(|portrait| portrait.is_some_and(|portrait| portrait.number == speaker));

        if self.speaker != speaker {
            self.speaker = speaker;

            if let Some(slot) = slot.filter(|_| speaker >= 0) {
                self.figure = Figure {
                    number: speaker,
                    offset: if slot == 0 { SLIDE_START } else { -SLIDE_START },
                    level: 0,
                };
            }
        }

        if hidden || speaker < 0 {
            self.put(EMPTY_PLATE, 0);
        } else if slot.is_some() {
            match style {
                0 => {
                    self.put(speaker.unsigned_abs() / 100, NAME_LEFT);
                    self.put(PLATE_FRAME, 0);
                }
                1 => {
                    self.put(NAMELESS_PLATE, NAME_LEFT);
                    self.put(PLATE_FRAME, 0);
                }
                2 => self.put(EMPTY_PLATE, NAME_LEFT),
                _ => {}
            }
        }

        let figure = &mut self.figure;
        if speaker < 0 {
            figure.level -= LEVEL_STEP;
        } else {
            figure.offset = slide(figure.offset);
            figure.level += LEVEL_STEP;
        }
        figure.level = figure.level.clamp(0, FULL_LEVEL);
    }

    /// Completes the movements of the portrait.
    pub(super) const fn settle(&mut self) {
        self.figure.offset = 0;
        self.figure.level = if self.speaker < 0 { 0 } else { FULL_LEVEL };
        self.figure_shift = [0; 2];
        self.scene_shift = 0;
    }

    fn put(&mut self, animation: u16, column: i32) {
        let plate = Plate { animation, column };
        self.plates.retain(|other| *other != plate);
        self.plates.push(plate);
    }
}

/// Moves a portrait closer to its place.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the original calculates with small floating-point numbers"
)]
fn slide(offset: i32) -> i32 {
    let offset = offset as f32;
    (offset - SLIDE_RATE * offset) as i32
}
