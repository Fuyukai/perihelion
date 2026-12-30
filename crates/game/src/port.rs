use std::fmt::{self, Display, Formatter};

use perihelion_script::{Scene, ScriptState, Table};
use serde::{Deserialize, Serialize};

use crate::{Area, Button, Face, GameData, Input, Light, World, button::hit, cutscene::numbers};

// Script variables.
const AREA: usize = 220;
const HERE: usize = 1165;
const CREDITS_HIGH: usize = 824;
const CREDITS_LOW: usize = 825;
const EVENT: usize = 1350;

// Constant variables that hold the numbers of the columns.
const SERVICES: usize = 1760;
const PLANS: usize = 1159;
const FIRST_EVENT: usize = 1160;
const NATION: usize = 1161;
const POPULATION: usize = 1163;

/// How the picture on the screens is lit up completely.
const WHITE: i32 = 16;
/// Where the panel is while it is out of view.
const PANEL_AWAY: i32 = -128;
/// Rows of labels on the panel.
const LABEL_ROWS: usize = 6;
/// Passes for which nothing can be touched after the panel closes, and after a journey between
/// the station and the ground starts.
const PANEL_REST: i32 = 0x2e;
const JOURNEY_REST: i32 = 0x5c;

/// How far a sign is from its place while it is out of view.
const SIGN_AWAY: f32 = 256.0;

/// The place of the station and of the planet's centre when the scene starts from afar.
const AFAR: Outlook = Outlook {
    station: [0x1000, 0x1000, -0x4_0000],
    planet: [0x6_4190, -0x8_77f8, 0x2_2e98],
};
/// The same when it starts close to the station.
const CLOSE: Outlook = Outlook {
    station: [0, 0x2_4dd8, 0x1_c908],
    planet: [0x6_4190, -0x8_77f8, 0x2_4dd8 - 8000],
};
/// Where they come to rest.
const IN_ORBIT: Outlook = Outlook {
    station: [0xe290, -0x7530, 0x4_74a0],
    planet: [0x6_4190, -0x9_fe98, 0x2_2e98],
};
/// The same for the view from the ground, from its start to its end.
const LANDING: Outlook = Outlook {
    station: [-10_000, -10_100, 0x2_7100],
    planet: [0, 14_000, 0],
};
const ON_GROUND: Outlook = Outlook {
    station: [-10_000, -0x2_49f0, 16_000],
    planet: [0, 0x2_22e0, 0],
};

/// Something that the player can choose at a space port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names are those on the buttons")]
pub enum Offer {
    Cta,
    Shipyard,
    Remodeling,
    System,
    BattleSim,
    Elevator,
    EditCrew,
    EditFleet,
    Help,
    Status,
    Ranking,
    Save,
    Load,
    Config,
    Tavern,
    ShipCompany,
    FightersCompany,
    ModuleCompany,
    /// A place on the ground that only exists here, by number.
    Special(i16),
    Back,
}

impl Display for Offer {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Cta => "CTA",
            Self::Shipyard => "Shipyard",
            Self::Remodeling => "Remodeling",
            Self::System => "System",
            Self::BattleSim => "Battle Sim",
            Self::Elevator => "Elevator",
            Self::EditCrew => "Edit Crew",
            Self::EditFleet => "Edit Fleet",
            Self::Help => "Help",
            Self::Status => "Status",
            Self::Ranking => "Ranking",
            Self::Save => "Save",
            Self::Load => "Load",
            Self::Config => "Config",
            Self::Tavern => "Tavern",
            Self::ShipCompany => "Ship Co.",
            Self::FightersCompany => "Fighters Co.",
            Self::ModuleCompany => "Module Co.",
            Self::Special(number) => return write!(f, "Special place {number}"),
            Self::Back => "Back",
        })
    }
}

