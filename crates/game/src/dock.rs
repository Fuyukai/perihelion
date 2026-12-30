use std::{
    fmt::{self, Display, Formatter},
    sync::Arc,
};

use perihelion_script::{Effect, ScriptHost, ScriptState, Table};
use serde::{Deserialize, Serialize};

use crate::arrays::records;
use crate::{
    GameData, SHIP_COUNT, World, WorldHost,
    sorting::sort,
    world::{
        FIRST_MUSTERED, MODULE_COUNT, SHIP_FIGHTER_COUNT, SHIP_FIGHTERS, SHIP_MODULES,
        SHIP_NAME_LENGTH, SHIP_ORDER, SHIP_SIZE, SHIP_TYPE, SHIP_WEAPONS, WEAPON_COUNT,
        set_ship_number, ship_number,
    },
};

/// The character that stands for nothing in the name of a ship.
pub(crate) const BLANK: u8 = b'y';

/// What a shipyard is open for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DockPage {
    /// To buy ships.
    Yard,
    /// To name a ship that is being bought.
    Naming,
    /// To choose one of the player's ships.
    Fleet,
    /// To remodel one of them.
    Refit,
}

impl DockPage {
    /// Returns the page with a number.
    pub(crate) const fn from_number(number: u8) -> Self {
        match number {
            0 => Self::Yard,
            1 => Self::Naming,
            2 => Self::Fleet,
            _ => Self::Refit,
        }
    }
}

/// What can be changed about a ship.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names say everything")]
pub enum Part {
    Modules,
    Weapons,
    Fighters,
}

impl Display for Part {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Modules => "modules",
            Self::Weapons => "weapons",
            Self::Fighters => "fighters",
        })
    }
}

/// What the changes to a ship cost, for each [`Part`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bill {
    /// Prices of what has been added.
    pub spent: [i32; 3],
    /// What the player gets for what has been taken out.
    pub returned: [i32; 3],
}

impl Bill {
    /// Returns what the player has to pay, or gets if it is less than zero.
    pub(crate) fn total(&self) -> i32 {
        self.spent.iter().sum::<i32>() - self.returned.iter().sum::<i32>()
    }
}

/// What a shipyard and the screens for changing a ship have in common.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dock {
    /// What the shipyard opens for.
    pub page: DockPage,
    /// The record of the ship that is remodeled.
    pub record: usize,
    /// What the changes to that ship cost.
    pub bill: Bill,
    /// Price of the ship that the player looks at before buying it.
    pub price: i32,
    /// The player's ships before the changes.
    #[serde(with = "records")]
    pub(crate) backup: Arc<[[u8; SHIP_SIZE]; SHIP_COUNT]>,
}

impl Dock {
    /// Creates a dock that no ship has been to.
    pub(crate) const fn new(ships: Arc<[[u8; SHIP_SIZE]; SHIP_COUNT]>) -> Self {
        Self {
            page: DockPage::Yard,
            record: 0,
            bill: Bill {
                spent: [0; 3],
                returned: [0; 3],
            },
            price: 0,
            backup: ships,
        }
    }
}

/// By what a list of ships is sorted. The highest value comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names say everything")]
pub enum SortKey {
    AntiAir,
    AntiShip,
    BattleSpeed,
    Mobility,
    Hull,
    Price,
}

impl SortKey {
    /// Every key, in the order of the menu.
    pub(crate) const ALL: [Self; 6] = [
        Self::AntiAir,
        Self::AntiShip,
        Self::BattleSpeed,
        Self::Mobility,
        Self::Hull,
        Self::Price,
    ];
}

/// A ship in the list of a shipyard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockShip {
    /// Its row in the table of ships.
    pub kind: i32,
    /// Its record, if it belongs to the player.
    pub record: Option<usize>,
    /// Its name, as character numbers. Ships for sale have none.
    pub name: [u8; SHIP_NAME_LENGTH],
    /// Whether the player has never bought a ship of its type. This is only known of ships for
    /// sale.
    pub is_new: bool,
    /// Its number in the fleet, or zero.
    pub order: i32,
    /// What the player pays or gets for it.
    pub price: i32,
    /// Number of its class.
    pub class: i32,
    /// Places for weapons, and how many of them are for large ones.
    pub mounts: [usize; 2],
    /// Fighters that it has room for.
    pub hangars: i32,
    /// Crew that it needs, and that it has room for.
    pub crew: [i32; 2],
    /// Values of a new ship of its type, each with its own one: anti-air and anti-ship
    /// correction, cruising speed, battle speed, mobility, armour, hull, range of its radar, and
    /// livability.
    pub values: [[i32; 2]; 9],
    /// Its fighters, as a row of their table.
    pub fighters: i32,
    /// How many of them it has.
    pub fighter_count: i32,
    /// Its length, width, and height.
    pub size: [i32; 3],
    /// Length of its model.
    pub length: i32,
    /// Whether it can have fighters.
    pub has_catapult: bool,
    /// Whether it can be neither sold nor changed.
    pub is_fixed: bool,
}

