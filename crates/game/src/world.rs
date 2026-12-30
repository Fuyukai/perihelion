use std::sync::Arc;

use perihelion_script::{
    DebugPrint, Effect, NativeField, Operand, ScriptHost, ScriptState, Table, read_name,
};
use serde::{Deserialize, Serialize};

use crate::{
    Area, Bill, BlueprintKind, Bookmark, Card, Category, DataTable, Dice, Dock, Emblem, Errand,
    GameData, HelpPlace, PlayTime, Reel, Route, Site,
    arrays::{long, records},
    cutscene::Setting,
    sounds::{Sounds, recording},
};

/// Posts on the flagship that people can have.
pub const POST_COUNT: usize = 35;
/// Ships that the player can have.
pub const SHIP_COUNT: usize = 10;
/// Size of the record of a ship.
pub(crate) const SHIP_SIZE: usize = 0x174;
pub(crate) const SHIP_NAME_LENGTH: usize = 12;
pub(crate) const SHIP_TYPE: usize = 0x0c;
pub(crate) const SHIP_ORDER: usize = 0x10;
pub(crate) const SHIP_PLACE: usize = 0x14;
pub(crate) const SHIP_WEAPONS: usize = 0x18;
pub(crate) const WEAPON_COUNT: usize = 5;
pub(crate) const SHIP_FIGHTERS: usize = 0x2c;
pub(crate) const SHIP_FIGHTER_COUNT: usize = 0x30;
pub(crate) const SHIP_MODULES: usize = 0x34;
pub(crate) const MODULE_COUNT: usize = 40;
pub(crate) const SHIP_MODULE_PLACES: usize = 0xd4;

/// One of the player's ships, with what is on board. Everything is a row of its table, and zero
/// or less stands for nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ship {
    /// Its name, unless it still has the one that new ships of its type get.
    pub name: Option<String>,
    /// What it is.
    pub kind: i32,
    /// Its number in the fleet. The flagship has 1, and ships outside of the fleet 0.
    pub order: i32,
    /// Its place in the formation, row by row, each from the back to the front.
    pub place: i32,
    /// Its weapons.
    pub weapons: [i32; WEAPON_COUNT],
    /// Its fighters.
    pub fighters: i32,
    /// How many of them it has.
    pub fighter_count: i32,
    /// Its modules.
    pub modules: Vec<i32>,
}

impl Ship {
    /// Reads the record of a ship, or returns nothing if it is empty.
    fn read(data: &GameData, record: &[u8; SHIP_SIZE]) -> Option<Self> {
        let number = |at: usize| ship_number(record, at);
        let kind = number(SHIP_TYPE);
        if kind <= 0 {
            return None;
        }

        // The names of new ships are still those of the Japanese version, in its characters.
        let name = &record[..SHIP_NAME_LENGTH];
        let is_new = data.ship(kind).is_some_and(|new| new.starts_with(name));

        Some(Self {
            name: (!is_new).then(|| read_name(name)),
            kind,
            order: number(SHIP_ORDER),
            place: number(SHIP_PLACE),
            weapons: std::array::from_fn(|at| number(SHIP_WEAPONS + at * 4)),
            fighters: number(SHIP_FIGHTERS),
            fighter_count: number(SHIP_FIGHTER_COUNT),
            modules: (0..MODULE_COUNT)
                .map(|at| number(SHIP_MODULES + at * 4))
                .filter(|module| *module > 0)
                .collect(),
        })
    }
}

/// The first row of the party table for the player's own ships, where a script finds them.
pub(crate) const FIRST_MUSTERED: i32 = 10;

/// What the player's ships are entered in the party table for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Muster {
    /// To travel. Only ships with a place in the fleet take part.
    Voyage,
    /// To look at them. All of them take part.
    Inspection,
}

const FIRST_ENEMY: usize = 5;
const PARTY_ROWS: usize = 10;

