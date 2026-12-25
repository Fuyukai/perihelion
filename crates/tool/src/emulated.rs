use std::sync::Arc;

use perihelion_game::{
    Area, Bill, Card, GameData, HelpList, HelpPlace, Route, Site, World, WorldHost,
};
use perihelion_savestate::Memory;
use perihelion_script::{
    Effect, NativeField, Random, ScriptHost, ScriptState, Table, Variable, VariableKind,
};

const TABLE_POINTERS: u32 = 0x020d_bb0c;
const GAME_STATE: u32 = 0x020d_dbec;
const VARIABLES: u32 = GAME_STATE + 0x24;
const VARIABLE_COUNT: u32 = 2096;
const RANDOM_SEED: u32 = 0x0207_414c;
const PARAMETERS: u32 = 0x027e_01f4 + 0x4e * 2;
const SHIP_RECORD_SIZE: u32 = 0x174;
const TABLE_COUNT: u32 = 17;
const ROUTE_LENGTH: u32 = 0x020d_bae0;
const ROUTE_NODES: u32 = 0x020d_bb50;
const ROUTE_LEGS: u32 = 0x020d_bbd0;
const SHOWS_FLEET: u32 = 0x027e_00b8;
const SHOWS_FILM: u32 = 0x027e_00bc;
const SITE: u32 = 0x020d_3e68;
const SHIP_COUNT: u32 = 10;
/// Where a ship's type is in its record.
const SHIP_TYPE: u32 = 0x0c;
const POST_COUNT: i32 = 35;
/// The file about the region of space.
const AREA: u32 = 0x020d_3ed4;
const AREA_SIZE: u32 = 0x100;
const DUST: u32 = 0x020d_4084;
const SPECK_COUNT: u32 = 100;
/// Pitch and yaw of the camera in battles.
const GAZE: [u32; 2] = [0x0206_4a70, 0x0206_4a68];

// Addresses of the pointers that the original command handler uses.
const CREW_POINTER: u32 = 0x0203_5284;
const SHIP_TYPE_POINTER: u32 = 0x0203_5288;
const SHIP_ORDER_POINTER: u32 = 0x0203_528c;
const SHIP_PLACE_POINTER: u32 = 0x0203_5290;

/// The rest of the game, backed by the memory of a save state.
///
/// Requests that need native code are dropped.
#[derive(Debug)]
pub struct EmulatedHost {
    memory: Memory,
}

impl EmulatedHost {
    /// Creates a host that works on a copy of the emulated memory.
    pub const fn new(memory: Memory) -> Self {
        Self { memory }
    }

    /// Reads the script state found in memory, with no pending calls.
    pub fn script_state(&self) -> ScriptState {
        let base = self.memory.u32(VARIABLES);
        let variables = (0..VARIABLE_COUNT)
            .map(|id| Variable {
                kind: VariableKind::from(self.memory.u16(base + id * 4)),
                value: self.memory.u16(base + id * 4 + 2).cast_signed(),
            })
            .collect();

        ScriptState {
            variables,
            segment: 0,
            calls: Vec::new(),
            parameters: [PARAMETERS, PARAMETERS + 2].map(|at| self.memory.u16(at).cast_signed()),
            random: Random {
                seed: self.memory.u32(RANDOM_SEED),
            },
        }
    }

    /// Copies the tables, the region of space, the route, and the saves to a world.
    pub fn restore(&self, data: &GameData, world: &mut World) {
        for table in Table::ALL {
            let size = [world.table(table).rows(), world.table(table).columns()];
            let [rows, columns] = size.map(|size| i32::try_from(size).unwrap_or(i32::MAX));
            let mut host = WorldHost::new(data, world);
            for (row, column) in (0..rows).flat_map(|row| (0..columns).map(move |at| (row, at))) {
                host.set_table_cell(table, row, column, self.table_cell(table, row, column));
            }
        }

        let words = |start: u32| {
            std::array::from_fn(|at| self.memory.u32(start + at as u32 * 4).cast_signed())
        };
        let area: Vec<_> = (AREA..AREA + AREA_SIZE)
            .step_by(2)
            .flat_map(|at| self.memory.u16(at).to_le_bytes())
            .collect();
        world.area = Area::parse(&area).unwrap_or(world.area);
        let is_set = |address: u32| self.memory.u32(address) == 1;
        world.shows_fleet = is_set(SHOWS_FLEET);
        world.shows_outside = !is_set(SHOWS_FILM);
        let site = self.memory.tail(SITE).and_then(Site::parse);
        world.site = site.unwrap_or_default();
        world.card = Arc::new(self.card());
        world.gaze = GAZE.map(|address| self.memory.u32(address).cast_signed());
        world.dust = (0..SPECK_COUNT)
            .map(|speck| [0, 2, 4].map(|offset| self.memory.u16(DUST + speck * 8 + offset)))
            .collect();

        let ships = self.memory.u32(SHIP_TYPE_POINTER) - SHIP_TYPE;
        for record in 0..SHIP_COUNT {
            let start = ships + record * SHIP_RECORD_SIZE;
            let halves = (start..start + SHIP_RECORD_SIZE).step_by(2);
            let bytes: Vec<_> = halves
                .flat_map(|at| self.memory.u16(at).to_le_bytes())
                .collect();
            world.restore_ship(record.cast_signed(), &bytes);
        }
        self.restore_dock(world);
        self.restore_help(world);
        for index in 0..POST_COUNT {
            let field = NativeField::Post(index);
            let value = self.native_field(field);
            WorldHost::new(data, world).set_native_field(field, value);
        }

        world.route = Route {
            nodes: words(ROUTE_NODES),
            legs: words(ROUTE_LEGS),
            length: self.memory.u32(ROUTE_LENGTH) as usize,
        };
    }