/// Size of a sorted record in the original.
const RECORD_SIZE: usize = 8;
/// Variables with the numbers of the columns of the values that [`DockShip::values`] lists.
const VALUES: [usize; 9] = [261, 262, 244, 258, 265, 247, 260, 264, 266];
const OWN_VALUES: [usize; 9] = [428, 427, 20, 24, 25, 596, 23, 26, 18];
/// Position of the radar among them, which has another unit.
const RADAR: usize = 7;

const COST: usize = 419;
const COST_UNIT: i32 = 100;
const CLASS: usize = 416;
/// The variable with the column that says who has the blueprint of a ship.
const BLUEPRINT: usize = 418;
/// The variable with the column that says whether the player has had a ship.
const IS_KNOWN: usize = 417;
const ROOM: usize = 1089;

impl World {
    /// Lists the ships that a shipyard has for sale.
    pub(crate) fn ships_for_sale(
        &self,
        data: &GameData,
        class: Option<i32>,
        key: SortKey,
    ) -> Vec<DockShip> {
        const KEYS: [usize; 6] = [261, 262, 258, 265, 260, COST];
        const OWNED: i32 = 2;

        let rows = i32::try_from(self.table(Table::Ship).rows()).unwrap_or(i32::MAX);
        let cell = |row: i32, column: usize| self.cell(data, Table::Ship, row, column);
        let mut kinds: Vec<_> = (0..rows)
            .map(|row| (-cell(row, KEYS[key as usize]), row))
            .collect();
        sort::<RECORD_SIZE, _>(&mut kinds);

        kinds
            .into_iter()
            .map(|(_, row)| row)
            .filter(|row| class.is_none_or(|class| cell(*row, CLASS) == class))
            .filter(|row| cell(*row, BLUEPRINT) == OWNED)
            .map(|row| self.new_ship(data, row))
            .collect()
    }

    /// Lists the player's ships, by their prices if they are sorted by these.
    pub(crate) fn docked_ships(
        &self,
        data: &GameData,
        class: Option<i32>,
        key: SortKey,
        prices: &[i32; SHIP_COUNT],
    ) -> Vec<DockShip> {
        const KEYS: [usize; 5] = [428, 427, 24, 25, 23];

        let mut records: Vec<_> = (0..SHIP_COUNT)
            .zip(FIRST_MUSTERED..)
            .map(|(record, row)| {
                let value = KEYS.get(key as usize).map_or(prices[record], |column| {
                    self.cell(data, Table::Party, row, *column)
                });
                (value.wrapping_neg(), record)
            })
            .collect();
        sort::<RECORD_SIZE, _>(&mut records);

        records
            .into_iter()
            .filter_map(|(_, record)| self.docked_ship(data, record))
            .filter(|ship| class.is_none_or(|class| ship.class == class))
            .collect()
    }

    /// Describes a new ship.
    fn new_ship(&self, data: &GameData, kind: i32) -> DockShip {
        const MOUNTS: [usize; 5] = [424, 423, 422, 421, 420];
        const CREW: [usize; 2] = [243, 242];
        const SIZE: [usize; 3] = [240, 395, 394];
        const CATAPULT: usize = 250;
        const REMARKS: usize = 274;
        const LENGTH: usize = 619;

        let cell = |column: usize| self.cell(data, Table::Ship, kind, column);
        let mounts = MOUNTS.map(cell);
        let mut values = VALUES.map(|column| [cell(column); 2]);
        values[RADAR] = values[RADAR].map(|value| value * 10);

        DockShip {
            kind,
            record: None,
            name: [BLANK; SHIP_NAME_LENGTH],
            is_new: cell(IS_KNOWN) == 0,
            order: 0,
            price: cell(COST) * COST_UNIT,
            class: cell(CLASS),
            mounts: [0, 1].map(|size| mounts.iter().filter(|mount| **mount > size).count()),
            hangars: 0,
            crew: CREW.map(cell),
            values,
            fighters: 0,
            fighter_count: 0,
            size: SIZE.map(cell),
            length: self.cell(data, Table::Model, kind, LENGTH),
            has_catapult: cell(CATAPULT) != 0,
            is_fixed: cell(REMARKS) & 1 != 0,
        }
    }