impl Offer {
    /// Returns what happens when the player chooses it.
    pub(crate) const fn result(self) -> Outcome {
        match self {
            Self::Cta | Self::System => Outcome::Panel,
            Self::Shipyard => Outcome::Script(0x1ce),
            Self::Remodeling => Outcome::Script(0x1cf),
            Self::BattleSim => Outcome::Scene(Scene::NetPlay),
            Self::Elevator => Outcome::Descent(0x1d1),
            Self::EditCrew => Outcome::Scene(Scene::CrewEdit),
            Self::EditFleet => Outcome::Scene(Scene::Formation),
            Self::Help => Outcome::Scene(Scene::Help),
            Self::Status => Outcome::Prepared(0x20d, Scene::Status),
            Self::Ranking => Outcome::Script(0x258),
            Self::Save | Self::Load => Outcome::Scene(Scene::Save),
            Self::Config => Outcome::Scene(Scene::Config),
            Self::Tavern => Outcome::Script(0x162),
            Self::ShipCompany | Self::FightersCompany | Self::ModuleCompany => {
                Outcome::Script(0x1d3)
            }
            Self::Special(_) => Outcome::Script(0x1c2),
            Self::Back => Outcome::Return,
        }
    }
}

/// What a choice leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// A panel with more choices.
    Panel,
    /// Back to the menu.
    Return,
    /// Where a script leads, if it leads anywhere.
    Script(u16),
    /// Down to the ground, unless a script leads elsewhere.
    Descent(u16),
    /// Another scene.
    Scene(Scene),
    /// Another scene, after a script.
    Prepared(u16, Scene),
}

/// A panel with choices that slides over the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Panel {
    /// What the player can do with the crew and the fleet.
    Cta,
    /// Saving and settings.
    System,
}

impl Panel {
    /// Lists the choices on it.
    pub const fn items(self) -> &'static [Offer] {
        match self {
            Self::Cta => &[
                Offer::EditCrew,
                Offer::EditFleet,
                Offer::Help,
                Offer::Status,
                Offer::Ranking,
                Offer::Back,
            ],
            Self::System => &[Offer::Save, Offer::Load, Offer::Config, Offer::Back],
        }
    }

    const fn button(self) -> Offer {
        match self {
            Self::Cta => Offer::Cta,
            Self::System => Offer::System,
        }
    }
}

/// How far a panel is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names say it all")]
pub enum Motion {
    Start,
    Opening,
    Open,
    Closing,
    End,
}

/// What the scene shows, and what it waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// The menu of the station.
    Menu,
    /// One of the panels.
    Panel(Panel, Motion),
    /// The way down, until the screens are white.
    Descent,
    /// The end of the way down.
    Landing,
    /// The menu on the ground.
    Ground,
    /// The way up, until the screens are white.
    Ascent,
    /// The end of the way up.
    Return,
}

/// Where the models are, relative to the camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outlook {
    /// The station, or the buildings on the ground.
    pub station: [i32; 3],
    /// The planet, or the sky above the ground.
    pub planet: [i32; 3],
}

impl Outlook {
    /// Moves a small part of the way to another.
    fn approach(&mut self, target: &Self) {
        const SHARE: i32 = 6;

        let values = self.station.iter_mut().chain(&mut self.planet);
        for (value, target) in values.zip(target.station.iter().chain(&target.planet)) {
            *value += (target - *value) >> SHARE;
        }
    }
}

/// The models of one of the two views, and their light.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vista {
    /// Number of the station's model, or of the buildings on the ground.
    pub station: u32,
    /// Numbers of the planet's two models, or of the sky's.
    pub planet: [u32; 2],
    /// How fast each of the two turns.
    pub speeds: [usize; 2],
    /// Light on all of them.
    pub light: Light,
}

/// What a space port looks like.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    /// The view from orbit.
    pub orbit: Vista,
    /// The view from the ground.
    pub ground: Vista,
    /// Number of the model that is on the ground everywhere.
    pub base: u32,
}

