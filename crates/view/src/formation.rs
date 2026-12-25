use perihelion_game::{Button, Cell, Face, Formation, FormationQuestion, Game, GameData};
use perihelion_graphics::{Backdrop, Command, Picture, Plane};

use crate::{
    Shot, ViewError,
    panel::paint,
    showroom::{STAGE, ShowroomView, Sign, knob, question, write_menus, write_own, write_rows},
    sky::UPPER,
    stage::load,
};

/// The palette with the colours of what is chosen.
const LIT_BANK: u8 = 5;

/// Draws the screen on which the player arranges the fleet.
#[derive(Debug)]
pub struct FormationView {
    frame: Backdrop,
    room: ShowroomView,
}

impl FormationView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            frame: load(data, "O000BG1")?,
            room: ShowroomView::new(data, "O000BG3", "O000OBJ", &["S001", STAGE])?,
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        formation: &Formation,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let picture = if layer == UPPER {
            let ship = formation.labels.ship.as_ref();
            self.room
                .upper(&formation.room, ship.map(|ship| (ship, ship.name)))
        } else {
            self.lower(game, formation)
        };
        self.room
            .arrange(data, game, &formation.room, layer, picture)
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        formation: &Formation,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        self.room.commands(data, game, &formation.room, layer)
    }

    fn lower(&self, game: &Game, formation: &Formation) -> Picture {
        const LEFT: usize = 0x78;

        let room = &formation.room;
        let mut picture = self.room.lower(
            room,
            &self.frame,
            |plane| write_frame(&self.frame, plane, formation),
            Some(|list: &Backdrop, plane: &mut Plane| {
                write_rows(list, plane, room, LEFT, |mut show, row, y| {
                    write_own(&mut show, row, y);
                });
            }),
            signs(formation),
        );
        picture.object_palette.load(
            LIT_BANK,
            &light_up(self.room.sign_palette(), game.world.clock),
        );
        picture
    }
}

/// Returns the colours of what is chosen, of which six go round with the clock.
fn light_up(palette: &[u16], clock: u32) -> Vec<u16> {
    const BANK_SIZE: usize = 16;
    const MOVING: std::ops::Range<usize> = 10..16;

    let start = usize::from(LIT_BANK) * BANK_SIZE;
    let mut colours = palette[start..start + BANK_SIZE].to_vec();
    colours[MOVING].rotate_left(clock as usize % MOVING.len());
    colours
}

/// Lists everything in front of the list, from front to back.
fn signs(formation: &Formation) -> Vec<Sign> {
    const CLEAR: usize = 0x17;
    const NO_CLEAR: usize = 0x19;
    const GRID: usize = 0x16;
    const CELLS: usize = 0x1a;

    let numbers = (0..).zip(formation.cells).filter_map(|(place, cell)| {
        let (number, at) = number_sign(formation, place, cell)?;
        Some((number, 0, at))
    });
    let cells = (0..).zip(formation.cells).map(|(place, cell)| {
        let is_lit = place == formation.chosen && (formation.carried.is_some() || cell.number != 0);
        (CELLS + 2 * place + usize::from(is_lit), 0, [0, 0])
    });
    let clear = if formation.can_clear { CLEAR } else { NO_CLEAR };

    let asked = formation.inquiry.iter();
    asked
        .flat_map(|inquiry| question(inquiry, text(inquiry.question)))
        .chain([knob(&formation.room), (clear, 0, [0, 0])])
        .chain(numbers)
        .chain(cells)
        .chain([(GRID, 0, [0, 0])])
        .collect()
}

/// Returns the animation with the number of a place, and where that is, unless there is none.
fn number_sign(formation: &Formation, place: usize, cell: Cell) -> Option<(usize, [i32; 2])> {
    const NUMBERS: usize = 0x2c;
    const LOOKS: usize = 4;
    const SPACING: i32 = 24;
    const LEFT: i32 = 24;
    const TOP: i32 = 40;
    const HALF: i32 = 8;

    let index = usize::try_from(cell.number).ok()?.checked_sub(1)?;
    let is_chosen = place == formation.chosen;
    let is_carried = formation.carried == Some(cell.number);
    let look = match (cell.is_taken, is_chosen) {
        (false, _) if is_chosen || is_carried => 0,
        (false, _) => 1,
        (true, false) => 2,
        (true, true) => 3,
    };

    let at = if is_carried {
        formation.pointer.map(|value| value - HALF)
    } else {
        let [column, row] = [place % 3, place / 3].map(|cell| i32::try_from(cell).unwrap_or(0));
        [LEFT + column * SPACING, TOP + row * SPACING]
    };
    Some((NUMBERS + index * LOOKS + look, at))
}

/// Returns the animation with the text of a question.
const fn text(question: FormationQuestion) -> usize {
    match question {
        FormationQuestion::Accept => 2,
        FormationQuestion::Abandon => 3,
        FormationQuestion::NoFlagship => 4,
        FormationQuestion::Missing => 5,
        FormationQuestion::BadFlagship => 6,
    }
}

/// Writes the buttons and menus.
fn write_frame(backdrop: &Backdrop, plane: &mut Plane, formation: &Formation) {
    const HEADING: i32 = 0xf;
    const DONE: i32 = 0x1f;
    const KEY_PANELS: [i32; 2] = [0x33, 0x35];

    let mut show =
        |animation: i32, age: u32, at: [i32; 2]| paint(backdrop, plane, animation, age, at);
    let labels = &formation.labels;
    let buttons = &labels.buttons;
    let look = |[ready, pressed, off]: [i32; 3], button: Button| match button.face {
        Face::Ready => (ready, button.age),
        Face::Pressed => (pressed, button.age),
        Face::Off => (off, button.age),
    };
    // The original draws the last two buttons in the same place of its list.
    let leaving = match buttons.done.face {
        Face::Pressed => (DONE, buttons.done.age),
        Face::Ready | Face::Off => look([0x16, 0x17, 0x20], buttons.back),
    };

    for (animation, age) in [
        (HEADING, 0),
        look([0x13, 0x14, 0x15], buttons.equip),
        leaving,
        look([0x1c, 0x1d, 0x1c], buttons.flip),
    ] {
        show(animation, age, [0, 0]);
    }
    write_menus(
        &mut |animation, at| show(animation, 0, at),
        labels.order,
        KEY_PANELS,
    );
}