    /// Describes one of the player's ships, whose values a script has worked out.
    pub(crate) fn docked_ship(&self, data: &GameData, record: usize) -> Option<DockShip> {
        const CREW: [usize; 2] = [3, 21];

        let ship = self.ships.get(record)?;
        let kind = ship_number(ship, SHIP_TYPE);
        if kind <= 0 {
            return None;
        }

        let new = self.new_ship(data, kind);
        let row = FIRST_MUSTERED + i32::try_from(record).ok()?;
        let own = |column: usize| self.cell(data, Table::Party, row, column);
        let mut values = new.values;
        for (pair, column) in values.iter_mut().zip(OWN_VALUES) {
            pair[1] = own(column);
        }
        values[RADAR][1] *= 10;

        Some(DockShip {
            record: Some(record),
            name: *ship.first_chunk()?,
            order: ship_number(ship, SHIP_ORDER),
            price: self.exchange_price(data, record),
            hangars: self.hangars(data, ship),
            crew: CREW.map(own),
            values,
            fighters: ship_number(ship, SHIP_FIGHTERS),
            fighter_count: ship_number(ship, SHIP_FIGHTER_COUNT),
            ..new
        })
    }

    /// Returns how many fighters a ship has room for.
    pub(crate) fn hangars(&self, data: &GameData, ship: &[u8; SHIP_SIZE]) -> i32 {
        const KIND: usize = 1071;
        const HANGAR: i32 = 9;
        const CAPACITY: usize = 225;
        const MOST: i32 = 60;

        let room = self.cell(data, Table::Ship, ship_number(ship, SHIP_TYPE), ROOM);
        let module = |module: i32, column: usize| self.cell(data, Table::Module, module, column);
        modules(ship)
            .filter(|number| module(*number, KIND) == HANGAR)
            .map(|number| room * module(number, CAPACITY))
            .sum::<i32>()
            .clamp(0, MOST)
    }

    /// Returns what the player gets for each of the ships.
    pub(crate) fn exchange_prices(&self, data: &GameData) -> [i32; SHIP_COUNT] {
        std::array::from_fn(|record| self.exchange_price(data, record))
    }

    /// Returns what the player gets for a ship. What belongs to every new one is not paid for.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    fn exchange_price(&self, data: &GameData, record: usize) -> i32 {
        const SHARE: f32 = 0.8;

        let ship = &self.ships[record];
        let kind = ship_number(ship, SHIP_TYPE);
        if kind <= 0 {
            return 0;
        }

