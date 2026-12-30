//! What a melee looks and sounds like. The rules do not depend on any of it.

use serde::{Deserialize, Serialize};

use crate::{
    Buttons, EffectTable, Effects, Viewpoint, World,
    effects::{Burst, Dice},
};

/// People on each side who show, of whom the first is the leader.
const ROW_COUNT: usize = 10;
/// People for whom one of those stands.
const SHARE: i32 = 10;
/// Moves that depend on what a side was told to do, and then two others.
const MOVE_COUNT: usize = 10;
const FALL: usize = 8;
const ARRIVE: usize = 9;
const FALL_SOUND: i32 = 0x1c;

/// A move, as an effect and the number of steps until the next one.
type Move = (usize, u16);

const LEADER_MOVES: [Move; MOVE_COUNT] = [
    (208, 12),
    (208, 12),
    (208, 12),
    (208, 12),
    (208, 12),
    (209, 32),
    (210, 32),
    (211, 32),
    (203, 12),
    (208, 12),
];
const CREW_MOVES: [usize; MOVE_COUNT] = [202, 204, 205, 206, 202, 202, 202, 202, 203, 212];
const CREW_STEPS: u16 = 12;
/// The effects of the enemy come so much later in the file.
const ENEMY_MOVES: usize = 0x1e;
/// Effects for losses on each side.
const LOSSES: [usize; 2] = [0xc9, 0xe7];
/// Directions in which both sides look.
const YAWS: [u16; 2] = [0, 0x8000];

/// Someone who fights in a melee.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Fighter {
    position: [i32; 3],
    /// Steps until the next move.
    delay: u16,
    is_down: bool,
    /// Whether nobody takes this place any more.
    is_gone: bool,
}

/// The people who fight in a melee, first the player's and then the enemy's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Crowd {
    rows: [[Fighter; ROW_COUNT]; 2],
    /// What both sides do.
    commands: [i32; 2],
    /// How many people each side had when somebody fell, and at the last look.
    counts: [[i32; 2]; 2],
}

impl Crowd {
    /// Lines up both sides.
    pub(crate) fn gather(dice: &mut Dice) -> Self {
        const FRONT: i32 = 5000;
        const STAGGER: i32 = 6500;
        const NEAREST: i32 = 30_000;
        const GAP: i32 = 5000;
        const LONGEST_DELAY: u32 = 10;

        let mut rows = [[Fighter::default(); ROW_COUNT]; 2];
        for index in 0..ROW_COUNT {
            let number = index as i32;
            let x = FRONT + number % 2 * STAGGER;
            let z = NEAREST - number * GAP;

            for (row, x) in rows.iter_mut().zip([-x, x]) {
                row[index] = Fighter {
                    position: [x, 0, z],
                    delay: dice.below(LONGEST_DELAY) as u16,
                    ..Fighter::default()
                };
            }
        }

        Self {
            rows,
            commands: [0; 2],
            counts: [[0; 2]; 2],
        }
    }

    /// Takes note of how many people there are at the start.
    pub(crate) const fn count(&mut self, counts: [i32; 2]) {
        self.counts = [counts; 2];
    }

    /// Tells both sides what to do.
    pub(crate) const fn command(&mut self, commands: [i32; 2]) {
        self.commands = commands;
    }

    /// Returns where the leader of a side is.
    fn leader(&self, side: usize) -> [i32; 3] {
        self.rows[side][0].position
    }

    /// Lets everyone go on for a step. `counts` says how many people there are.
    pub(crate) fn step(
        &mut self,
        table: &EffectTable,
        effects: &mut Effects,
        world: &mut World,
        counts: [i32; 2],
    ) {
        /// Somebody makes a sound in one of so many moves.
        const RARITY: u32 = 10;

        for index in 0..ROW_COUNT {
            for (side, count) in counts.into_iter().enumerate() {
                let fighter = &mut self.rows[side][index];
                if fighter.delay != 0 || fighter.is_gone {
                    fighter.delay = fighter.delay.wrapping_sub(1);
                    continue;
                }

                if world.dice.below(RARITY) == 1 {
                    world.sounds.play_effect(noise(self.commands[1 - side]));
                }

                let [x, _, z] = fighter.position;
                let mut start = |effect: usize, yaw: u16| {
                    let burst = Burst {
                        effect,
                        owner: None,
                        position: [x, 0, z],
                        angles: [0, yaw],
                        repeats: None,
                        colour: None,
                    };
                    effects.start(table, burst, &mut world.dice);
                };
                if count != self.counts[1][side] {
                    self.counts[1][side] = count;
                    start(LOSSES[side], YAWS[side]);
                }

                let Some(action) = self.choose(side, index, count) else {
                    continue;
                };
                let (effect, steps) = if index == 0 {
                    LEADER_MOVES[action]
                } else {
                    (CREW_MOVES[action], CREW_STEPS)
                };
                // Newcomers of the enemy run the other way.
                let yaw = if action == ARRIVE { 0 } else { YAWS[side] };
                start(effect + side * ENEMY_MOVES, yaw);
                if index == 0 && action == FALL {
                    world.sounds.play_effect(FALL_SOUND);
                }

                self.rows[side][index].delay = steps - 2;
            }
        }
    }