impl Site {
    /// Loads the looks of the space port at a place.
    fn load(data: &GameData, place: i32) -> Option<Self> {
        Self::parse(data.file(&format!("/data/Config/SP{place:03}.dat")).ok()?)
    }

    /// Reads the looks of a space port from its file.
    pub fn parse(file: &[u8]) -> Option<Self> {
        const LIGHTS: usize = 0x24;

        let models: [i32; 9] = numbers(file)?;
        let models = models.map(i32::cast_unsigned);
        let [
            station,
            first,
            second,
            buildings,
            base,
            near_sky,
            far_sky,
            orbit_speeds,
            ground_speeds,
        ] = models;
        let sky = [near_sky, far_sky];
        let lights: [i32; 12] = numbers(file.get(LIGHTS..)?)?;
        let [direction, colour, ground_direction, ground_colour] =
            [0, 3, 6, 9].map(|at| [lights[at], lights[at + 1], lights[at + 2]]);

        let speeds = |word: u32| [word & 7, word >> 3 & 7].map(|speed| speed as usize);
        Some(Self {
            orbit: Vista {
                station,
                planet: [first, second],
                speeds: speeds(orbit_speeds),
                light: Light::new(direction, colour),
            },
            ground: Vista {
                station: buildings,
                planet: sky,
                speeds: speeds(ground_speeds),
                light: Light::new(ground_direction, ground_colour),
            },
            base,
        })
    }
}

/// A button of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// What it stands for. Some rows are empty.
    pub offer: Option<Offer>,
    /// Its upper left corner.
    pub position: [i32; 2],
    /// Pictures since it was last pressed.
    pub pressed: Option<u32>,
}

/// The button that has moved to the top while its panel is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    /// Its row in the menu.
    pub row: usize,
    /// Its upper left corner.
    pub position: [i32; 2],
    /// Where it goes back to.
    target: [i32; 2],
}

/// How far the fleet is with leaving.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Departure {
    /// It stays.
    None,
    /// The game is to be saved first.
    Start,
    /// The game is being saved.
    Saving,
    /// The way is free.
    Ready,
    /// It is on its way out.
    Away,
}

/// What the player did at the space port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wish {
    Select(Offer),
    Depart,
}

/// A space port, or a place on the ground below it (SPACEPORT).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Port {
    /// Row of the place in the table of places.
    pub place: i32,
    /// Number of the nation it belongs to.
    pub nation: i32,
    /// People who live there, in hundreds.
    pub population: i32,
    /// Money.
    pub credits: i32,
    /// Whether there is more on offer than at most places.
    pub is_major: bool,
    /// What it looks like.
    pub site: Site,
    /// What the scene shows.
    pub mode: Mode,
    /// Whether the ground is in view.
    pub is_ground: bool,
    /// Where the models are.
    pub outlook: Outlook,
    /// How far the planet's two models have turned.
    pub turns: [u16; 2],
    /// Passes so far.
    pub passes: u32,
    /// Passes in which space was in view.
    pub space_passes: u32,
    /// How white the screens are because of a journey to the ground, in sixteenths.
    pub whiteness: i32,
    /// Where the panel is. It is in view at zero.
    pub panel: i32,
    /// Items on the rows of the panel, and how they look.
    pub labels: [(Option<Offer>, Button); LABEL_ROWS],
    /// Buttons of the menu.
    pub entries: Vec<Entry>,
    /// The button to depart, whose age counts pictures of the lower screen.
    pub depart: Button,
    /// Items of the menu, some of which are empty.
    menu: Vec<Option<Offer>>,
    /// Items on the ground.
    town: Vec<Offer>,
    /// The button that has moved to the top, or is on its way back.
    pub card: Option<Header>,
    /// How far the menu is to the right.
    pub slide: i32,
    /// How far the panel's opening has come.
    pub gate: i32,
    /// Number of what was touched in this pass, or in the one for the upper screen before it.
    last_hit: usize,
    /// Passes for which nothing can be touched.
    pub rest: i32,
    departure: Departure,
    /// How far the sign that says that the game is being saved is from its place.
    sign: f32,
    /// Passes since saving started, for as long as the sign shows.
    signed_for: u32,
}