    /// Copies where the player was in the help.
    fn restore_help(&self, world: &mut World) {
        const START: u32 = 0x020d_baa4;

        let [
            article_position,
            topic_position,
            first_article,
            topic,
            first_topic,
            is_kept,
        ] = std::array::from_fn(|at| self.memory.u32(START + at as u32 * 4).cast_signed());
        world.help = HelpPlace {
            topic: usize::try_from(topic).unwrap_or_default(),
            topics: HelpList {
                first: first_topic,
                position: topic_position,
            },
            articles: HelpList {
                first: first_article,
                position: article_position,
            },
            is_kept: is_kept == 1,
        };
    }

    /// Copies what a shipyard knows about the ship that is remodeled.
    fn restore_dock(&self, world: &mut World) {
        const RECORD: u32 = 0x020d_bae4;
        const BACKUP: u32 = 0x020d_bd68;
        const SPENT: [u32; 3] = [0x027e_0118, 0x027e_0110, 0x027e_0114];
        const RETURNED: [u32; 3] = [0x027e_010c, 0x027e_0104, 0x027e_0108];

        let number = |address: u32| self.memory.u32(address).cast_signed();
        let bill = Bill {
            spent: SPENT.map(number),
            returned: RETURNED.map(number),
        };
        let backup: Vec<_> = (BACKUP..BACKUP + SHIP_COUNT * SHIP_RECORD_SIZE)
            .step_by(2)
            .flat_map(|at| self.memory.u16(at).to_le_bytes())
            .collect();
        world.restore_dock(self.memory.u32(RECORD) as usize, &backup, bill);
    }

    /// Returns the saves on the game card.
    pub fn card(&self) -> Card {
        Card::from_bytes(self.memory.card())
    }

    /// Computes a digest of the script state, tables, and native fields.
    pub fn digest(&self, state: &ScriptState) -> u32 {
        let variables = state
            .variables
            .iter()
            .flat_map(|variable| variable.value.to_le_bytes());
        let parameters = state
            .parameters
            .iter()
            .flat_map(|value| value.to_le_bytes());
        let seed = state.random.seed.to_le_bytes();

        let tables = (0..TABLE_COUNT).flat_map(|table| {
            let base = self.memory.u32(TABLE_POINTERS + table * 4);
            let size =
                4 + u32::from(self.memory.u16(base)) * u32::from(self.memory.u16(base + 2)) * 2;
            self.region(base, size)
        });

        let crew = self.region(self.memory.u32(CREW_POINTER), 0x8c);
        let ships = self.region(self.memory.u32(SHIP_TYPE_POINTER), SHIP_RECORD_SIZE * 10);

        variables
            .chain(parameters)
            .chain(seed)
            .chain(tables)
            .chain(crew)
            .chain(ships)
            .fold(0x811c_9dc5, |hash, byte| {
                (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
            })
    }

    fn region(&self, address: u32, size: u32) -> impl Iterator<Item = u8> {
        self.memory
            .tail(address)
            .unwrap_or_default()
            .iter()
            .copied()
            .take(size as usize)
    }

    fn row(&self, table: Table, row: i32) -> u32 {
        let base = self.memory.u32(TABLE_POINTERS + table as u32 * 4);
        let columns = i32::from(self.memory.u16(base));
        base.wrapping_add_signed(row.wrapping_mul(columns).wrapping_mul(2).wrapping_add(4))
    }

    fn field(&self, field: NativeField) -> u32 {
        let (pointer, index, stride) = match field {
            NativeField::Post(index) => (CREW_POINTER, index, 4),
            NativeField::ShipType(index) => (SHIP_TYPE_POINTER, index, SHIP_RECORD_SIZE),
            NativeField::ShipOrder(index) => (SHIP_ORDER_POINTER, index, SHIP_RECORD_SIZE),
            NativeField::ShipPlace(index) => (SHIP_PLACE_POINTER, index, SHIP_RECORD_SIZE),
        };

        self.memory
            .u32(pointer)
            .wrapping_add_signed(index.wrapping_mul(stride.cast_signed()))
    }
}

impl ScriptHost for EmulatedHost {
    fn table_cell(&self, table: Table, row: i32, column: i32) -> u16 {
        self.memory
            .u16(self.row(table, row).wrapping_add_signed(column * 2))
    }

    fn set_table_cell(&mut self, table: Table, row: i32, column: i32, value: u16) {
        let address = self.row(table, row).wrapping_add_signed(column * 2);
        self.memory.write_main(address, &value.to_le_bytes());
    }

    fn copy_party_row(&mut self, from: i32, to: i32) {
        let columns = self.memory.u16(self.memory.u32(TABLE_POINTERS));
        let source: Vec<_> = self
            .region(self.row(Table::Party, from), u32::from(columns) * 2)
            .collect();
        self.memory.write_main(self.row(Table::Party, to), &source);
    }

    fn native_field(&self, field: NativeField) -> i32 {
        self.memory.u32(self.field(field)).cast_signed()
    }

    fn set_native_field(&mut self, field: NativeField, value: i32) {
        self.memory
            .write_main(self.field(field), &value.to_le_bytes());
    }

    fn perform(&mut self, _effect: Effect, _state: &mut ScriptState) {}
}
