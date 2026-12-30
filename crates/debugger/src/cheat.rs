use perihelion_game::{CREDIT_LIMIT, Game, GameData};
use perihelion_script::{Scene, Table};

use crate::edit::{Edit, Target, edits};

/// Columns of the player's and the enemy's ships, as the variables that hold their numbers.
const STATUS: u16 = 12;
const FATIGUE: u16 = 14;
const CREW: u16 = 15;
const FULL_CREW: u16 = 21;
const HEALTH: u16 = 22;
const FULL_HEALTH: u16 = 23;
/// The status of a ship that takes part.
const FIGHTS: i32 = 1;
const PLAYER_SHIPS: [u16; 5] = [0, 1, 2, 3, 4];
const ENEMY_SHIPS: [u16; 5] = [5, 6, 7, 8, 9];

/// What a battle does, and its values.
const BATTLE_MODE: u16 = 741;
const STANDARD: i32 = 0;
const MELEE: i32 = 1;
const EVENT: i32 = 2;
/// What a battle shows, and its values.
const EVENT_KIND: u16 = 760;
const GUNNERY: i32 = 0;
const DESTRUCTION: i32 = 2;

/// Something that the player gets once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gift {
    /// As much money as the player can have.
    Credits,
    /// As much fame as the player can have.
    Fame,
    /// Points for improving the design of the flagship.
    DesignPoints,
    /// The blueprints of everything that has a price.
    Blueprints,
}

impl Gift {
    /// Lists the changes that give it to the player.
    pub(crate) fn changes(self, data: &GameData, game: &Game) -> Vec<Edit> {
        /// The fame, and the copy of it that is shown.
        const FAME: [u16; 2] = [823, 1772];
        const MOST_FAME: i32 = 32_767;
        const DESIGN_POINTS: u16 = 390;
        const MOST_DESIGN_POINTS: i32 = 30_000;

        let mut changes = Changes::new(data, game);
        match self {
            Self::Credits => changes.put(Target::Credits, CREDIT_LIMIT),
            Self::Fame => {
                for id in FAME {
                    changes.raise(id, MOST_FAME);
                }
            }
            Self::DesignPoints => changes.raise(DESIGN_POINTS, MOST_DESIGN_POINTS),
            Self::Blueprints => changes.add_blueprints(),
        }

        changes.edits
    }
}

/// Rules of the game that do not hold while the player cheats.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cheats {
    /// Whether the player's ships and crews are always unharmed.
    pub spares_fleet: bool,
    /// Whether every shot that hits its target destroys it.
    pub sinks_targets: bool,
    /// Whether the player's command gauge is always full.
    pub fills_gauge: bool,
    /// Whether the crew never gets tired.
    pub rests_crew: bool,
    /// Whether every battle gives the crew a lot of experience.
    pub trains_crew: bool,
    /// Whether nobody attacks by chance on a voyage.
    pub avoids_enemies: bool,
}

impl Cheats {
    /// Lists the changes that the game needs at a moment.
    pub(crate) fn changes(self, data: &GameData, game: &Game) -> Vec<Edit> {
        const COMMAND_GAUGE: u16 = 1036;
        const FULL_GAUGE: u16 = 1720;
        /// Steps of the voyage since enemies had their last chance to attack.
        const ENCOUNTER_TIMER: u16 = 1175;

        let mut changes = Changes::new(data, game);
        let is_battle = game.scene() == Scene::Game;
        let is_voyage = game.scene() == Scene::Navi;

        if self.spares_fleet && is_battle {
            changes.undo_losses();
        }
        if self.spares_fleet && (is_battle || is_voyage) {
            changes.repair_fleet();
        }
        if self.sinks_targets && is_battle {
            changes.weaken_target();
        }
        if self.fills_gauge && is_battle {
            changes.raise(COMMAND_GAUGE, changes.value(FULL_GAUGE));
        }
        if self.rests_crew && (is_battle || is_voyage) {
            for row in PLAYER_SHIPS {
                changes.set_cell(Table::Party, row, FATIGUE, 0);
            }
        }
        if self.trains_crew && is_battle {
            changes.train_crew();
        }
        if self.avoids_enemies && is_voyage {
            changes.set(ENCOUNTER_TIMER, 0);
        }

        changes.edits
    }
}

/// Changes to a game that are being collected.
struct Changes<'game> {
    data: &'game GameData,
    game: &'game Game,
    edits: Vec<Edit>,
}

impl<'game> Changes<'game> {
    const fn new(data: &'game GameData, game: &'game Game) -> Self {
        Self {
            data,
            game,
            edits: Vec::new(),
        }
    }

    fn put(&mut self, target: Target, value: i32) {
        self.edits.extend(edits(self.game, target, value));
    }

    fn value(&self, id: u16) -> i32 {
        self.game.script.variables[usize::from(id)].value.into()
    }

    fn set(&mut self, id: u16, value: i32) {
        self.put(Target::Variable { id }, value);
    }

    /// Changes a variable unless it is as high already.
    fn raise(&mut self, id: u16, value: i32) {
        if self.value(id) < value {
            self.set(id, value);
        }
    }

