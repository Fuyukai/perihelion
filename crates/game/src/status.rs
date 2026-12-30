use perihelion_script::{ScriptState, Table};
use serde::{Deserialize, Serialize};

use crate::{
    Button, Choice, Face, GameData, Input, World,
    button::hit,
    world::{SHIP_TYPE, ship_number},
};

/// What the player has done so far, and what belongs to them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    /// The average level of the crew.
    pub level: i32,
    /// The player's money.
    pub credits: i32,
    /// How well known the player is.
    pub fame: i32,
    /// Battles won.
    pub victories: i32,
    /// Battles from which the fleet has fled.
    pub escapes: i32,
    /// Battles against other players that were won, lost, and neither.
    pub versus: [i32; 3],
    /// Planets that the fleet has visited.
    pub planets: i32,
    /// Other things in space that the fleet has found.
    pub phenomena: i32,
    /// How far the fleet has travelled.
    pub distance: i32,
    /// How many people belong to the crew.
    pub crew: i32,
    /// How many ships the player has.
    pub ships: i32,
    /// How many kinds of ships the player can have built.
    pub ship_blueprints: i32,
    /// How many kinds of fighters the player can have built.
    pub fighter_blueprints: i32,
}

impl Totals {
    fn read(data: &GameData, world: &World, script: &ScriptState) -> Self {
        /// The variables with the parts of the distance, and what one of each stands for.
        const DISTANCE: [(usize, i32); 3] = [(581, 1), (580, 10_000), (583, 100_000_000)];
        const LEVEL: usize = 339;

        let value = |id: usize| i32::from(script.variables[id].value);
        let count = |number: usize| i32::try_from(number).unwrap_or(i32::MAX);

        let people = rows_with(data, world, Table::Character, 307, 1);
        let levels: i32 = people
            .iter()
            .map(|person| world.cell(data, Table::Character, *person, LEVEL) + 1)
            .sum();
        let crew = count(people.len());

        let ships = world.ships.iter();
        let ships = ships.filter(|ship| ship_number(ship, SHIP_TYPE) > 0);
        let distance = DISTANCE.map(|(id, unit)| value(id).wrapping_mul(unit));

        Self {
            level: levels.checked_div(crew).unwrap_or(0),
            credits: value(824) * 10_000 + value(825),
            fame: value(1772),
            victories: value(578),
            escapes: value(579),
            versus: [669, 1078, 1119].map(value),
            planets: value(582),
            phenomena: value(254),
            distance: distance.into_iter().fold(0, i32::wrapping_add),
            crew,
            ships: count(ships.count()),
            ship_blueprints: count(rows_with(data, world, Table::Ship, 418, 2).len()),
            fighter_blueprints: count(rows_with(data, world, Table::Cv, 198, 2).len()),
        }
    }
}

/// Lists the rows of a table that have a value in a column.
fn rows_with(data: &GameData, world: &World, table: Table, column: usize, value: i32) -> Vec<i32> {
    let rows = i32::try_from(world.table(table).rows()).unwrap_or(i32::MAX);

    (0..rows)
        .filter(|row| world.cell(data, table, *row, column) == value)
        .collect()
}

/// The overview of the player's progress (STATUS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusScreen {
    /// The numbers on both screens.
    pub totals: Totals,
    /// The button that leaves.
    pub back: Button,
    /// Passes so far.
    pub passes: u32,
}

impl StatusScreen {
    pub(crate) fn open(data: &GameData, world: &World, script: &ScriptState) -> Self {
        Self {
            totals: Totals::read(data, world, script),
            back: Button {
                face: Face::Ready,
                age: u32::MAX,
            },
            passes: 0,
        }
    }

    /// Goes through one pass of the main loop, and returns what the player does.
    ///
    /// The button only works while `is_open`.
    pub(crate) fn pass(&mut self, data: &GameData, input: Input, is_open: bool) -> Option<Choice> {
        const BACK: u8 = 1;
        const STEADY: u32 = 2;

        self.passes += 1;
        let tap = input.tap.filter(|_| is_open);
        let is_back = tap.is_some_and(|tap| hit(data, "ST000", 0, tap) == BACK);

        let face = if is_back { Face::Pressed } else { Face::Ready };
        self.back.show(face, STEADY);
        is_back.then_some(Choice::Back)
    }
}
