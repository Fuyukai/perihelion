use perihelion_script::{Scene, ScriptState, Table};
use serde::{Deserialize, Serialize};

use crate::{Button, Buttons, Choice, Face, GameData, Input, World, button::hit, sounds::Reply};

// Script variables.
const HERE: usize = 1165;
const LEFT_BEHIND: usize = 1168;
const HOW_IT_STARTS: usize = 1169;
const STAR_SYSTEM: usize = 1181;
const LAST_STAR_SYSTEM: usize = 1182;
const CANNOT_RETURN: usize = 1272;

// Constant variables that hold the numbers of the columns.
const FIRST_LINK: usize = 1176;
const GATE: usize = 1183;
const KIND: usize = 1248;
const X: usize = 1249;
const Y: usize = 1250;

const LINK_COUNT: usize = 5;
const KIND_COUNT: usize = 3;

/// Length of a unit of a star system's position.
const UNIT: f64 = 41.64;
/// How far the view can move from the middle.
const LIMITS: [f64; 2] = [7994.88, 5996.16];
const SIGN_DEPTH: i32 = 0x5a4;
const GALAXY_DEPTH: i32 = 0x400;

/// A star system on the map of the galaxy, seen from one of its gates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StarSystem {
    /// Position on the map.
    position: [i32; 2],
    /// Which kind of sign stands for it.
    kind: usize,
}

/// What a sign on the map of the galaxy stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GateSymbol {
    /// The ring around the destination.
    Destination,
    /// The ring around where the player is.
    Origin,
    /// A star system.
    StarSystem {
        /// Which kind of sign stands for it.
        kind: usize,
        /// Step of its motion.
        age: u32,
    },
    /// The galaxy itself.
    Galaxy,
}

/// A sign on the map of the galaxy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateSign {
    /// What it stands for.
    pub symbol: GateSymbol,
    /// Place on the map, which stays the same while the map moves.
    pub place: [i32; 2],
    /// Position in space.
    pub position: [i32; 3],
}

/// What the player did to leave the map of the galaxy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GateWish {
    /// Goes through the gate, to this row of the table of star systems.
    Warp(i32),
    /// Goes back to the star map.
    Return,
}

/// The map of the galaxy, on which the player chooses where a void gate leads (MAP4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateMap {
    /// Row of the star system in which the player is.
    pub origin: i32,
    /// Rows of the star systems to which the gate can lead.
    pub destinations: Vec<i32>,
    /// Row of the destination that the player has chosen.
    pub chosen: Option<i32>,
    /// The destination that the lower screen shows as chosen.
    pub shown: Option<i32>,
    /// How far the map has moved.
    pub shift: [i32; 2],
    /// Where the map moves to.
    pub target: [i32; 2],
    /// Buttons to go through the gate and to return, as the lower screen shows them.
    pub buttons: [Button; 2],
    /// What the upper screen shows, in this order.
    pub signs: Vec<GateSign>,
    /// Pictures of the upper screen so far.
    pub steps: i32,
    next_buttons: [Button; 2],
    can_return: bool,
    /// Steps of the motion of each kind of star system.
    ages: [u32; KIND_COUNT],
}

impl GateMap {
    /// Opens the map at the star system that the script names.
    pub(crate) fn open(data: &GameData, world: &World, script: &ScriptState) -> Self {
        let origin = script.variables[STAR_SYSTEM].value.into();
        let links =
            (0..LINK_COUNT).map(|link| world.cell(data, Table::MapL, origin, FIRST_LINK + link));
        let button = Button {
            face: Face::Off,
            age: Face::Off.duration(),
        };

        let mut map = Self {
            origin,
            destinations: links.filter(|row| *row != 0).collect(),
            chosen: None,
            shown: None,
            shift: [0; 2],
            target: [0; 2],
            buttons: [button; 2],
            signs: Vec::new(),
            steps: 0,
            next_buttons: [button; 2],
            can_return: script.variables[CANNOT_RETURN].value == 0,
            ages: [0; KIND_COUNT],
        };
        map.look_at(data, world, origin);
        map
    }

