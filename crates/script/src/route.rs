use std::{
    collections::HashMap,
    fmt::{self, Display, Formatter},
};

use serde::{Deserialize, Serialize};

use crate::{Script, Transfer};

/// A part of the game that runs on its own until it hands over to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names are those used by the game")]
pub enum Scene {
    Logo,
    Logo2,
    Title,
    TitleMenu,
    Text,
    Encounter,
    Game,
    Result,
    Spaceport,
    Navi,
    Map3,
    Map4,
    ShipMenu,
    ShipEdit,
    WeaponEdit,
    FighterEdit,
    Plan,
    Formation,
    Library,
    Help,
    Ranking,
    Save,
    Movie,
    CrewEdit,
    Status,
    Config,
    NetPlay,
}

impl Display for Scene {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Logo => "LOGO",
            Self::Logo2 => "LOGO2",
            Self::Title => "TITLE",
            Self::TitleMenu => "TITMENU",
            Self::Text => "TEXT",
            Self::Encounter => "ENCOUNTER",
            Self::Game => "GAME",
            Self::Result => "RESULT",
            Self::Spaceport => "SPACEPORT",
            Self::Navi => "NAVI",
            Self::Map3 => "MAP3",
            Self::Map4 => "MAP4",
            Self::ShipMenu => "SHIPMENU",
            Self::ShipEdit => "SHIPEDIT",
            Self::WeaponEdit => "WEPEDIT",
            Self::FighterEdit => "CVEDIT",
            Self::Plan => "PLAN",
            Self::Formation => "FORMATION",
            Self::Library => "LIBRARY",
            Self::Help => "HELPG",
            Self::Ranking => "RANKING",
            Self::Save => "SAVE",
            Self::Movie => "MOVIE",
            Self::CrewEdit => "CHREDIT",
            Self::Status => "STATUS",
            Self::Config => "CONFIG",
            Self::NetPlay => "NETPALY2",
        })
    }
}

/// Where a script route leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// Another scene, opened with a view if it has several.
    Scene(Scene, Option<u8>),
    /// A restart of the whole program.
    Reset,
}

impl Destination {
    /// Finds the destination of a route number.
    pub const fn from_route(route: u16) -> Option<Self> {
        let (scene, view) = match route {
            1 => (Scene::Spaceport, Some(0)),
            2 => (Scene::Spaceport, Some(1)),
            3 => (Scene::Spaceport, Some(11)),
            4 => (Scene::Spaceport, Some(6)),
            5 => (Scene::Map3, None),
            6 => (Scene::Map4, None),
            7 => (Scene::Navi, None),
            8 => (Scene::Text, None),
            9 => (Scene::Encounter, None),
            10 => (Scene::ShipMenu, Some(0)),
            11 => (Scene::ShipMenu, Some(2)),
            12 => (Scene::Plan, Some(0)),
            13 => (Scene::Plan, Some(1)),
            14 => (Scene::Plan, Some(2)),
            15 | 25 => return Some(Self::Reset),
            16 => (Scene::Result, None),
            17 => (Scene::Help, Some(1)),
            18 => (Scene::Library, Some(0)),
            19 => (Scene::Library, Some(1)),
            20 => (Scene::Library, Some(2)),
            21 => (Scene::Library, Some(3)),
            22 => (Scene::Formation, None),
            23 => (Scene::Ranking, None),
            24 | 27 => (Scene::Save, None),
            26 => (Scene::Movie, None),
            _ => return None,
        };

        Some(Self::Scene(scene, view))
    }
}

impl Display for Destination {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scene(scene, None) => write!(f, "{scene}"),
            Self::Scene(scene, Some(view)) => write!(f, "{scene}, view {view}"),
            Self::Reset => write!(f, "system reset"),
        }
    }
}

/// Who reads the number with which a script leaves.
///
/// Most scenes go where it leads. Some run a script to learn something else from it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum RouteReader {
    /// The shared router, for which it stands for a scene.
    #[default]
    Router,
    /// The voyage, for which it says what the fleet meets.
    Voyage,
    /// The battle, for which it says how the battle ends.
    Battle,
    /// Nobody. The scene goes on.
    Nobody,
}

impl RouteReader {
    /// The scripts that scenes run for something else than a way to another scene.
    const GROUPS: [(u16, Self); 3] = [
        (0x171, Self::Voyage),
        (0x137, Self::Battle),
        (0x0f8, Self::Nobody),
    ];

    /// Returns what a route means, if it has a meaning.
    pub fn name(self, route: u16) -> Option<String> {
        if route == 0 {
            return self.going_on().map(str::to_owned);
        }

        let names = match self {
            Self::Router => return Destination::from_route(route).map(|to| to.to_string()),
            Self::Voyage => ["arrival", "ENCOUNTER", "TEXT"],
            Self::Battle => ["victory", "defeat", "draw"],
            Self::Nobody => return None,
        };

        let position = usize::from(route).checked_sub(1)?;
        names.get(position).map(|name| (*name).to_owned())
    }

    /// Returns what route 0 means, with which a script ends and leads nowhere.
    const fn going_on(self) -> Option<&'static str> {
        match self {
            Self::Router => Some("stay in this scene"),
            Self::Voyage => Some("voyage goes on"),
            Self::Battle => Some("battle goes on"),
            Self::Nobody => None,
        }
    }
}

/// Who reads the routes of each script group.
#[derive(Debug, Clone, Default)]
pub struct RouteReaders(HashMap<u16, RouteReader>);

impl RouteReaders {
    /// Finds the readers for all groups, given the groups that each one calls or jumps to.
    ///
    /// A script that leaves also ends those that called it, so whoever runs the first one reads the route.
    pub fn new(called_by: impl Fn(u16) -> Vec<u16>) -> Self {
        let mut readers = HashMap::new();
        let mut pending = RouteReader::GROUPS.to_vec();

        while let Some((group, reader)) = pending.pop() {
            if readers.contains_key(&group) {
                continue;
            }

            readers.insert(group, reader);
            pending.extend(called_by(group).into_iter().map(|called| (called, reader)));
        }

        Self(readers)
    }

    /// Finds the readers for all groups of a script file.
    pub fn of_script(script: &Script) -> Self {
        Self::new(|group| {
            let segments = script.group(group).unwrap_or_default();
            let transfers = script.segments()[segments].iter();
            transfers
                .filter_map(|segment| match segment.transfer {
                    Transfer::Call(called) | Transfer::Jump(called) => Some(called),
                    _ => None,
                })
                .collect()
        })
    }

    /// Returns who reads the routes of a group.
    pub fn of(&self, group: u16) -> RouteReader {
        self.0.get(&group).copied().unwrap_or_default()
    }
}