    /// Returns what somebody does next, unless their place stays empty from now on.
    fn choose(&mut self, side: usize, index: usize, count: i32) -> Option<usize> {
        let standing = self.rows[side][1..]
            .iter()
            .filter(|fighter| !fighter.is_down)
            .count();
        let fighter = &mut self.rows[side][index];
        let action = usize::try_from(self.commands[side]).unwrap_or_default();
        let action = action.min(MOVE_COUNT - 1);

        if index == 0 {
            fighter.is_gone |= count == 0;
            return Some(if count == 0 { FALL } else { action });
        }

        let mut action = action;
        if fighter.is_down {
            let needed = 1 + SHARE * standing as i32 + SHARE;
            if needed >= count {
                fighter.is_gone = true;
                return None;
            }

            fighter.is_down = false;
            action = ARRIVE;
        }

        let seen = &mut self.counts[0][side];
        if *seen - SHARE > count || count == 0 {
            *seen = count;
            fighter.is_down = true;
            action = FALL;
        }
        Some(action)
    }
}

/// Returns the sound of what the other side does.
const fn noise(command: i32) -> i32 {
    match command {
        1 | 5 => 0x1b,
        2 | 6 => 0x1a,
        3 | 7 => 0x19,
        8 => 0x1c,
        _ => 0,
    }
}

/// The camera of a melee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CrowdCamera {
    position: [i32; 3],
    /// The side whose leader it follows, if it does.
    follows: Option<usize>,
    /// Pitch, yaw, and distance, as they are and as they are going to be.
    shown: [i32; 3],
    wanted: [i32; 3],
    /// What it sees, which it finds out when it moves.
    pub(crate) view: Viewpoint,
}

impl CrowdCamera {
    const DISTANCE: i32 = 67_500;

    /// Returns the camera at the start of a battle.
    pub(crate) const fn new() -> Self {
        const POSITION: [i32; 3] = [0, 10_000, 11_200];

        Self {
            position: POSITION,
            follows: None,
            shown: [0, 0, Self::DISTANCE],
            wanted: [0, 0, Self::DISTANCE],
            view: Viewpoint {
                target: POSITION,
                angles: [0x672, 0xf952],
                distance: 0x1_9000,
            },
        }
    }

    /// Gets ready for a melee. It stays where it was in the last one.
    pub(crate) const fn reset(&mut self) {
        *self = Self {
            position: self.position,
            follows: self.follows,
            view: self.view,
            ..Self::new()
        };
    }

    /// Follows someone else.
    pub(crate) const fn look_on(&mut self) {
        self.follows = match self.follows {
            None => Some(0),
            Some(0) => Some(1),
            Some(_) => None,
        };
    }

    /// Moves it by a step. The player can turn it.
    pub(crate) fn step(&mut self, crowd: &Crowd, held: Buttons) {
        const PITCH: i32 = 1000;
        const YAW: i32 = 1000;
        const TURN: i32 = 100;
        const WAY: i32 = 1000;
        const DISTANCES: [i32; 2] = [65_000, 70_000];

        let [goal_x, _, goal_z] = self.follows.map_or([0; 3], |side| crowd.leader(side));
        let [x, _, z] = &mut self.position;
        *x -= (*x - goal_x) >> 4;
        *z -= (*z - goal_z) >> 5;

        let way =
            |more: Buttons, less: Buttons| i32::from(held.any(more)) - i32::from(held.any(less));
        let [pitch, yaw, distance] = &mut self.wanted;
        // The original means to limit this to both sides of zero, but forgets a sign.
        *pitch = PITCH;
        *yaw = (*yaw + TURN * way(Buttons::RIGHT, Buttons::LEFT)).clamp(-YAW, YAW);
        *distance =
            (*distance + WAY * way(Buttons::L, Buttons::R)).clamp(DISTANCES[0], DISTANCES[1]);

        for (shown, wanted) in self.shown.iter_mut().zip(self.wanted) {
            *shown += (wanted - *shown) >> 3;
        }
        let [pitch, yaw, distance] = self.shown;
        self.view = Viewpoint {
            target: self.position,
            angles: [pitch as u16, yaw as u16],
            distance,
        };
    }
}