    /// Tells whether the map has arrived where it moves to.
    pub(crate) fn is_still(&self) -> bool {
        // It stops short of its target, where a tenth of the way is less than a step.
        (0..2).all(|axis| self.shift[axis].abs_diff(self.target[axis]) <= 10)
    }

    /// Lists what the player can do.
    pub(crate) fn choices(&self) -> Vec<Choice> {
        let rows = self.destinations.iter();
        let warps = rows.filter_map(|row| Some(Choice::Warp(u16::try_from(*row).ok()?)));
        let back = self.can_return.then_some(Choice::Back);

        warps.chain(back).collect()
    }

    /// Handles the buttons and the list of destinations.
    ///
    /// Touches only count while `is_open`.
    pub(crate) fn listen(
        &mut self,
        data: &GameData,
        world: &mut World,
        input: Input,
        is_open: bool,
    ) -> Option<GateWish> {
        const WARP: u8 = 1;
        const RETURN: u8 = 2;
        const FIRST_DESTINATION: u8 = 10;

        let tap = input.tap.filter(|_| is_open);
        let touched = tap.map_or(0, |tap| hit(data, "D000", 0, tap));
        self.scroll(input.held);

        let wish = match (touched, self.chosen) {
            (WARP, Some(row)) => Some(GateWish::Warp(row)),
            (RETURN, _) if self.can_return => Some(GateWish::Return),
            _ => None,
        };
        let works = [self.chosen.is_some(), self.can_return];
        for ((button, works), spot) in self.next_buttons.iter_mut().zip(works).zip([WARP, RETURN]) {
            let face = match works {
                false => Face::Off,
                true if touched == spot => Face::Pressed,
                true => Face::Ready,
            };
            button.show(face, Face::Ready.duration());
        }

        let index = touched.checked_sub(FIRST_DESTINATION).map(usize::from);
        if let Some(row) = index
            .and_then(|index| self.destinations.get(index))
            .copied()
        {
            self.chosen = Some(row);
            self.look_at(data, world, row);
            // The original answers once for each line of the list.
            for _ in &self.destinations {
                world.sounds.reply(Reply::Press);
            }
        }

        wish
    }

    /// Moves what the upper screen shows by one step.
    pub(crate) fn present(&mut self, data: &GameData, world: &World) {
        const SPEED: f32 = 0.1;

        self.buttons = self.next_buttons;
        self.shown = self.chosen;
        self.steps += 1;
        self.keep_near();
        for (shift, target) in self.shift.iter_mut().zip(self.target) {
            *shift = approach(*shift, target, SPEED);
        }

        self.signs.clear();
        self.place_signs(data, world);
    }

    /// Lists the star systems, and the rings around two of them.
    fn place_signs(&mut self, data: &GameData, world: &World) {
        let rows = i32::try_from(world.table(Table::MapL).rows()).unwrap_or(i32::MAX);
        let systems: Vec<_> = (1..rows)
            .map(|row| (row, StarSystem::read(data, world, row)))
            .collect();

        // Several gates can belong to the same star system, which is only drawn once.
        for (index, (row, system)) in systems.iter().enumerate() {
            let mut earlier = systems[..index].iter();
            if earlier.any(|(_, other)| other.position == system.position) {
                continue;
            }

            self.signs.extend(self.ring(*row, system));
            self.mark(system);
        }

        // The rings and what they are around are drawn once more, over everything else.
        for (row, system) in &systems {
            let Some(ring) = self.ring(*row, system) else {
                continue;
            };
            self.signs.push(ring);
            self.mark(system);
        }

        let [x, y] = self.shift;
        self.signs.push(GateSign {
            symbol: GateSymbol::Galaxy,
            place: [0; 2],
            position: [x, y, GALAXY_DEPTH],
        });
    }

