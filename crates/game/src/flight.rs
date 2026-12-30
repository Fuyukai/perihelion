use perihelion_script::Table;
use serde::{Deserialize, Serialize};

use crate::{Dice, GameData, World};

/// Where the camera is, and what it looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Viewpoint {
    /// The point that it looks at.
    pub target: [i32; 3],
    /// Pitch and yaw, of which 65,536 make a turn.
    pub angles: [u16; 2],
    /// Distance from the target.
    pub distance: i32,
}

/// The part of a flight that the camera shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shot {
    /// The ship appears.
    First,
    /// From another side.
    Second,
    /// The ship flies away.
    Third,
}

/// A ship that flies past a camera, again and again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flight {
    /// Length, width, and height of the ship.
    pub size: [i32; 3],
    /// How far the ship has flown since the first shot began.
    pub position: i32,
    /// Which shot it is.
    pub shot: Shot,
    /// How far the camera turns with every step.
    pub turn: i32,
    /// Where the camera is.
    pub view: Viewpoint,
}

impl Flight {
    /// Starts the flight of a ship, from its row in the table of ships. The dice of the world say
    /// from which side it shows.
    pub(crate) fn start(data: &GameData, world: &mut World, ship: Option<i32>) -> Self {
        const LENGTH: usize = 619;
        const WIDTH: usize = 620;
        const HEIGHT: usize = 621;
        const UNIT: i32 = 16;

        let size = [LENGTH, WIDTH, HEIGHT].map(|column| {
            ship.map_or(0, |ship| {
                world.cell(data, Table::Model, ship, column) * UNIT
            })
        });
        let [length, width, height] = size;

        let mut flight = Self {
            size,
            position: 0,
            shot: Shot::First,
            turn: 0,
            view: Viewpoint {
                target: [width / 2, height / 2, length / 2],
                angles: [0; 2],
                distance: width + height,
            },
        };
        flight.begin(&mut world.dice);
        flight
    }

    /// Returns where the ship is along its course, which it starts behind its place.
    pub const fn place(&self) -> i32 {
        self.position - self.lead()
    }

    const fn lead(&self) -> i32 {
        self.size[0] / 10
    }

    /// Moves the ship and the camera, and returns the shot that begins, if one does.
    pub(crate) fn step(&mut self, dice: &mut Dice) -> Option<Shot> {
        /// Steps in which the ship flies for its own length.
        const STEPS: i32 = 1000;
        const FIRST_CUT: i32 = 375;
        const SECOND_CUT: i32 = 750;
        const END: i32 = 1250;
        const FIRST_TURN: u16 = 0xbaaa;
        const SECOND_TURN: u16 = 0xaaab;

        let step = (self.lead() + self.size[0]) / STEPS;
        let shot = self.shot;
        self.position += step;

        match shot {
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

        (self.shot != shot).then_some(self.shot)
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

/// Returns an angle that is close to none of the axes.
fn any_angle(dice: &mut Dice) -> u16 {
    const QUARTER: u32 = 0x4000;
    const SPREAD: u32 = 0x1000;

    let within = dice.below(SPREAD);
    let quarter = dice.below(3);
    (quarter * QUARTER + within + SPREAD) as u16
}