    /// Finds a cell whose column is in a variable.
    fn place(&self, table: Table, row: u16, column: u16) -> Target {
        let column = self.data.script.variables()[usize::from(column)].value;

        Target::Cell {
            table: table as usize,
            row,
            column: column.unsigned_abs(),
        }
    }

    fn cell(&self, table: Table, row: u16, column: u16) -> i32 {
        self.place(table, row, column)
            .read(self.game)
            .unwrap_or_default()
    }

    fn set_cell(&mut self, table: Table, row: u16, column: u16, value: i32) {
        self.put(self.place(table, row, column), value);
    }

    fn rows(&self, table: Table) -> std::ops::Range<u16> {
        let rows = self.game.world.table(table).rows();
        0..u16::try_from(rows).unwrap_or(u16::MAX)
    }

    /// Lists those of some ships that take part.
    fn fighting(&self, ships: [u16; 5]) -> Vec<u16> {
        ships
            .into_iter()
            .filter(|row| self.cell(Table::Party, *row, STATUS) == FIGHTS)
            .collect()
    }

    /// Makes everything available in shipyards that has a price.
    fn add_blueprints(&mut self) {
        /// The price of what is not for sale.
        const NO_PRICE: i32 = 9999;
        /// Ships that nobody ever sells, although they have a price. Two of them have no deck plans.
        const UNSOLD_SHIPS: [u16; 3] = [151, 152, 158];
        const IN_STOCK: i32 = 1;
        const OWNED: i32 = 2;
        /// Tables, their columns for blueprints and prices, and what to put into the first.
        const KINDS: [(Table, u16, u16, i32); 4] = [
            (Table::Ship, 418, 419, OWNED),
            (Table::Cv, 198, 199, OWNED),
            (Table::Module, 222, 231, OWNED),
            // Slots take any weapon that is in stock.
            (Table::Weapon, 206, 403, IN_STOCK),
        ];

        for (table, blueprint, price, available) in KINDS {
            for row in self.rows(table) {
                let price = self.cell(table, row, price);
                let is_unsold = price >= NO_PRICE || UNSOLD_SHIPS.contains(&row);
                let is_for_sale = price > 0 && !(table == Table::Ship && is_unsold);
                if is_for_sale && self.cell(table, row, blueprint) < available {
                    self.set_cell(table, row, blueprint, available);
                }
            }
        }
    }

    /// Keeps the battle from showing how a ship of the player explodes, before it starts to.
    fn undo_losses(&mut self) {
        /// The health of all ships that were hit, multiplied. At zero, one of them explodes.
        const LEFT_HEALTH: u16 = 1922;

        let has_loss = |ships| {
            let mut rows = self.fighting(ships).into_iter();
            rows.any(|row| self.cell(Table::Party, row, HEALTH) == 0)
        };
        if !has_loss(PLAYER_SHIPS) || has_loss(ENEMY_SHIPS) {
            return;
        }

        self.set(LEFT_HEALTH, 1);
        // Fighters do not wait for that number.
        if self.value(BATTLE_MODE) == EVENT && self.value(EVENT_KIND) == DESTRUCTION {
            self.set(BATTLE_MODE, STANDARD);
        }
    }

    /// Repairs the player's ships, and brings back their crews.
    fn repair_fleet(&mut self) {
        const MELEE_CREW: u16 = 786;

        let mut crew = 0;
        for row in self.fighting(PLAYER_SHIPS) {
            for (left, full) in [(HEALTH, FULL_HEALTH), (CREW, FULL_CREW)] {
                let full = self.cell(Table::Party, row, full);
                self.set_cell(Table::Party, row, left, full);
            }
            crew += self.cell(Table::Party, row, FULL_CREW);
        }

        if self.game.scene() == Scene::Game && self.value(BATTLE_MODE) == MELEE {
            self.raise(MELEE_CREW, crew);
        }
    }

    /// Leaves the ship that the player fires at with as little health as possible.
    fn weaken_target(&mut self) {
        const ATTACKER: u16 = 618;
        const PLAYER: i32 = 0;
        const TARGET: u16 = 1026;

        let is_firing = self.value(BATTLE_MODE) == EVENT && self.value(EVENT_KIND) == GUNNERY;
        if !is_firing || self.value(ATTACKER) != PLAYER {
            return;
        }

        let target = self.value(TARGET);
        for row in self.fighting(ENEMY_SHIPS) {
            if i32::from(row) == target && self.cell(Table::Party, row, HEALTH) > 1 {
                self.set_cell(Table::Party, row, HEALTH, 1);
            }
        }
    }

    /// Gives everybody in the crew enough experience for the next levels.
    fn train_crew(&mut self) {
        const HAS_JOINED: u16 = 307;
        const LEVEL: u16 = 339;
        const LAST_LEVEL: i32 = 98;
        const EXPERIENCE: u16 = 336;
        /// About what the highest level takes, and low enough to add that of a battle.
        const MOST_EXPERIENCE: i32 = 30_000;

        for row in self.rows(Table::Character) {
            let has_joined = self.cell(Table::Character, row, HAS_JOINED) == 1;
            if has_joined && self.cell(Table::Character, row, LEVEL) < LAST_LEVEL {
                self.set_cell(Table::Character, row, EXPERIENCE, MOST_EXPERIENCE);
            }
        }
    }
}