    /// Returns the ring around a star system, if it has one.
    fn ring(&self, row: i32, system: &StarSystem) -> Option<GateSign> {
        let symbol = if self.chosen == Some(row) {
            GateSymbol::Destination
        } else if self.origin == row {
            GateSymbol::Origin
        } else {
            return None;
        };

        Some(GateSign {
            symbol,
            place: system.position,
            position: self.position(system),
        })
    }

    /// Adds the sign for a star system. Each one moves on the motion of its kind.
    fn mark(&mut self, system: &StarSystem) {
        let age = &mut self.ages[system.kind];
        *age += 1;

        self.signs.push(GateSign {
            symbol: GateSymbol::StarSystem {
                kind: system.kind,
                age: *age,
            },
            place: system.position,
            position: self.position(system),
        });
    }

    fn position(&self, system: &StarSystem) -> [i32; 3] {
        let [x, y] = [0, 1].map(|axis| {
            let place = UNIT * f64::from(system.position[axis]);
            whole(f64::from(self.shift[axis]) + place)
        });
        [x, y, SIGN_DEPTH]
    }

    /// Lets the map move until a star system is in the middle.
    fn look_at(&mut self, data: &GameData, world: &World, row: i32) {
        let system = StarSystem::read(data, world, row);
        self.target = system.position.map(|value| whole(-UNIT * f64::from(value)));
    }

    /// Moves the map with the direction keys.
    fn scroll(&mut self, held: Buttons) {
        const STEP: i32 = 150;
        const KEYS: [[Buttons; 2]; 2] = [
            [Buttons::LEFT, Buttons::RIGHT],
            [Buttons::DOWN, Buttons::UP],
        ];

        for (target, [more, less]) in self.target.iter_mut().zip(KEYS) {
            *target += STEP * (i32::from(held.any(more)) - i32::from(held.any(less)));
        }
        self.keep_near();
    }

    /// Keeps the map from moving too far from the middle.
    fn keep_near(&mut self) {
        for (target, limit) in self.target.iter_mut().zip(LIMITS) {
            *target = whole(f64::from(*target).clamp(-limit, limit));
        }
    }

    /// Tells the script that the player goes through the gate to another star system.
    pub(crate) fn warp(&self, data: &GameData, world: &World, script: &mut ScriptState, row: i32) {
        script.set(LAST_STAR_SYSTEM, self.origin);
        script.set(STAR_SYSTEM, row);
        arrive(data, world, script, row);
    }

    /// Tells the script that the player stays, and returns the scene that they came from.
    pub(crate) fn leave(&self, data: &GameData, world: &World, script: &mut ScriptState) -> Scene {
        arrive(data, world, script, self.origin);
        Scene::Map3
    }
}

impl StarSystem {
    fn read(data: &GameData, world: &World, row: i32) -> Self {
        let kind = world.cell(data, Table::MapL, row, KIND);

        Self {
            position: [X, Y].map(|column| signed(world.cell(data, Table::MapL, row, column))),
            kind: usize::try_from(kind)
                .unwrap_or_default()
                .min(KIND_COUNT - 1),
        }
    }
}

/// Puts the player at the gate of a star system.
fn arrive(data: &GameData, world: &World, script: &mut ScriptState, row: i32) {
    script.set(HERE, world.cell(data, Table::MapL, row, GATE));
    script.set(LEFT_BEHIND, 0);
    script.set(HOW_IT_STARTS, 0);
}

/// Reads the value of a cell that can be below zero.
#[expect(clippy::cast_possible_truncation, reason = "cells have 16 bits")]
fn signed(cell: i32) -> i32 {
    i32::from(cell as i16)
}

#[expect(clippy::cast_possible_truncation, reason = "the map is small")]
const fn whole(value: f64) -> i32 {
    value as i32
}

/// Returns a value that is a share of the way nearer to another.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the original calculates with small floating-point numbers"
)]
fn approach(from: i32, to: i32, share: f32) -> i32 {
    (from as f32 + share * (to - from) as f32) as i32
}
