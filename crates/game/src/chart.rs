use perihelion_script::Table;
use serde::{Deserialize, Serialize};

use crate::{GameData, World};

const ROUTE_LIMIT: usize = 32;
const NOWHERE: i32 = -1;

// Constant variables that hold the numbers of the columns.
const AREA_AND_LAYER: usize = 1759;
const PATTERN: usize = 1150;
const SITUATION: usize = 1152;
const X: usize = 1153;
const Y: usize = 1154;
const SERVICES: usize = 1760;
const PLANS: usize = 1159;
const FIRST_EVENT: usize = 1160;
const NATION: usize = 1161;
const POPULATION: usize = 1163;
const STAR_SYSTEM: usize = 1184;
const FIRST_LINK: usize = 1403;

const SCENERY_AREA: usize = 1560;
const SCENERY_LAYER: usize = 1562;
const SCENERY_X: usize = 1563;
const SCENERY_Y: usize = 1564;
const SCENERY_MODEL: usize = 1569;

/// How much the player knows about a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situation {
    /// It is not on the map.
    Hidden,
    /// It is on the map, but ships cannot go there.
    Closed,
    /// Ships can go there.
    Open,
}

/// A place on the star map, such as a planet or a gate to another star system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// Number of the region of space that it is in.
    pub area: i32,
    /// How deep in the map it is.
    pub layer: i32,
    /// Position on its layer.
    pub position: [i32; 2],
    /// Whether it leads to another star system.
    pub is_gate: bool,
    /// Whether ships can go there.
    pub situation: Situation,
    /// Numbers of the places it is connected with. Zero stands for none.
    pub links: [i32; 4],
    /// What the place offers, as pairs of bits.
    pub services: i32,
    /// Which plans it sells.
    pub plans: i32,
    /// Whether something special happens there.
    pub has_event: bool,
    /// Number of the nation it belongs to.
    pub nation: i32,
    /// People who live there, in hundreds.
    pub population: i32,
    /// Number of the star system it belongs to.
    pub star_system: i32,
}

impl Place {
    /// Returns the position in units of the route, with the layer as depth.
    pub(crate) const fn point(&self) -> [i32; 3] {
        const LAYER_DEPTH: i32 = 0x80;

        [self.position[0], self.position[1], self.layer * LAYER_DEPTH]
    }
}

/// Something on the star map that is no place, such as a nebula.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Landmark {
    /// Number of the region of space that it is in.
    pub area: i32,
    /// How deep in the map it is.
    pub layer: i32,
    /// Position on its layer.
    pub position: [i32; 2],
    /// Number of its model.
    pub model: i32,
}

impl World {
    /// Returns a place by its row in the table of places.
    pub fn place(&self, data: &GameData, row: i32) -> Place {
        let table = self.table(Table::MapS);
        let cell = |column: usize, offset: i32| {
            let column = i32::from(data.script.variables()[column].value);
            i32::from(table.get(row, column + offset))
        };
        let location = cell(AREA_AND_LAYER, 0);

        Place {
            area: location & 0xff,
            layer: location >> 8,
            position: [cell(X, 0) - 0x60, cell(Y, 0) - 0x48],
            is_gate: cell(PATTERN, 0) == 0,
            situation: match cell(SITUATION, 0) {
                0 => Situation::Hidden,
                2 => Situation::Open,
                _ => Situation::Closed,
            },
            links: [0, 1, 2, 3].map(|link| {
                let column = data.script.variables()[FIRST_LINK + link].value;
                i32::from(table.get(row, column.into()))
            }),
            services: cell(SERVICES, 0),
            plans: cell(PLANS, 0),
            has_event: (0..3).any(|event| cell(FIRST_EVENT, event) != 0),
            nation: cell(NATION, 0),
            population: cell(POPULATION, 0),
            star_system: cell(STAR_SYSTEM, 0),
        }
    }

    /// Returns a landmark by its row in their table.
    pub fn landmark(&self, data: &GameData, row: i32) -> Landmark {
        let cell = |column: usize| {
            let column = data.script.variables()[column].value;
            i32::from(self.table(Table::MapSEffect).get(row, column.into()))
        };

        Landmark {
            area: cell(SCENERY_AREA),
            layer: cell(SCENERY_LAYER),
            position: [cell(SCENERY_X) - 0x92, cell(SCENERY_Y) - 0x7a],
            model: cell(SCENERY_MODEL),
        }
    }
}

/// The way that the player's fleet takes through the star map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    /// Rows of the places on the way. The original leaves old ones after the end.
    pub nodes: [i32; ROUTE_LIMIT],
    /// Distances between a place and the next.
    pub legs: [i32; ROUTE_LIMIT],
    /// Number of places on the way.
    pub length: usize,
}

impl Default for Route {
    fn default() -> Self {
        Self::through(&[])
    }
}

impl Route {
    /// Creates a route through places whose distances are not known yet.
    pub(crate) fn through(places: &[i32]) -> Self {
        let mut nodes = [NOWHERE; ROUTE_LIMIT];
        nodes[..places.len()].copy_from_slice(places);

        Self {
            nodes,
            legs: [0; ROUTE_LIMIT],
            length: places.len(),
        }
    }

    /// Returns the places on the way.
    pub fn places(&self) -> &[i32] {
        &self.nodes[..self.length.min(ROUTE_LIMIT)]
    }

    /// Returns the distances between the places on the way.
    pub fn distances(&self) -> &[i32] {
        &self.legs[..self.places().len().saturating_sub(1)]
    }

    /// Returns the last place on the way.
    pub fn end(&self) -> i32 {
        self.places().last().copied().unwrap_or(NOWHERE)
    }

    /// Returns the place before the last.
    pub fn last_but_one(&self) -> Option<i32> {
        self.places().iter().rev().nth(1).copied()
    }

    /// Tells whether two places follow each other on the way.
    pub fn connects(&self, one: i32, other: i32) -> bool {
        self.places()
            .windows(2)
            .any(|leg| leg == [one, other] || leg == [other, one])
    }

    /// Leaves the first place behind, and returns whether the way goes on after the next one.
    pub(crate) fn pass_place(&mut self) -> bool {
        const LAST_LEG: usize = 3;

        if self.length < LAST_LEG {
            return false;
        }

        self.nodes.copy_within(1..self.length, 0);
        self.legs.copy_within(1..self.length, 0);
        self.length -= 1;
        true
    }

    /// Adds a place at the end, if there is room.
    pub(crate) fn extend(&mut self, row: i32) {
        if let Some(node) = self.nodes.get_mut(self.length) {
            *node = row;
            self.length += 1;
        }
    }

    /// Takes away the last place.
    pub(crate) fn shorten(&mut self) {
        let Some(row) = self.last_but_one() else {
            return;
        };

        // The original writes the new end where the old one was.
        if let Some(node) = self.nodes.get_mut(self.length) {
            *node = NOWHERE;
        }
        self.length -= 1;
        self.nodes[self.length] = row;
    }
}

/// Returns the distance between two points as the original's fixed-point root gives it.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the root of a 63-bit number is small enough after the shift"
)]
pub fn distance(from: [i32; 3], to: [i32; 3]) -> i32 {
    let square = from
        .iter()
        .zip(to)
        .map(|(from, to)| from.wrapping_sub(to))
        .fold(0_i32, |sum, part| sum.wrapping_add(part.wrapping_mul(part)));
    let square = u64::try_from(square).unwrap_or_default();

    if square == 0 {
        return 0;
    }
    (((square << 32).isqrt() + 512) >> 10) as i32
}
