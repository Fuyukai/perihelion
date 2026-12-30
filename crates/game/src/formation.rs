use std::sync::Arc;

use perihelion_script::ScriptState;
use serde::{Deserialize, Serialize};

use crate::{
    Button, Choice, DockShip, Face, Flip, GameData, Input, Inquiry, Order, SHIP_COUNT, Showroom,
    World,
    button::hit,
    inquiry::Answers,
    naming::STEADY,
    showroom::{FADE, LOWER, TURN},
    sounds::{Reply, Sounds},
    world::{SHIP_ORDER, SHIP_PLACE, SHIP_SIZE, SHIP_TYPE, set_ship_number, ship_number},
};

/// Places in the formation, three in each row.
pub const CELL_COUNT: usize = 9;
/// The file that says where the buttons are, and the layer with the formation and the answers.
const HIT_MAP: &str = "O000";
const GRID: usize = 1;
const ANSWERS: Answers = Answers {
    file: HIT_MAP,
    layer: GRID,
    yes: 1,
};
/// The number of the flagship.
const FLAGSHIP: i32 = 1;
/// The variable that says that the player has to change the formation.
const MUST_STAY: usize = 2072;

/// What the scene asks the player, or tells them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormationQuestion {
    /// Whether to accept the formation.
    Accept,
    /// Whether to leave everything as it was.
    Abandon,
    /// That no ship is the flagship.
    NoFlagship,
    /// That a ship that has to be in the formation is not.
    Missing,
    /// That a ship cannot be the flagship.
    BadFlagship,
}

/// What the screens do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormationStage {
    /// They let the player do something.
    Idle,
    /// The page on the upper screen turns.
    Flip(Flip),
    /// A question appears, and waits for an answer.
    Ask,
    /// The question disappears.
    Answer,
    /// The player has decided to leave.
    Over,
}

/// A place in the formation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    /// The number of the ship that belongs here, or zero if none can.
    pub number: i32,
    /// Whether a ship has that number.
    pub is_taken: bool,
}

/// The buttons on the lower screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names say everything")]
pub struct FormationButtons {
    pub equip: Button,
    pub back: Button,
    pub done: Button,
    pub flip: Button,
}

impl FormationButtons {
    const NEW: Self = {
        let button = Button {
            face: Face::Ready,
            age: STEADY,
        };

        Self {
            equip: button,
            back: button,
            done: button,
            flip: button,
        }
    };

    fn wait(&mut self) {
        let Self {
            equip,
            back,
            done,
            flip,
        } = self;
        for button in [equip, back, done, flip] {
            button.wait();
        }
    }
}

/// What the buttons and menus show, which is how everything was at the end of the pass before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormationLabels {
    /// What the player has chosen for the list.
    pub order: Order,
    /// The buttons.
    pub buttons: FormationButtons,
    /// The chosen ship, whose name the upper screen shows.
    pub ship: Option<DockShip>,
}

/// The screen on which the player arranges the fleet (FORMATION).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Formation {
    /// The list of ships, and the upper screen.
    pub room: Showroom,
    /// The formation, row by row, each from the back to the front.
    pub cells: [Cell; CELL_COUNT],
    /// Position of the chosen place.
    pub chosen: usize,
    /// The number that the player moves to another place.
    pub carried: Option<i32>,
    /// Where the player holds it.
    pub pointer: [i32; 2],
    /// Whether there was a ship in the formation that could be taken out.
    pub can_clear: bool,
    /// What the screens show of the buttons and menus.
    pub labels: FormationLabels,
    /// The buttons.
    pub buttons: FormationButtons,
    /// A question to the player.
    pub inquiry: Option<Inquiry<FormationQuestion>>,
    /// What the screens do.
    pub stage: FormationStage,
    /// Whether the player has accepted the formation.
    is_accepted: bool,
    /// What the player would get for each of their ships.
    prices: [i32; SHIP_COUNT],
}

impl Formation {
    /// Opens the scene, once the values of the player's ships are known.
    pub(crate) fn open(data: &GameData, world: &mut World, script: &ScriptState) -> Self {
        world.dock.backup = Arc::clone(&world.ships);
        let (cells, chosen) = arrange(world, script);
        let room = Showroom::new();
        let buttons = FormationButtons::NEW;

        Self {
            labels: FormationLabels {
                order: room.order,
                buttons,
                ship: None,
            },
            room,
            cells,
            chosen,
            carried: None,
            pointer: [0; 2],
            can_clear: false,
            buttons,
            inquiry: None,
            stage: FormationStage::Idle,
            is_accepted: false,
            prices: world.exchange_prices(data),
        }
    }