/// Everything outside of the script engine that scripts can change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    tables: Vec<Arc<DataTable>>,
    /// Who has each post on the flagship, as rows of the table of characters. Zero stands for
    /// nobody.
    #[serde(with = "long")]
    pub crew: [i32; POST_COUNT],
    #[serde(with = "records")]
    pub(crate) ships: Arc<[[u8; SHIP_SIZE]; SHIP_COUNT]>,
    /// The region of space in which the game takes place.
    pub area: Area,
    /// Colours of highlights that the title screen takes over from the scene before it.
    pub highlights: [u16; 32],
    /// The source of random numbers.
    pub dice: Dice,
    /// Where specks of dust are, within a cube that repeats.
    pub dust: Vec<[u16; 3]>,
    /// Pitch and yaw of the camera in the last battle, with which the next one starts.
    pub gaze: [i32; 2],
    /// The way that the player's fleet takes.
    pub route: Route,
    /// Pictures that the upper screen has shown. Slow movements follow it.
    pub clock: u32,
    /// Whether the upper screen shows the whole fleet during a voyage, and not the flagship.
    pub shows_fleet: bool,
    /// Whether the monitor in the cockpit shows what is outside, and not a film.
    pub shows_outside: bool,
    /// Number of the view with which a space port opens.
    pub port_view: u8,
    /// Whether the fleet has left a space port since the last arrival at one.
    pub has_departed: bool,
    /// Looks of the last space port.
    pub site: Site,
    /// What the shipyard works on.
    pub dock: Dock,
    /// What the next shop sells blueprints of.
    pub blueprints: BlueprintKind,
    /// Where the player was in the help.
    pub help: HelpPlace,
    /// What the player wants from the list of saves.
    pub errand: Errand,
    /// Whether the title menu opens with the database.
    pub opens_database: bool,
    /// Which category of the database opens.
    pub category: Category,
    /// Where the player was in each of the categories.
    pub bookmarks: [Bookmark; 4],
    /// Whether the dialogue scene shows a text from the database.
    pub shows_record: bool,
    /// Which film the film scene shows.
    pub reel: Reel,
    /// Which logo the second scene for logos shows.
    pub emblem: Emblem,
    /// The segment with which the dialogue scene opens, instead of asking a script.
    pub next_segment: Option<usize>,
    /// The saves.
    #[serde(skip)]
    pub card: Arc<Card>,
    /// Whether the list of saves also has the slots beside the card.
    pub has_more_slots: bool,
    /// Passes that saving and loading take at least.
    pub card_delay: u32,
    /// How long the player has been playing.
    pub played: PlayTime,
    /// What is to be heard.
    pub sounds: Sounds,
    /// What scripts wanted to print for the developers.
    pub prints: Vec<DebugPrint>,
}

impl World {
    /// Turns the tables into their differences from those in the ROM, or such differences back into the tables.
    pub(crate) fn differ(&mut self, data: &GameData) {
        for (table, original) in self.tables.iter_mut().zip(&data.tables) {
            Arc::make_mut(table).differ(original);
        }
    }

    /// Creates the world of a newly started game.
    pub fn new(data: &GameData, card: Arc<Card>, dice: Dice) -> Self {
        const FIRST_GAZE: [i32; 2] = [3000, 41_564];

        let mut ship = [0; SHIP_SIZE];
        set_ship_number(&mut ship, SHIP_TYPE, -1);

        let ships = Arc::new([ship; SHIP_COUNT]);

        Self {
            tables: data.tables.clone(),
            crew: [0; POST_COUNT],
            dock: Dock::new(Arc::clone(&ships)),
            ships,
            area: Area::default(),
            highlights: [0; 32],
            dice,
            dust: Vec::new(),
            gaze: FIRST_GAZE,
            route: Route::default(),
            clock: 0,
            shows_fleet: false,
            shows_outside: false,
            port_view: 0,
            has_departed: true,
            site: Site::default(),
            blueprints: BlueprintKind::Ships,
            help: HelpPlace::default(),
            errand: Errand::Save,
            opens_database: false,
            category: Category::Ships,
            bookmarks: [Bookmark::default(); 4],
            shows_record: false,
            reel: Reel::Opening,
            emblem: Emblem::Mobiclip,
            next_segment: None,
            card,
            has_more_slots: false,
            card_delay: 0,
            played: PlayTime::default(),
            sounds: Sounds::default(),
            prints: Vec::new(),
        }
    }

