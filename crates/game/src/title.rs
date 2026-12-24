use std::ops::Range;

use perihelion_script::{ScriptState, Table};

use crate::{Area, Buttons, Choice, Dice, GameData, Input, World};

const HAS_FINISHED: usize = 1744;
/// Value of that variable once the game was finished in every way.
const FINISHED_TWICE: i16 = 2;

/// Passes after which a film starts by itself.
const PATIENCE: u32 = 1800;
/// The same while a song plays instead of the usual music.
const SONG_PATIENCE: u32 = 15_000;

const SPECK_COUNT: usize = 100;

/// Where the camera is, and what it looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewpoint {
    /// The point that it looks at.
    pub target: [i32; 3],
    /// Pitch and yaw, of which 65,536 make a turn.
    pub angles: [u16; 2],
    /// Distance from the target.
    pub distance: i32,
}

/// The part of the flight that the camera shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shot {
    /// The ship appears.
    First,
    /// From another side.
    Second,
    /// The ship flies away.
    Third,
}

/// The title screen (TITLE), on which a ship flies past.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    /// Row of the ship in the table of ships, if there is one that the player can know.
    pub ship: Option<i32>,
    /// Length, width, and height of the ship.
    pub size: [i32; 3],
    /// How far the ship has flown since the first shot began.
    pub position: i32,
    /// Which shot it is.
    pub shot: Shot,
    /// How far the camera turns in every pass.
    pub turn: i32,
    /// Where the camera is.
    pub view: Viewpoint,
    /// Where the camera was in the pass before, if there was one.
    pub last_view: Option<Viewpoint>,
    /// Where specks of dust are, within a cube that repeats.
    pub dust: Vec<[u16; 3]>,
    /// Where the search for bright spots starts in each of the rows that have one.
    pub glints: Vec<[i32; 2]>,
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
        const LENGTH: usize = 619;
        const WIDTH: usize = 620;
        const HEIGHT: usize = 621;
        const UNIT: i32 = 16;

        let dust = scatter(&mut world.dice);
        pick_area(data, world, script);
        let ship = pick_ship(data, world);
        let size = [LENGTH, WIDTH, HEIGHT].map(|column| {
            ship.map_or(0, |ship| {
                world.cell(data, Table::Model, ship, column) * UNIT
            })
        });

        let [length, width, height] = size;
        let mut title = Self {
            ship,
            size,
            position: 0,
            shot: Shot::First,
            turn: 0,
            view: Viewpoint {
                target: [width / 2, height / 2, length / 2],
                angles: [0; 2],
                distance: width + height,
            },
            last_view: None,
            dust,
            glints: Vec::new(),
            highlights: world.highlights,
            idle: 0,
            passes: 0,
        };
        title.begin(&mut world.dice);
        title
    }

    /// Returns how far the ship is behind its position at the start.
    pub const fn lead(&self) -> i32 {
        self.size[0] / 10
    }

    /// Tells whether bright spots are looked for on a white screen, as at the start.
    pub const fn is_dazzled(&self) -> bool {
        matches!(self.passes, 3 | 4)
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
        self.last_view = (self.passes > 1).then_some(self.view);
        self.fly(dice);
        self.glints = look_for_glints(dice, self.is_dazzled());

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

    /// Moves the ship and the camera.
    fn fly(&mut self, dice: &mut Dice) {
        /// Steps in which the ship flies for its own length.
        const STEPS: i32 = 1000;
        const FIRST_CUT: i32 = 375;
        const SECOND_CUT: i32 = 750;
        const END: i32 = 1250;
        const FIRST_TURN: u16 = 0xbaaa;
        const SECOND_TURN: u16 = 0xaaab;

        let step = (self.lead() + self.size[0]) / STEPS;
        self.position += step;

        match self.shot {
            Shot::First if self.position > step * FIRST_CUT => {
                self.cut(Shot::Second, FIRST_TURN, [15, -15]);
            }
            Shot::Second if self.position > step * SECOND_CUT => {
                self.cut(Shot::Third, SECOND_TURN, [15, 50]);
            }
            Shot::Third if self.position > step * END => self.begin(dice),
            _ => {}
        }

        let yaw = &mut self.view.angles[1];
        *yaw = yaw.wrapping_sub(self.turn as u16);
    }

    /// Starts the first shot, from any side.
    fn begin(&mut self, dice: &mut Dice) {
        const TURN: i32 = 3;

        self.position = 0;
        self.shot = Shot::First;
        self.view.angles = [0; 2].map(|_| any_angle(dice));
        self.turn = if self.view.angles[1] <= 0x8000 {
            -TURN
        } else {
            TURN
        };
    }

    /// Goes on to another shot. How the camera turns depends on the quarter that it is in.
    fn cut(&mut self, shot: Shot, by: u16, turns: [i32; 2]) {
        self.shot = shot;
        self.view.angles = self.view.angles.map(|angle| angle.wrapping_add(by));
        self.turn = match self.view.angles[1] {
            0x4001..=0x8000 | 0xc001.. => turns[0],
            _ => turns[1],
        };
    }
}

/// Tells whether the game was finished in every way.
pub(crate) fn is_finished_twice(script: &ScriptState) -> bool {
    script.variables[HAS_FINISHED].value == FINISHED_TWICE
}

/// Returns an angle that is close to none of the axes.
fn any_angle(dice: &mut Dice) -> u16 {
    const QUARTER: u32 = 0x4000;
    const SPREAD: u32 = 0x1000;

    let within = dice.below(SPREAD);
    let quarter = dice.below(3);
    (quarter * QUARTER + within + SPREAD) as u16
}

/// Chooses where the search for bright spots starts, in rows that are not far apart.
///
/// It ends early if everything is bright.
fn look_for_glints(dice: &mut Dice, is_dazzled: bool) -> Vec<[i32; 2]> {
    const ROWS: Range<i32> = 16..160;
    const STEP: usize = 8;
    const SPREAD: u32 = 16;
    /// Rows after which there are as many glints as the screen can have.
    const BRIGHT_ROWS: usize = 5;

    let limit = if is_dazzled { BRIGHT_ROWS } else { usize::MAX };
    let first = ROWS.start + dice.below(SPREAD).cast_signed();
    (first..ROWS.end)
        .step_by(STEP)
        .take(limit)
        .map(|y| [dice.below(SPREAD).cast_signed(), y])
        .collect()
}

/// Puts specks of dust anywhere.
fn scatter(dice: &mut Dice) -> Vec<[u16; 3]> {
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