    /// Keeps the formation if the player has accepted it, or puts every ship back to where it was.
    pub(crate) fn close(&self, world: &mut World) {
        if !self.is_accepted {
            world.ships = Arc::clone(&world.dock.backup);
            return;
        }

        for ship in Arc::make_mut(&mut world.ships) {
            let number = ship_number(ship, SHIP_ORDER);
            let place = self.cells.iter().position(|cell| cell.number == number);
            if let Some(place) = place.filter(|_| number > 0) {
                set_place(ship, place);
            }
        }
    }

    /// Notes that the player accepts the formation.
    pub(crate) const fn accept(&mut self) {
        self.is_accepted = true;
    }

    /// Tells whether nothing changes until the player does something.
    pub(crate) fn is_still(&self) -> bool {
        self.stage == FormationStage::Idle && self.room.is_still()
            || self.stage == FormationStage::Ask
                && self.inquiry.is_some_and(|inquiry| inquiry.is_still())
    }

    /// Lists what the player can do, except for moving numbers to other places.
    pub(crate) fn choices(
        &self,
        data: &GameData,
        world: &World,
        script: &ScriptState,
    ) -> Vec<Choice> {
        let numbers = || self.cells.iter().map(|cell| cell.number);
        let highest = numbers().max().unwrap_or_default();
        let ships = (0..SHIP_COUNT).filter_map(|record| world.docked_ship(data, record));

        let mut choices: Vec<_> = ships
            .flat_map(|ship| {
                let others = (FLAGSHIP..=highest).filter(move |number| *number != ship.order);
                others.filter_map(move |number| Some(Choice::Place(ship.record?, number)))
            })
            .collect();
        if self.cells.iter().any(|cell| cell.is_taken) {
            choices.push(Choice::Clear);
        }
        if review(data, world) == FormationQuestion::Accept {
            choices.push(Choice::Done);
        }
        if !must_stay(script) {
            choices.push(Choice::Back);
        }
        choices
    }