    /// Puts specks of dust anywhere.
    pub(crate) fn scatter_dust(&mut self) {
        const SPECK_COUNT: usize = 100;
        const SIDE: u32 = 0xffff;
        /// Limit of a number for each speck that nothing uses.
        const UNUSED: u32 = 0x19;

        self.dust = (0..SPECK_COUNT)
            .map(|_| {
                let speck = [0; 3].map(|_| self.dice.below(SIDE) as u16);
                self.dice.below(UNUSED);
                speck
            })
            .collect();
    }

    /// Returns one of the tables.
    pub fn table(&self, table: Table) -> &DataTable {
        &self.tables[table as usize]
    }

    /// Reads a cell whose column number is in one of the script's constant variables.
    pub(crate) fn cell(&self, data: &GameData, table: Table, row: i32, column: usize) -> i32 {
        let column = data.script.variables()[column].value;
        self.table(table).get(row, column.into()).into()
    }

    /// Returns one of the player's ships, if there is one with this number.
    pub fn ship(&self, data: &GameData, record: usize) -> Option<Ship> {
        Ship::read(data, self.ships.get(record)?)
    }

    /// Replaces the record of one of the player's ships with one from a running original.
    pub fn restore_ship(&mut self, record: i32, bytes: &[u8]) {
        if let Some(ship) = self.ship_bytes(record) {
            for (byte, new) in ship.iter_mut().zip(bytes) {
                *byte = *new;
            }
        }
    }

    /// Replaces what a running original knows about the ship that is remodeled: its record, all
    /// ships before the changes, and what the changes cost.
    pub fn restore_dock(&mut self, record: usize, backup: &[u8], bill: Bill) {
        self.dock.record = record;
        self.dock.bill = bill;

        let ships = Arc::make_mut(&mut self.dock.backup);
        for (ship, bytes) in ships.iter_mut().zip(backup.as_chunks().0) {
            *ship = *bytes;
        }
    }

    /// Tells whether one of the player's ships is the flagship.
    pub(crate) fn has_flagship(&self) -> bool {
        self.flagships().next().is_some()
    }

    /// Returns the name of the flagship, as character numbers.
    pub fn ship_name(&self) -> &[u8] {
        const BLANK: u8 = b'y';

        let name = self
            .flagships()
            .next_back()
            .map_or(&[][..], |ship| &ship[..SHIP_NAME_LENGTH]);
        let end = name.iter().rposition(|code| *code != BLANK);
        &name[..end.map_or(0, |end| end + 1)]
    }

    /// Returns what a cutscene looks for when it starts.
    pub(crate) fn setting(&self) -> Setting {
        Setting {
            area: self.area,
            flagship: self
                .flagships()
                .next()
                .map(|ship| ship_number(ship, SHIP_TYPE)),
        }
    }

    /// Iterates over the player's ships that are marked as the flagship.
    fn flagships(&self) -> impl DoubleEndedIterator<Item = &[u8; SHIP_SIZE]> {
        const FLAGSHIP: i32 = 1;

        self.ships.iter().filter(|ship| {
            ship_number(ship, SHIP_TYPE) > 0 && ship_number(ship, SHIP_ORDER) == FLAGSHIP
        })
    }

    /// Returns one of the tables, to change it.
    pub fn table_mut(&mut self, table: Table) -> &mut DataTable {
        Arc::make_mut(&mut self.tables[table as usize])
    }

    /// Changes every row of a table that satisfies a test on one column.
    fn update_rows(
        &mut self,
        table: Table,
        [tested, changed]: [i32; 2],
        update: impl Fn(u16) -> Option<u16>,
    ) {
        let rows = i32::try_from(self.table(table).rows()).unwrap_or(i32::MAX);

        for row in 0..rows {
            if let Some(value) = update(self.table(table).get(row, tested)) {
                self.table_mut(table).set(row, changed, value);
            }
        }
    }

    /// Puts a set of enemies in the second half of the party table.
    fn place_enemies(&mut self, enemies: &DataTable, cleared: [i32; 3]) {
        let party = self.table_mut(Table::Party);

        for row in FIRST_ENEMY..PARTY_ROWS {
            for column in cleared {
                party.set(i32::try_from(row).unwrap_or_default(), column, 0);
            }
        }

        for row in 0..enemies.rows() {
            if let Some(cells) = enemies.row(row) {
                party.set_row(FIRST_ENEMY + row, cells);
            }
        }
    }