impl Port {
    /// Opens the scene with one of its views.
    pub(crate) fn open(data: &GameData, world: &mut World, script: &ScriptState) -> Self {
        /// Where the menu is while something else is open.
        const AWAY: i32 = 0x80;

        let value = |id: usize| i32::from(script.variables[id].value);
        let place = value(HERE);
        let cell = |column: usize| world.cell(data, Table::MapS, place, column);
        let services = cell(SERVICES);
        let menu = menu(services);
        let town = town(data, world, place);
        let [nation, population] = [cell(NATION), cell(POPULATION)];
        world.area = Area::load(data, value(AREA)).unwrap_or_default();

        let view = world.port_view;
        let is_ground = view == 6;
        let is_close = matches!(view, 0 | 1) && !world.has_departed;
        if matches!(view, 0 | 1) {
            world.has_departed = false;
        }

        let mut port = Self {
            place,
            nation,
            population,
            credits: value(CREDITS_HIGH) * 10_000 + value(CREDITS_LOW),
            is_major: menu.iter().any(Option::is_none),
            site: Site::load(data, place).unwrap_or_default(),
            mode: match view {
                1 => Mode::Panel(Panel::Cta, Motion::Start),
                6 => Mode::Descent,
                11 => Mode::Panel(Panel::System, Motion::Start),
                _ => Mode::Menu,
            },
            is_ground,
            outlook: if is_close { CLOSE } else { AFAR },
            turns: [0; 2],
            passes: 0,
            space_passes: 0,
            whiteness: if is_ground { WHITE } else { 0 },
            panel: PANEL_AWAY,
            labels: [(
                None,
                Button {
                    face: Face::Off,
                    age: 0,
                },
            ); LABEL_ROWS],
            entries: Vec::new(),
            depart: Button {
                face: Face::Off,
                age: 0,
            },
            menu,
            town,
            card: None,
            slide: if is_ground { AWAY } else { 0 },
            gate: 0,
            last_hit: 0,
            rest: 0,
            departure: Departure::None,
            sign: SIGN_AWAY,
            signed_for: 0,
        };
        world.site = port.site;
        if let Mode::Panel(panel, _) = port.mode {
            port.lift_card(panel, 0);
        }
        port
    }

    /// Tells whether nothing changes until the player does something.
    pub(crate) fn is_still(&self) -> bool {
        const NEAR: u32 = 64;

        let target = match self.mode {
            Mode::Menu | Mode::Panel(_, Motion::Open) => IN_ORBIT,
            Mode::Ground => ON_GROUND,
            _ => return false,
        };
        let values = self.outlook.station.iter().chain(&self.outlook.planet);
        let has_arrived = values
            .zip(target.station.iter().chain(&target.planet))
            .all(|(value, target)| value.abs_diff(*target) <= NEAR);

        has_arrived && self.departure == Departure::None
    }

    /// Lists what the player can choose.
    pub(crate) fn items(&self) -> Vec<Offer> {
        match self.mode {
            Mode::Menu
            | Mode::Panel(_, Motion::Closing | Motion::End)
            | Mode::Ascent
            | Mode::Return => self.menu.iter().copied().flatten().collect(),
            Mode::Panel(panel, _) => panel.items().to_vec(),
            Mode::Descent | Mode::Landing | Mode::Ground => self.town.clone(),
        }
    }

    /// Returns the panel that is open, or on its way out of view.
    pub const fn back_from(&self) -> Option<Panel> {
        match self.mode {
            Mode::Panel(panel, _) => Some(panel),
            _ => None,
        }
    }