    /// Goes through one pass of the main loop, and returns what the player does, if it lasts.
    ///
    /// Buttons on the screen only work while `is_open`.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &ScriptState,
        input: Input,
        is_open: bool,
        lower: bool,
    ) -> Option<Choice> {
        self.labels = FormationLabels {
            order: self.room.order,
            buttons: self.buttons,
            ship: self.room.shown.clone(),
        };
        self.room.passes += 1;
        self.buttons.wait();

        let mut choice = self.advance(data, &mut world.sounds, input.touch.filter(|_| is_open));

        let Order { class, key, .. } = self.room.order;
        let ships = world.docked_ships(data, class, key, &self.prices);
        self.room.fill(ships);
        if self.stage == FormationStage::Idle {
            self.room.browse(input, lower, None, &mut world.sounds);
        }
        self.room.look();

        if self.stage == FormationStage::Idle {
            let tap = input.tap.filter(|_| is_open);
            let touched = tap.map_or(0, |tap| hit(data, HIT_MAP, 0, tap));
            choice = choice.or(self.press(data, world, script, touched));
        }
        if self.stage == FormationStage::Idle {
            choice = choice.or(self.shift(data, world, input, is_open));
        }

        if !lower {
            self.room.finish(input);
            if self.room.is_loading {
                self.room.angle = 0;
            } else if self.room.shown.is_some() {
                self.room.angle = self.room.angle.wrapping_sub(TURN);
            }
        }
        choice
    }

    /// Lets the screens change, and returns how the player leaves once they do.
    fn advance(
        &mut self,
        data: &GameData,
        sounds: &mut Sounds,
        point: Option<[i32; 2]>,
    ) -> Option<Choice> {
        match self.stage {
            FormationStage::Idle => {
                self.room.fade(LOWER, FADE);
            }
            FormationStage::Flip(flip) => {
                let next = self.room.turn_page(flip);
                self.stage = next.map_or(FormationStage::Idle, FormationStage::Flip);
            }
            FormationStage::Ask => {
                let inquiry = self.inquiry.as_mut()?;
                if inquiry.ask(data, ANSWERS, point, sounds).is_some() {
                    self.stage = FormationStage::Answer;
                }
            }
            FormationStage::Answer => {
                let inquiry = self.inquiry.as_mut()?;
                let says_yes = inquiry.dismiss()?;
                if says_yes && inquiry.is_open {
                    self.stage = FormationStage::Over;
                    self.is_accepted = inquiry.question == FormationQuestion::Accept;
                    return Some(if self.is_accepted {
                        Choice::Done
                    } else {
                        Choice::Back
                    });
                }
                self.stage = FormationStage::Idle;
            }
            FormationStage::Over => {}
        }
        None
    }

    /// Lets the player use the buttons and menus, and returns what they do to the formation.
    fn press(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &ScriptState,
        touched: u8,
    ) -> Option<Choice> {
        const EQUIP: u8 = 1;
        const BACK: u8 = 2;
        const FLIP: u8 = 5;
        const DONE: u8 = 0x15;

        let must_stay = must_stay(script);
        let mut choice = None;
        match touched {
            EQUIP => {
                if let Some(record) = self.equipped() {
                    self.buttons.equip.press();
                    self.place(world, record, self.chosen);
                    choice = Some(Choice::Place(record, self.cells[self.chosen].number));
                    world.sounds.reply(Reply::Press);
                }
            }
            BACK if !must_stay => {
                self.buttons.back.press();
                self.buttons.done = FormationButtons::NEW.done;
                self.open_inquiry(FormationQuestion::Abandon, &mut world.sounds);
            }
            DONE => {
                self.buttons.done.press();
                self.open_inquiry(review(data, world), &mut world.sounds);
            }
            FLIP => {
                self.buttons.flip.press();
                self.stage = FormationStage::Flip(Flip::Out);
                world.sounds.reply(Reply::Return);
            }
            _ => self.room.open_menus(touched, &mut world.sounds),
        }

        self.room.choose_order(touched, &mut world.sounds);

        let face = |works: bool| if works { Face::Ready } else { Face::Off };
        let equips = self.equipped().is_some();
        self.buttons.equip.turn(face(equips), STEADY);
        self.buttons.done.turn(Face::Ready, STEADY);
        if self.buttons.done.face == Face::Ready {
            self.buttons.back.turn(face(!must_stay), STEADY);
        }
        choice
    }

    /// Returns the record of the chosen ship if it can go to the chosen place.
    fn equipped(&self) -> Option<usize> {
        let is_place = self.cells[self.chosen].number != 0 && self.carried.is_none();
        let ship = self.room.chosen().filter(|_| is_place)?;
        ship.record
    }

    /// Puts a ship at a place of the formation, instead of the one that is there.
    pub(crate) fn place(&mut self, world: &mut World, record: usize, place: usize) {
        let ships = Arc::make_mut(&mut world.ships);
        let old = ship_number(&ships[record], SHIP_ORDER);
        let new = self.cells[place].number;

        for ship in ships.iter_mut() {
            if ship_number(ship, SHIP_ORDER) == new {
                set_ship_number(ship, SHIP_ORDER, 0);
            }
        }
        if let Some(cell) = self.cells.iter_mut().find(|cell| cell.number == old) {
            cell.is_taken = false;
        }

        self.cells[place].is_taken = true;
        set_ship_number(&mut ships[record], SHIP_ORDER, new);
        set_place(&mut ships[record], place);
    }

    /// Takes all ships out of the formation.
    pub(crate) fn clear(&mut self, world: &mut World) {
        for cell in &mut self.cells {
            cell.is_taken = false;
        }
        for ship in Arc::make_mut(&mut world.ships) {
            set_ship_number(ship, SHIP_ORDER, 0);
        }
    }

    /// Lets the player choose a place, move a number to another one, or take out all ships.
    /// Returns what they do to the formation.
    fn shift(
        &mut self,
        data: &GameData,
        world: &mut World,
        input: Input,
        is_open: bool,
    ) -> Option<Choice> {
        const FIRST_CELL: u8 = 3;
        const CLEAR: u8 = 12;

        self.can_clear = self.cells.iter().any(|cell| cell.is_taken);
        let mut choice = self.drop_number(input.touch);

        let number = |point: Option<[i32; 2]>| {
            point
                .filter(|_| is_open)
                .map_or(0, |point| hit(data, HIT_MAP, GRID, point))
        };
        let is_covered = self.room.order.has_open_menu();
        let cell = number(input.touch)
            .checked_sub(FIRST_CELL)
            .map(usize::from)
            .filter(|cell| *cell < CELL_COUNT && !self.room.scroller.is_dragged() && !is_covered);

        if let Some(cell) = cell {
            self.chosen = cell;
            if self.carried.is_none() {
                self.carried = Some(self.cells[cell].number);
                world.sounds.reply(Reply::Press);
            }
        } else if number(input.tap) == CLEAR && !is_covered && self.can_clear {
            self.clear(world);
            choice = Some(Choice::Clear);
            world.sounds.reply(Reply::Return);
        }

        self.pointer = input.touch.unwrap_or(self.pointer);
        choice
    }

    /// Lets go of the number that the player moves, if they no longer hold it above the
    /// formation. It then changes places with the one at the chosen place.
    fn drop_number(&mut self, touch: Option<[i32; 2]>) -> Option<Choice> {
        let is_held =
            touch.is_some_and(|[x, y]| (8..=0x68).contains(&x) && (0x18..=0x78).contains(&y));
        let number = self.carried.take_if(|_| !is_held)?;
        let is_moved = number != 0 && self.cells[self.chosen].number != number;

        is_moved.then(|| {
            self.move_number(number, self.chosen);
            Choice::Move(number, self.chosen)
        })
    }

    /// Lets a number change places with the one at another place.
    pub(crate) fn move_number(&mut self, number: i32, place: usize) {
        let from = self.cells.iter().position(|cell| cell.number == number);
        if let Some(from) = from {
            self.cells.swap(from, place);
        }
    }

    fn open_inquiry(&mut self, question: FormationQuestion, sounds: &mut Sounds) {
        let is_open = matches!(
            question,
            FormationQuestion::Accept | FormationQuestion::Abandon
        );
        self.inquiry = Some(Inquiry::new(question, is_open));
        self.stage = FormationStage::Ask;
        sounds.reply(Reply::Press);
    }
}