    /// Writes the player's ships to the last rows of the party table, where a script finds them.
    pub(crate) fn muster(&mut self, data: &GameData) {
        for record in 0..SHIP_COUNT {
            self.muster_ship(data, record, Muster::Voyage);
        }
    }

    /// Writes one of the player's ships to its row, and returns the row if there is a ship.
    pub(crate) fn muster_ship(
        &mut self,
        data: &GameData,
        record: usize,
        muster: Muster,
    ) -> Option<i32> {
        let row = FIRST_MUSTERED + i32::try_from(record).ok()?;
        let ships = Arc::clone(&self.ships);
        let ship = ships.get(record)?;
        self.enter_ship(data, row, ship, muster);

        (ship_number(ship, SHIP_TYPE) > 0).then_some(row)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "cells have sixteen bits"
    )]
    fn enter_ship(&mut self, data: &GameData, row: i32, ship: &[u8; SHIP_SIZE], muster: Muster) {
        // Kinds of modules that add something, and the variables with what they add to.
        const HANGAR: i32 = 9;
        const STORE: i32 = 11;
        const QUARTERS: i32 = 12;

        // Constant variables that hold the numbers of the columns.
        const SITUATION: usize = 12;
        const FLAGSHIP: usize = 734;
        const TYPE: usize = 733;
        const COLUMN: usize = 9;
        const LINE: usize = 4;
        const WEAPON_COLUMNS: [usize; WEAPON_COUNT] = [103, 97, 109, 115, 88];
        const MODULE_COLUMNS: [usize; 39] = [
            401, 400, 399, 398, 397, 151, 150, 149, 148, 147, 146, 145, 144, 143, 142, 141, 140,
            139, 138, 137, 136, 135, 134, 132, 130, 128, 127, 126, 125, 124, 123, 122, 121, 120,
            119, 118, 133, 131, 129,
        ];
        const POST_COLUMNS: [usize; POST_COUNT] = [
            87, 86, 85, 84, 83, 82, 81, 78, 77, 76, 80, 79, 75, 64, 63, 62, 74, 73, 45, 44, 43, 56,
            55, 54, 53, 52, 50, 47, 42, 51, 49, 46, 48, 41, 40,
        ];
        const CREW_LIMIT: usize = 21;
        const FIGHTER_TYPE: usize = 38;
        const FIGHTERS_ON_BOARD: usize = 36;
        const MODULE_KIND: usize = 1071;
        const MODULE_ROOM: usize = 225;
        const MODULE_VALUE: usize = 226;
        const SHIP_CLASS: usize = 1089;
        const SHIP_CREW: usize = 242;
        const FIGHTER_SIZE: usize = 413;

        let column = |id: usize| i32::from(data.script.variables()[id].value);
        let number = |at: usize| ship_number(ship, at);
        let kind = number(SHIP_TYPE);
        let ships = |id: usize| i32::from(self.table(Table::Ship).get(kind, column(id)));
        let modules =
            |module: i32, id: usize| i32::from(self.table(Table::Module).get(module, column(id)));

        if kind <= 0 {
            self.table_mut(Table::Party).set(row, column(SITUATION), 0);
            return;
        }

        let order = number(SHIP_ORDER);
        let place = number(SHIP_PLACE);
        let mut cells = vec![
            (FLAGSHIP, order),
            (TYPE, kind),
            (
                SITUATION,
                i32::from(muster == Muster::Inspection || order != 0),
            ),
            (COLUMN, 2 - place % 3),
            (LINE, place / 3),
        ];
        cells.extend(WEAPON_COLUMNS.iter().enumerate().map(|(at, id)| {
            let weapon = number(SHIP_WEAPONS + at * 4);
            (*id, if weapon == -1 { 0 } else { weapon })
        }));

        let class = ships(SHIP_CLASS);
        let [mut room, mut quarters] = [0_i32, 0_i32];
        let mut fitted = [0; MODULE_COLUMNS.len()];
        for at in 0..MODULE_COUNT {
            let module = number(SHIP_MODULES + at * 4);
            if module <= 0 {
                continue;
            }

            let kind = modules(module, MODULE_KIND);
            let size = class.wrapping_mul(modules(module, MODULE_ROOM));
            let value = modules(module, MODULE_VALUE);
            let Some(cell) = usize::try_from(kind).ok().and_then(|at| fitted.get_mut(at)) else {
                continue;
            };
            match kind {
                HANGAR => {
                    room = room.wrapping_add(size);
                    *cell += value;
                }
                STORE => *cell = cell.wrapping_add(size),
                QUARTERS => {
                    quarters = quarters.wrapping_add(size);
                    *cell += value;
                }
                _ => *cell = module,
            }
        }
        cells.extend(MODULE_COLUMNS.into_iter().zip(fitted));
        cells.push((CREW_LIMIT, ships(SHIP_CREW).wrapping_add(quarters)));

        let fighters = number(SHIP_FIGHTERS).max(0);
        let size = self.table(Table::Cv).get(fighters, column(FIGHTER_SIZE));
        let limit = room.checked_div(size.into()).unwrap_or_default();
        cells.push((FIGHTER_TYPE, fighters));
        cells.push((
            FIGHTERS_ON_BOARD,
            if fighters == 0 {
                0
            } else {
                number(SHIP_FIGHTER_COUNT).max(0).min(limit)
            },
        ));
        cells.extend(
            POST_COLUMNS
                .into_iter()
                .zip(self.crew.map(|value| match muster {
                    Muster::Voyage => value.max(0),
                    Muster::Inspection => 0,
                })),
        );

        let party = self.table_mut(Table::Party);
        for (id, value) in cells {
            party.set(row, column(id), value as u16);
        }
    }

    fn ship_bytes(&mut self, record: i32) -> Option<&mut [u8; SHIP_SIZE]> {
        Arc::make_mut(&mut self.ships).get_mut(usize::try_from(record).ok()?)
    }
}