    /// Tells whether the choices are those on the ground.
    pub(crate) const fn is_in_town(&self) -> bool {
        matches!(self.mode, Mode::Descent | Mode::Landing | Mode::Ground)
    }

    /// Tells whether the fleet is about to leave.
    pub fn is_departing(&self) -> bool {
        self.departure != Departure::None
    }

    /// Opens a panel, whose button moves to the top.
    pub(crate) fn open_panel(&mut self, item: Offer) {
        let panel = match item {
            Offer::System => Panel::System,
            _ => Panel::Cta,
        };

        self.lift_card(panel, self.slide);
        self.mode = Mode::Panel(panel, Motion::Start);
    }

    /// Goes back from a panel to the menu.
    pub(crate) fn close_panel(&mut self) {
        if let Mode::Panel(_, motion) = &mut self.mode {
            *motion = Motion::Closing;
            self.rest = PANEL_REST;
        }
    }

    /// Goes from the station to the ground.
    pub(crate) fn descend(&mut self) {
        self.rest = JOURNEY_REST;
        self.card = None;
        self.mode = Mode::Descent;
    }

    /// Goes from the ground to the station.
    pub(crate) fn ascend(&mut self) {
        self.rest = JOURNEY_REST;
        self.mode = Mode::Ascent;
    }

    /// Lets the fleet leave, once the game is saved if that is asked for.
    pub(crate) const fn cast_off(&mut self, saves: bool) {
        self.departure = if saves {
            Departure::Start
        } else {
            Departure::Ready
        };
    }

