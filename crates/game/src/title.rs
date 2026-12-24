use perihelion_script::{ScriptState, Table};

use crate::{Area, Buttons, Choice, Dice, Flight, GameData, Glints, Input, Viewpoint, World};

const HAS_FINISHED: usize = 1744;
/// Value of that variable once the game was finished in every way.
const FINISHED_TWICE: i16 = 2;

/// Passes after which a film starts by itself.
const PATIENCE: u32 = 1800;
/// The same while a song plays instead of the usual music.
const SONG_PATIENCE: u32 = 15_000;

const SPECK_COUNT: usize = 100;

/// The title screen (TITLE), on which a ship flies past.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    /// Row of the ship in the table of ships, if there is one that the player can know.
    pub ship: Option<i32>,
    /// How the ship flies.
    pub flight: Flight,
    /// Where the camera was in the pass before, if there was one.
    pub last_view: Option<Viewpoint>,
    /// Where specks of dust are, within a cube that repeats.
    pub dust: Vec<[u16; 3]>,
    /// Glints on what is bright.
    pub glints: Glints,
    /// Colours of highlights. They are still those of the scene before.
    pub highlights: [u16; 32],
    /// Passes since the screen could be seen.
    pub idle: u32,
    /// Passes so far.
    pub passes: u32,
}

impl Title {
    /// Opens the title screen, with a ship and a region of space by chance.
    pub(crate) fn open(data: &GameData, world: &mut World, script: &ScriptState) -> Self {
        let dust = scatter_dust(&mut world.dice);
        pick_area(data, world, script);
        let ship = pick_ship(data, world);
        Self {
            ship,
            flight: Flight::start(data, world, ship),
            last_view: None,
            dust,
            glints: Glints::default(),
            highlights: world.highlights,
            idle: 0,
            passes: 0,
        }
    }

    /// Goes through one pass of the main loop, and returns how the player leaves.
    ///
    /// The player can only do something while `is_open`.
    pub(crate) fn pass(
        &mut self,
        input: Input,
        is_open: bool,
        dice: &mut Dice,
        script: &ScriptState,
    ) -> Option<Choice> {
        self.passes += 1;
        self.last_view = (self.passes > 1).then_some(self.flight.view);
        self.flight.step(dice);
        self.glints.search(dice);

        if !is_open {
            return None;
        }
        if input.tap.is_some() || input.pressed.any(Buttons::A.with(Buttons::START)) {
            return Some(Choice::Start);
        }

        let patience = if is_finished_twice(script) {
            SONG_PATIENCE
        } else {
            PATIENCE
        };
        self.idle += 1;
        (self.idle > patience).then_some(Choice::Wait)
    }
}

/// Tells whether the game was finished in every way.
pub(crate) fn is_finished_twice(script: &ScriptState) -> bool {
    script.variables[HAS_FINISHED].value == FINISHED_TWICE
}

/// Puts specks of dust anywhere.
pub(crate) fn scatter_dust(dice: &mut Dice) -> Vec<[u16; 3]> {
    const SIDE: u32 = 0xffff;
    /// Limit of a number for each speck that nothing uses.
    const UNUSED: u32 = 0x19;

    (0..SPECK_COUNT)
        .map(|_| {
            let speck = [0; 3].map(|_| dice.below(SIDE) as u16);
            dice.below(UNUSED);
            speck
        })
        .collect()
}

/// Chooses what the title scenes show behind everything. It changes once the game was finished.
fn pick_area(data: &GameData, world: &mut World, script: &ScriptState) {
    const FIRST_AREA: i32 = 1;
    const AREA_COUNT: u32 = 33;

    let other = if script.variables[HAS_FINISHED].value == 0 {
        0
    } else {
        world.dice.below(AREA_COUNT).cast_signed()
    };
    if let Some(area) = Area::load(data, FIRST_AREA + other) {
        world.area = area;
    }
}

/// Chooses one of the ships in the database.
fn pick_ship(data: &GameData, world: &mut World) -> Option<i32> {
    const IS_KNOWN: usize = 585;

    let rows = i32::try_from(world.table(Table::Ship).rows()).unwrap_or(i32::MAX);
    let known: Vec<_> = (1..rows)
        .filter(|row| world.cell(data, Table::Ship, *row, IS_KNOWN) != 0)
        .collect();
    let picked = world.dice.below(known.len() as u32);

    known.get(picked as usize).copied()
}