/// Reads a number from the record of a ship.
pub(crate) fn ship_number(ship: &[u8; SHIP_SIZE], at: usize) -> i32 {
    ship[at..]
        .first_chunk()
        .map_or(0, |bytes| i32::from_le_bytes(*bytes))
}

/// Changes a number in the record of a ship.
pub(crate) fn set_ship_number(ship: &mut [u8; SHIP_SIZE], at: usize, value: i32) {
    ship[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// Lets scripts act on a world.
#[derive(Debug)]
pub struct WorldHost<'game> {
    data: &'game GameData,
    world: &'game mut World,
    /// Requests that this project does not carry out yet.
    pub unhandled: Vec<Effect>,
}

impl<'game> WorldHost<'game> {
    /// Creates a host for a world.
    pub const fn new(data: &'game GameData, world: &'game mut World) -> Self {
        Self {
            data,
            world,
            unhandled: Vec::new(),
        }
    }

    /// Reads a column number, which scripts hold in constant variables.
    fn column(&self, id: u16) -> i32 {
        self.data
            .script
            .variables()
            .get(usize::from(id))
            .map_or(0, |variable| variable.value.into())
    }

    fn update_unlocks(&mut self, category: i32) {
        const CHARACTER: [u16; 2] = [589, 307];
        const SHIP: [u16; 2] = [585, 418];
        const MODULE: [u16; 2] = [1774, 222];
        const CV: [u16; 2] = [584, 198];
        const WEAPON: [u16; 2] = [403, 206];
        const MAP_DISPLAY: u16 = 1760;

        if category == 1 {
            for (table, columns, value) in [
                (Table::Character, CHARACTER, 1),
                (Table::Ship, SHIP, 2),
                (Table::Module, MODULE, 2),
                (Table::Cv, CV, 2),
            ] {
                let columns = columns.map(|id| self.column(id));
                self.world
                    .update_rows(table, columns, |entrance| (entrance == 2).then_some(value));
            }

            let columns = WEAPON.map(|id| self.column(id));
            self.world
                .update_rows(Table::Weapon, columns, |cost| (cost != 0).then_some(1));
        }

        if category == 2 {
            let column = self.column(MAP_DISPLAY);
            self.world
                .update_rows(Table::MapS, [column; 2], |shown| Some(shown & 0xfff0));
        }
    }
}

impl ScriptHost for WorldHost<'_> {
    fn table_cell(&self, table: Table, row: i32, column: i32) -> u16 {
        self.world.table(table).get(row, column)
    }

    fn set_table_cell(&mut self, table: Table, row: i32, column: i32, value: u16) {
        self.world.table_mut(table).set(row, column, value);
    }

    fn copy_party_row(&mut self, from: i32, to: i32) {
        let (Ok(from), Ok(to)) = (usize::try_from(from), usize::try_from(to)) else {
            return;
        };

        let party = self.world.table_mut(Table::Party);
        if let Some(cells) = party.row(from).map(<[u16]>::to_vec) {
            party.set_row(to, &cells);
        }
    }

    fn native_field(&self, field: NativeField) -> i32 {
        let (record, offset) = match field {
            NativeField::Post(index) => {
                return usize::try_from(index)
                    .ok()
                    .and_then(|index| self.world.crew.get(index))
                    .copied()
                    .unwrap_or_default();
            }
            NativeField::ShipType(record) => (record, SHIP_TYPE),
            NativeField::ShipOrder(record) => (record, SHIP_ORDER),
            NativeField::ShipPlace(record) => (record, SHIP_PLACE),
        };

        usize::try_from(record)
            .ok()
            .and_then(|record| self.world.ships.get(record))
            .and_then(|ship| ship[offset..].first_chunk())
            .map_or(0, |bytes| i32::from_le_bytes(*bytes))
    }

    fn set_native_field(&mut self, field: NativeField, value: i32) {
        let (record, offset) = match field {
            NativeField::Post(index) => {
                let cell = usize::try_from(index)
                    .ok()
                    .and_then(|index| self.world.crew.get_mut(index));
                if let Some(cell) = cell {
                    *cell = value;
                }
                return;
            }
            NativeField::ShipType(record) => (record, SHIP_TYPE),
            NativeField::ShipOrder(record) => (record, SHIP_ORDER),
            NativeField::ShipPlace(record) => (record, SHIP_PLACE),
        };

        if let Some(ship) = self.world.ship_bytes(record) {
            set_ship_number(ship, offset, value);
        }
    }

    fn perform(&mut self, effect: Effect, state: &mut ScriptState) {
        const SITUATION: u16 = 12;
        const SHIP_NAME: u16 = 733;
        const ORGANIZE_NUMBER: u16 = 734;

        let sounds = &mut self.world.sounds;
        match effect {
            Effect::LoadArea(id) => match Area::load(self.data, id) {
                Some(area) => self.world.area = area,
                None => self.unhandled.push(effect),
            },
            Effect::PrepareEnemies(id) => {
                let cleared = [SITUATION, ORGANIZE_NUMBER, SHIP_NAME].map(|id| self.column(id));
                match self.data.enemies(id) {
                    Some(enemies) => self.world.place_enemies(&enemies, cleared),
                    None => self.unhandled.push(effect),
                }
            }
            Effect::ResetShip { record, ship } => {
                let source = self.data.ship(ship).and_then(<[u8]>::first_chunk);
                match (source, self.world.ship_bytes(record)) {
                    (Some(source), Some(target)) => *target = *source,
                    (None, Some(_)) => {}
                    (_, None) => self.unhandled.push(effect),
                }

                self.set_native_field(NativeField::ShipOrder(record), 0);
                self.set_native_field(NativeField::ShipPlace(record), 0);
            }
            Effect::UpdateUnlocks {
                category,
                target,
                value,
            } => {
                self.update_unlocks(category);
                let is_ahead = self
                    .world
                    .route
                    .places()
                    .iter()
                    .skip(1)
                    .any(|row| *row == value);

                if let Operand::Variable(id) = target
                    && let Some(variable) = state.variables.get_mut(usize::from(id))
                {
                    variable.value = i16::from(category == 0 && is_ahead);
                }
            }
            Effect::PlayMusic(number) => sounds.play_music(state, number),
            Effect::StopMusic { fade } => sounds.stop_music(state, fade),
            Effect::PlayRecording(number) => sounds.play_recording(state, recording(number)),
            Effect::StopRecording => sounds.stop_recording(state),
            Effect::PlaySoundEffect(number) => sounds.play_effect(number),
            Effect::StopSoundEffect { id, fade } => sounds.stop_effect(id, fade),
            Effect::PlayRecordedMusic(number) => sounds.play_recorded_music(state, number),
            Effect::QueueBattleEffect(_) => self.unhandled.push(effect),
            Effect::DebugPrint(print) => self.world.prints.push(print),
        }
    }
}