    /// Returns where the sign is that says that the game is being saved, and for how many
    /// passes it has been there, if it shows.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the original does the same"
    )]
    pub fn sign(&self) -> Option<(i32, u32)> {
        matches!(self.departure, Departure::Saving | Departure::Away)
            .then_some((self.sign as i32, self.signed_for))
    }

    /// Moves the departure on, and returns whether the scene ends now.
    ///
    /// Saving takes at least `delay` passes.
    pub(crate) fn part(&mut self, delay: u32) -> bool {
        const REST: f32 = 255.0;
        const SHARE: f32 = 0.1;

        match self.departure {
            Departure::None => {}
            Departure::Start => {
                self.sign = SIGN_AWAY;
                self.departure = Departure::Saving;
            }
            Departure::Saving => {
                self.sign -= SHARE * self.sign;
                self.signed_for += 1;
                if self.sign < 1.0 && self.signed_for >= delay {
                    self.departure = Departure::Ready;
                }
            }
            Departure::Ready | Departure::Away => {
                let leaves = self.departure == Departure::Ready;
                self.sign -= SHARE * (self.sign - REST);
                self.signed_for += 1;
                self.departure = Departure::Away;
                return leaves;
            }
        }

        false
    }

    /// Goes through one pass of the main loop, and returns what the player wants.
    ///
    /// Touches only count while `is_open`.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        world: &World,
        input: Input,
        is_open: bool,
        lower: bool,
    ) -> Option<Wish> {
        const DEPART: usize = 0x1e;

        let mut touched = self.listen(data, input, is_open);
        if !lower || touched != 0 {
            self.last_hit = touched;
        }
        self.approach();
        self.move_card();
        let target = if self.mode == Mode::Menu { 0 } else { 0x80 };
        self.slide += (target - self.slide) >> 2;

        let can_depart = world.has_flagship();
        let departs = can_depart && touched == DEPART;
        if touched == DEPART {
            touched = 0;
        }
        if lower {
            self.arrange();
            self.depart.age += 1;
            let is_lit = input.lights_buttons
                && self.depart.face == Face::Pressed
                && self.depart.age < Face::Pressed.duration();
            if !is_lit {
                self.depart = Button {
                    face: match (can_depart, departs) {
                        (false, _) => Face::Off,
                        (true, false) => Face::Ready,
                        (true, true) => Face::Pressed,
                    },
                    age: 0,
                };
            }
        }
        if input.lights_buttons {
            self.light_up(touched, departs);
        }

        let selected = self.step(touched, world.clock, lower);
        self.turn();
        self.passes += 1;
        self.space_passes += u32::from(!self.is_ground);

        if departs {
            Some(Wish::Depart)
        } else {
            selected.map(Wish::Select)
        }
    }

    /// Returns the number of what is touched just now, or zero.
    fn listen(&mut self, data: &GameData, input: Input, is_open: bool) -> usize {
        let heeds = matches!(
            self.mode,
            Mode::Menu | Mode::Panel(_, Motion::Open) | Mode::Descent | Mode::Ground
        );

        if self.departure != Departure::None || !heeds || self.rest != 0 {
            self.rest = (self.rest - 1).max(0);
            return 0;
        }

        input
            .tap
            .filter(|_| is_open)
            .map_or(0, |tap| hit(data, "U000", 0, tap).into())
    }

    /// Moves the models towards where they rest.
    fn approach(&mut self) {
        self.outlook.approach(match self.mode {
            Mode::Descent => &CLOSE,
            Mode::Landing | Mode::Ground => &ON_GROUND,
            Mode::Ascent => &LANDING,
            Mode::Menu | Mode::Panel(..) | Mode::Return => &IN_ORBIT,
        });
    }

    /// Puts the button of a panel where it moves back to when the panel closes.
    fn lift_card(&mut self, panel: Panel, slide: i32) {
        let row = self
            .menu
            .iter()
            .position(|item| *item == Some(panel.button()));

        self.card = row.map(|row| {
            let place = home(row, slide);
            Header {
                row,
                position: place,
                target: place,
            }
        });
    }

    fn move_card(&mut self) {
        const TOP: i32 = 0x10;
        const LEFT: i32 = 0x18;

        let Some(Header {
            position: [x, y],
            target,
            ..
        }) = &mut self.card
        else {
            return;
        };

        if self.mode == Mode::Menu {
            if *x < target[0] {
                *x += (target[0] + 4 - *x) >> 2;
                return;
            }

            *x = target[0];
            if *y < target[1] {
                *y += (target[1] + 4 - *y) >> 2;
            } else {
                *y = target[1];
            }
            return;
        }

        if *y > TOP {
            *y += (TOP - 4 - *y) >> 2;
            return;
        }

        *y = TOP;
        if *x > LEFT {
            *x += (LEFT - 4 - *x) >> 2;
        } else {
            *x = LEFT;
        }
    }

    /// Shows what is touched as pressed, whichever screen this pass is for.
    fn light_up(&mut self, touched: usize, departs: bool) {
        if departs {
            self.depart = Button {
                face: Face::Pressed,
                age: 0,
            };
        }

        let entry = touched
            .checked_sub(1)
            .filter(|_| self.mode == Mode::Menu)
            .and_then(|row| self.entries.get_mut(row));
        if let Some(entry) = entry {
            entry.pressed = Some(0);
        }
    }

    /// Puts the buttons of the menu where the lower screen shows them.
    fn arrange(&mut self) {
        let mut entries = Vec::with_capacity(self.menu.len());

        for (row, item) in self.menu.iter().enumerate() {
            let pressed = self.entries.get(row).and_then(|entry| entry.pressed);
            let card = self.card.filter(|card| card.row == row);
            let is_pressed = card.is_none() && self.mode == Mode::Menu && self.last_hit == row + 1;

            entries.push(Entry {
                offer: *item,
                position: card.map_or_else(|| home(row, self.slide), |card| card.position),
                pressed: if is_pressed {
                    Some(0)
                } else {
                    pressed.map(|age| age + 1)
                },
            });
        }

        self.entries = entries;
    }

    /// Does what the mode asks for, and returns the item that was chosen.
    fn step(&mut self, touched: usize, clock: u32, lower: bool) -> Option<Offer> {
        // The original counts a picture of the upper screen after it has drawn it.
        let is_beat = clock.wrapping_sub(u32::from(!lower)).is_multiple_of(2);
        for (_, label) in &mut self.labels {
            label.age += 1;
        }

        match self.mode {
            Mode::Menu => return self.show_menu(touched),
            Mode::Panel(panel, motion) => return self.show_panel(panel, motion, touched),
            Mode::Descent => {
                self.whiteness = (self.whiteness + i32::from(is_beat)).min(WHITE);
                if self.whiteness == WHITE {
                    self.outlook = LANDING;
                    self.turns = [0; 2];
                    self.is_ground = true;
                    self.mode = Mode::Landing;
                }
            }
            Mode::Landing => {
                self.whiteness -= i32::from(is_beat);
                if self.whiteness == 0 {
                    self.clear_labels();
                    self.mode = Mode::Ground;
                }
            }
            Mode::Ground => {
                self.approach();
                self.panel = (self.panel + ((4 - self.panel) >> 2)).clamp(PANEL_AWAY, 0);
                let town = std::mem::take(&mut self.town);
                let item = self.show_labels(&town, touched);
                self.town = town;
                return item;
            }
            Mode::Ascent => {
                self.panel = (self.panel + ((-0x88 - self.panel) >> 3)).clamp(PANEL_AWAY, 0);
                self.whiteness += i32::from(is_beat);
                if self.whiteness == WHITE {
                    self.gate = 0x1c;
                    self.panel = PANEL_AWAY;
                    self.outlook = CLOSE;
                    self.turns = [0; 2];
                    self.is_ground = false;
                    self.mode = Mode::Return;
                }
            }
            Mode::Return => {
                self.gate = (self.gate + ((-4 - self.gate) >> 2)).clamp(0, 0x80);
                self.whiteness -= i32::from(is_beat);
                if self.whiteness == 0 {
                    self.mode = Mode::Menu;
                }
            }
        }

        None
    }

    fn show_menu(&mut self, touched: usize) -> Option<Offer> {
        self.is_ground = false;
        self.gate = 0;
        self.panel = PANEL_AWAY;

        self.menu.get(touched.checked_sub(1)?).copied().flatten()
    }

    fn show_panel(&mut self, panel: Panel, motion: Motion, touched: usize) -> Option<Offer> {
        const HALF_OPEN: i32 = 0x20;
        const BACK: usize = 0x14;

        let mut next = motion;
        match motion {
            Motion::Start => next = Motion::Opening,
            Motion::Opening => {
                self.gate += (0x80 - self.gate) >> 3;
                if self.gate > HALF_OPEN {
                    self.clear_labels();
                    next = Motion::Open;
                }
            }
            Motion::Open => {
                self.gate = (self.gate + ((0x88 - self.gate) >> 3)).clamp(0, 0x80);
                self.panel = (self.panel + ((8 - self.panel) >> 2)).clamp(PANEL_AWAY, 0);
                let item = self.show_labels(panel.items(), touched);
                return if touched == BACK {
                    Some(Offer::Back)
                } else {
                    item
                };
            }
            Motion::Closing => {
                self.gate = (self.gate + ((-8 - self.gate) >> 2)).clamp(0, 0x80);
                self.panel = (self.panel + ((-0x88 - self.panel) >> 3)).clamp(PANEL_AWAY, 0);
                if self.panel == PANEL_AWAY {
                    next = Motion::End;
                }
            }
            Motion::End => {
                self.mode = Mode::Menu;
                return self.show_menu(touched);
            }
        }

        self.mode = Mode::Panel(panel, next);
        None
    }

    fn clear_labels(&mut self) {
        for (_, button) in &mut self.labels {
            *button = Button {
                face: Face::Off,
                age: 0,
            };
        }
    }

    /// Shows items on the panel, and returns the one that is touched.
    fn show_labels(&mut self, items: &[Offer], touched: usize) -> Option<Offer> {
        let touched = touched.checked_sub(1);

        for (row, ((shown, button), item)) in self.labels.iter_mut().zip(items).enumerate() {
            let is_touched = touched == Some(row);
            if is_touched || button.age >= button.face.duration() {
                *shown = Some(*item);
                *button = Button {
                    face: if is_touched {
                        Face::Pressed
                    } else {
                        Face::Ready
                    },
                    age: 0,
                };
            }
        }

        items.get(touched?).copied()
    }

    /// Turns the planet, or the sky above the ground.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the original drops the fraction, and the numbers are small"
    )]
    fn turn(&mut self) {
        const SPEEDS: [f32; 8] = [0.0, 0.1, 0.3, 0.5, 1.0, 1.5, 2.0, 3.0];

        let vista = self.vista();
        let factors = if self.is_ground {
            [3.0, 15.0]
        } else {
            [10.0, 5.0]
        };
        let [first, second] =
            [0, 1].map(|at| (factors[at] * SPEEDS[vista.speeds[at] & 7]) as i32 as u16);

        self.turns[0] = self.turns[0].wrapping_add(first);
        self.turns[1] = if self.is_ground {
            self.turns[1].wrapping_add(second)
        } else {
            self.turns[1].wrapping_sub(second)
        };
    }

    /// Returns the view that is shown.
    pub const fn vista(&self) -> &Vista {
        if self.is_ground {
            &self.site.ground
        } else {
            &self.site.orbit
        }
    }
}