        let hull = self.cell(data, Table::Ship, kind, COST) * COST_UNIT;
        let new = data.ship(kind).and_then(<[u8]>::first_chunk);
        let included = new.map_or(0, |new| self.equipment_price(data, new, 0));
        let worth = self.equipment_price(data, ship, hull) - included;
        (worth as f32 * SHARE) as i32
    }

    /// Adds the prices of everything on board of a ship to an amount.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    fn equipment_price(&self, data: &GameData, ship: &[u8; SHIP_SIZE], start: i32) -> i32 {
        const FIGHTER_COST: usize = 199;
        const WEAPON_COST: usize = 403;
        const MODULE_COST: usize = 231;

        let fighters = ship_number(ship, SHIP_FIGHTERS);
        let fighters = self.cell(data, Table::Cv, fighters, FIGHTER_COST)
            * ship_number(ship, SHIP_FIGHTER_COUNT);
        let weapons: i32 = weapons(ship)
            .filter(|weapon| *weapon > 0)
            .map(|weapon| self.cell(data, Table::Weapon, weapon, WEAPON_COST))
            .sum();

        let room = self.cell(data, Table::Ship, ship_number(ship, SHIP_TYPE), ROOM);
        modules(ship)
            .map(|module| room * self.cell(data, Table::Module, module, MODULE_COST))
            .fold(start + fighters + weapons, |sum, price| {
                (sum as f32 + price as f32) as i32
            })
    }

    /// Tells whether one of the player's ships has a name.
    pub(crate) fn has_ship_named(&self, name: &[u8; SHIP_NAME_LENGTH]) -> bool {
        self.ships
            .iter()
            .any(|ship| ship_number(ship, SHIP_TYPE) > 0 && ship.starts_with(name))
    }

    /// Tells whether the player can have another ship.
    pub(crate) fn has_free_berth(&self) -> bool {
        const LIMIT: usize = 9;

        let ships = self.ships.iter().take(LIMIT);
        ships
            .filter(|ship| ship_number(ship, SHIP_TYPE) > 0)
            .count()
            < LIMIT
    }

    /// Adds a new ship to those of the player, and returns its record.
    pub(crate) fn add_ship(
        &mut self,
        data: &GameData,
        script: &mut ScriptState,
        kind: i32,
        name: &[u8; SHIP_NAME_LENGTH],
    ) -> Option<usize> {
        let is_empty = |ship: &[u8; SHIP_SIZE]| ship_number(ship, SHIP_TYPE) <= 0;
        let record = self.ships.iter().position(is_empty)?;

        // Not every ship has a file with the record of a new one. The type is all that others get.
        set_ship_number(&mut Arc::make_mut(&mut self.ships)[record], SHIP_TYPE, kind);
        self.mark(data, Table::Ship, kind, IS_KNOWN);
        let effect = Effect::ResetShip {
            record: i32::try_from(record).ok()?,
            ship: kind,
        };
        WorldHost::new(data, self).perform(effect, script);
        Arc::make_mut(&mut self.ships)[record][..SHIP_NAME_LENGTH].copy_from_slice(name);
        Some(record)
    }

    /// Takes a ship away from the player.
    pub(crate) fn remove_ship(&mut self, record: usize) {
        const NOTHING: i32 = -1;

        set_ship_number(
            &mut Arc::make_mut(&mut self.ships)[record],
            SHIP_TYPE,
            NOTHING,
        );
    }

    /// Prepares to remodel one of the player's ships.
    pub(crate) fn dock_ship(&mut self, record: usize) {
        self.dock.record = record;
        Arc::make_mut(&mut self.dock.backup)[record] = self.ships[record];
    }

    /// Takes back all changes to the ship that is remodeled.
    pub(crate) fn undo_refit(&mut self) {
        let record = self.dock.record;
        Arc::make_mut(&mut self.ships)[record] = self.dock.backup[record];
        self.dock.bill = Bill::default();
    }

    /// Notes that the player has had everything that is on board of the ships.
    pub(crate) fn mark_equipment(&mut self, data: &GameData) {
        const FIGHTERS: usize = 197;
        const WEAPONS: usize = 192;
        const MODULES: usize = 233;
        const NOTHING: i32 = -1;

        let ships = Arc::clone(&self.ships);
        for ship in ships.iter().filter(|ship| ship_number(ship, SHIP_TYPE) > 0) {
            let fighters = ship_number(ship, SHIP_FIGHTERS);
            if fighters != 0 {
                self.mark(data, Table::Cv, fighters, FIGHTERS);
            }
            for weapon in weapons(ship).filter(|weapon| *weapon != NOTHING) {
                self.mark(data, Table::Weapon, weapon, WEAPONS);
            }
            for module in all_modules(ship).filter(|module| *module != NOTHING) {
                self.mark(data, Table::Module, module, MODULES);
            }
        }
    }

    /// Sets a cell to one, in a column whose number is in a variable.
    fn mark(&mut self, data: &GameData, table: Table, row: i32, column: usize) {
        let column = data.script.variables()[column].value;
        self.table_mut(table).set(row, column.into(), 1);
    }
}

fn weapons(ship: &[u8; SHIP_SIZE]) -> impl Iterator<Item = i32> {
    (0..WEAPON_COUNT).map(|at| ship_number(ship, SHIP_WEAPONS + at * 4))
}

fn all_modules(ship: &[u8; SHIP_SIZE]) -> impl Iterator<Item = i32> {
    (0..MODULE_COUNT).map(|at| ship_number(ship, SHIP_MODULES + at * 4))
}

/// Iterates over the modules of a ship, without the places that are empty.
fn modules(ship: &[u8; SHIP_SIZE]) -> impl Iterator<Item = i32> {
    all_modules(ship).filter(|module| *module > 0)
}
