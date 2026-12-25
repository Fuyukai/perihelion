use std::fmt::{self, Display, Formatter};

/// A part of the game that runs on its own until it hands over to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