/// Tells the script which special place the player goes to.
pub(crate) fn visit(script: &mut ScriptState, item: Offer) {
    if let Offer::Special(number) = item {
        script.set(EVENT, number.into());
    }
}

/// Lists the rows of the menu from what a place offers.
fn menu(services: i32) -> Vec<Option<Offer>> {
    let [first, second, third, transfer] = [
        services >> 8 & 0xf,
        services >> 4 & 0xf,
        (services & 0xf) >> 2,
        services >> 12 & 3,
    ];

    // The first three are empty buttons.
    let rows = [
        (first == 1, None),
        (second == 1, None),
        (third == 1, None),
        (first == 2, Some(Offer::Cta)),
        (second == 2, Some(Offer::Shipyard)),
        (second == 2, Some(Offer::Remodeling)),
        (transfer == 2, Some(Offer::System)),
        (services >> 14 == 1, Some(Offer::BattleSim)),
        (third == 2, Some(Offer::Elevator)),
    ];
    rows.into_iter()
        .filter(|(is_there, _)| *is_there)
        .map(|(_, item)| item)
        .collect()
}

/// Lists what is on the ground below a place.
fn town(data: &GameData, world: &World, place: i32) -> Vec<Offer> {
    let cell = |column: usize| world.cell(data, Table::MapS, place, column);
    let events = i32::from(data.script.variables()[FIRST_EVENT].value);
    let has_tavern = cell(SERVICES) & 3 != 0;
    let company = match cell(PLANS) {
        1 => Some(Offer::ShipCompany),
        2 => Some(Offer::FightersCompany),
        3 => Some(Offer::ModuleCompany),
        _ => None,
    };
    let special = (0..3)
        .map(|at| {
            world
                .table(Table::MapS)
                .get(place, events + at)
                .cast_signed()
        })
        .filter(|number| *number != 0)
        .map(Offer::Special);

    has_tavern
        .then_some(Offer::Tavern)
        .into_iter()
        .chain(company)
        .chain(special)
        .chain([Offer::Back])
        .collect()
}

/// Returns where a row of the menu is.
const fn home(row: usize, slide: i32) -> [i32; 2] {
    const LEFT: i32 = 0x90;
    const HEIGHT: i32 = 0x18;
    const TOP: i32 = 0x10;

    [LEFT + slide, TOP + row as i32 * HEIGHT]
}