/// Returns the formation as the ships have it, and the place that is chosen at first.
fn arrange(world: &World, script: &ScriptState) -> ([Cell; CELL_COUNT], usize) {
    const USUAL: [i32; CELL_COUNT] = [4, 2, 0, 0, 0, 1, 5, 3, 0];
    const COMMAND: usize = 1279;

    let highest = i32::from(script.variables[COMMAND].value);
    let mut cells = USUAL.map(|number| Cell {
        number: if number > highest { 0 } else { number },
        is_taken: false,
    });
    let mut chosen = 0;

    for ship in world.ships.iter() {
        let number = ship_number(ship, SHIP_ORDER);
        if ship_number(ship, SHIP_TYPE) <= 0 || number == 0 {
            continue;
        }

        let from = cells.iter().position(|cell| cell.number == number);
        let place = usize::try_from(ship_number(ship, SHIP_PLACE)).ok();
        let Some((from, place)) = from.zip(place.filter(|place| *place < CELL_COUNT)) else {
            continue;
        };

        cells[from].number = std::mem::replace(&mut cells[place].number, number);
        cells[place].is_taken = true;
        if cells[from].number == FLAGSHIP {
            chosen = from;
        }
    }

    (cells, chosen)
}

/// Returns what the scene says when the player is done.
fn review(data: &GameData, world: &World) -> FormationQuestion {
    let ships = || (0..SHIP_COUNT).filter_map(|record| world.docked_ship(data, record));

    if ships().any(|ship| ship.is_fixed && ship.order == 0) {
        return FormationQuestion::Missing;
    }
    match ships().find(|ship| ship.order == FLAGSHIP) {
        None => FormationQuestion::NoFlagship,
        Some(flagship) if flagship.is_fixed => FormationQuestion::BadFlagship,
        Some(_) => FormationQuestion::Accept,
    }
}

fn must_stay(script: &ScriptState) -> bool {
    script.variables[MUST_STAY].value != 0
}

fn set_place(ship: &mut [u8; SHIP_SIZE], place: usize) {
    set_ship_number(ship, SHIP_PLACE, i32::try_from(place).unwrap_or_default());
}
