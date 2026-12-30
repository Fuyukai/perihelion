use std::{
    fmt::{self, Display, Formatter},
    ops::Range,
    sync::Arc,
};

use perihelion_script::{
    Destination, Engine, Next, Operand, Scene, ScriptFault, ScriptState, Step, Table, TextPart,
    read_name,
};
use serde::{Deserialize, Serialize};

use crate::{
    Article, Battle, BlueprintKind, BlueprintShop, Bookmark, Card, Category, ConfigScreen,
    CrewEditor, Curtain, Dialogue, Dice, DockPage, Emblem, Encounter, Errand, FighterEditor,
    Formation, GameData, GateMap, HelpScreen, Input, Library, Logo, ModuleEditor, Movie, Offer,
    Orders, Outcome, Part, Port, Ranking, Reel, Results, SaveScreen, SettingOption, ShipMenu,
    StarMap, StatusScreen, Title, TitleMenu, Voyage, WeaponEditor, World, WorldHost,
    card::{AUTOMATIC_SLOT, Loaded},
    encounter::can_escape,
    file_number,
    gate_map::GateWish,
    library::{self, LibraryWish},
    map::Parting,
    port::{self, Wish},
    purse,
    save_screen::SaveWish,
    ship_menu::DockWish,
    sounds::{Reply, recording},
    title::is_finished_twice,
    voyage::Incident,
    world::{Muster, SHIP_COUNT, SHIP_NAME_LENGTH},
};

pub(crate) const BATTLE_RESULT: usize = 1866;
const SKIP_ENCOUNTER: usize = 1335;
const DEPARTS: usize = 1227;
const HERE: usize = 1165;
const LIBRARY_MUSIC: i32 = 14;
const LAUNCH_SCRIPT: u16 = 0x1a5;
const WARP_SCRIPT: u16 = 0x1b4;
const TRAVEL_SCRIPT: u16 = 0x171;
const ARRIVAL_SCRIPT: u16 = 0x1a2;
const ENEMY_SCRIPT: u16 = 0x155;
const ESCAPE_SCRIPT: u16 = 0x189;
const AFTERMATH_SCRIPT: u16 = 0x1d0;
const REWARD_SCRIPT: u16 = 0xf8;
const HOMEWARD_SCRIPT: u16 = 0x1b0;
const MOORING_SCRIPT: u16 = 0x129;
/// The script that runs before the ranking opens, which lets other fleets become more famous.
const RIVALS_SCRIPT: u16 = 0x344;
/// The script that runs when the player leaves the ranking, which counts their successes.
const RANKED_SCRIPT: u16 = 0x391;
/// The script that runs when the player leaves the help.
const HELPED_SCRIPT: u16 = 0x254;
const ASCENT_SCRIPT: u16 = 0x1d2;
const SAVE_CHECK_SCRIPT: u16 = 0x1cb;
const DEPARTURE_SCRIPT: u16 = 0x1a4;
const MUSTER_SCRIPT: u16 = 0x16a;
const INSPECTION_SCRIPT: u16 = 0x48;
const NEW_GAME_SCRIPT: u16 = 0x1d6;
const EXTRA_MODE_SCRIPT: u16 = 0x36;
const SAVED_SCRIPT: u16 = 0x61;
const LOADED_SCRIPT: u16 = 0x21d;
const UNDOCKING_SCRIPT: u16 = 0x1cc;
const REGROUPED_SCRIPT: u16 = 0x2e6;
const SHOPPED_SCRIPT: u16 = 0x1d4;
/// The view of a space port that shows the panel for saving and the settings.
const SYSTEM_PANEL: u8 = 11;
/// The variable that says that a finished game waits to be saved.
const IS_FINISHED: usize = 241;
/// The variable that says whether the game may be saved now.
const MAY_SAVE: usize = 1336;

/// The effect that plays all the time before a battle.
const HUM: i32 = 7;
const HUM_FADE: i32 = 20;
/// An effect that ends with the screens before and after a battle.
const FLYBY: i32 = 29;
/// The effect that plays when a battle is won.
const TRIUMPH: i32 = 0x4c;
/// How slowly the music ends when the game is over.
const GAME_OVER_FADE: i32 = 20;

/// Something the player can do at a moment when the game waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Choice {
    /// Picks one of the choices in dialogue, by position.
    Reply(i16),
    /// Leaves the title screen.
    Start,
    /// Waits at the title screen until a film starts, or for the end of a film or a logo.
    Wait,
    /// Goes on before the end of a film or a logo.
    Skip,
    /// Starts a new game.
    NewGame,
    /// Starts the game's Extra Mode.
    ExtraMode,
    /// Opens the list of saves from the title menu.
    LoadGame,
    /// Opens a part of the database.
    Browse(Category),
    /// Lets the help explain something.
    Explain(Article),
    /// Opens a text about something in the database, by its row in the table of its category.
    Read(u16),
    /// Enters battle.
    Battle,
    /// Flees before a battle.
    Escape,
    /// Lets a step of the battle happen, with what the player orders before it.
    Fight(Orders),
    /// Leaves a battle that has ended.
    LeaveBattle,
    /// Ends a battle at once, which the player cannot do in the game itself.
    EndBattle(Outcome),
    /// Dismisses the results of a battle.
    Accept,
    /// Picks a place on the star map, by its row in the table of places.
    Pick(u16),
    /// Goes through a void gate, to a row of the table of star systems.
    Warp(u16),
    /// Sets off along the route on the star map.
    Launch,
    /// Goes on with a voyage for as far as the script looks ahead.
    Travel,
    /// Opens the star map during a voyage.
    OpenMap,
    /// Chooses something at a space port.
    Select(Offer),
    /// Leaves a space port.
    Depart,
    /// Saves the game in one of the slots on the card.
    Save(usize),
    /// Loads the game from one of the slots on the card.
    Load(usize),
    /// Chooses an option in the settings.
    Set(SettingOption),
    /// Chooses the usual options in the settings.
    Defaults,
    /// Accepts what the player has done, such as the options in the settings.
    Done,
    /// Picks a ship to buy, by its row in the table of ships.
    Buy(u16),
    /// Buys that ship with a name, in the game's own character numbers.
    Name([u8; SHIP_NAME_LENGTH]),
    /// Sells one of the player's ships, by its record.
    Sell(usize),
    /// Opens the page on which one of the player's ships is remodeled.
    Remodel(usize),
    /// Goes on to change a part of that ship.
    Edit(Part),
    /// Gives one of the player's ships a number in the formation, by its record.
    Place(usize, i32),
    /// Moves a number to a place in the formation, and the number there to where it was.
    Move(i32, usize),
    /// Ticks a blueprint in a shop or takes the tick away, by the row in the table of its kind.
    Tick(BlueprintKind, u16),
    /// Ticks blueprints in the order of the list, for as long as there is money.
    TickAll,
    /// Gives a person a post on the flagship, by the row in the table of characters.
    Assign(u16, usize),
    /// Takes the person with a post away from it.
    Relieve(usize),
    /// Adds a module to a ship, by its row in the table of modules. It has no place yet.
    Install(u16),
    /// Moves one of the ship's modules, by position, to a place on the plan of the hull.
    Fit(usize, [i32; 2]),
    /// Takes one of the ship's modules out, by position.
    Remove(usize),
    /// Puts a weapon into a slot of a ship, by its row in the table of weapons.
    Equip(usize, u16),
    /// Takes the weapon out of a slot.
    Unequip(usize),
    /// Replaces the fighters on a ship by one of a type, by its row in the table of fighters.
    Board(u16),
    /// Changes how many fighters are on a ship.
    Muster(i32),
    /// Takes all ships out of the formation, takes back the changes to a ship, or takes all ticks,
    /// posts, modules, or fighters away.
    Clear,
    /// Goes back to where the player came from.
    Back,
    /// Runs a script group, which the player cannot do in the game itself.
    RunGroup(u16),
}

impl Choice {
    /// Tells whether the player only lets the game go on with this.
    pub fn is_passive(self) -> bool {
        matches!(self, Self::Fight(orders) if orders.is_empty())
    }
}

impl Display for Choice {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reply(reply) => write!(f, "Reply {reply}"),
            Self::Start => write!(f, "Start"),
            Self::Wait => write!(f, "Wait"),
            Self::Skip => write!(f, "Skip"),
            Self::NewGame => write!(f, "New Game"),
            Self::ExtraMode => write!(f, "Extra Mode"),
            Self::LoadGame => write!(f, "Load Game"),
            Self::Browse(category) => write!(f, "Browse {category}"),
            Self::Explain(article) => write!(f, "Explain {article}"),
            Self::Read(row) => write!(f, "Read about record {row}"),
            Self::Battle => write!(f, "Battle"),
            Self::Escape => write!(f, "Escape"),
            Self::Fight(orders) => write!(f, "{orders}"),
            Self::LeaveBattle => write!(f, "Leave the battle"),
            Self::EndBattle(outcome) => write!(f, "{outcome:?} at once"),
            Self::Accept => write!(f, "Accept"),
            Self::Pick(row) => write!(f, "Pick place {row}"),
            Self::Warp(row) => write!(f, "Warp to star system {row}"),
            Self::Launch => write!(f, "Launch"),
            Self::Travel => write!(f, "Travel on"),
            Self::OpenMap => write!(f, "Open the map"),
            Self::Select(item) => write!(f, "{item}"),
            Self::Depart => write!(f, "Depart"),
            Self::Save(slot) => write!(f, "Save as file {}", file_number(*slot)),
            Self::Load(AUTOMATIC_SLOT) => write!(f, "Load the automatic save"),
            Self::Load(slot) => write!(f, "Load file {}", file_number(*slot)),
            Self::Set(option) => write!(f, "{option}"),
            Self::Defaults => write!(f, "Default"),
            Self::Done => write!(f, "Done"),
            Self::Buy(kind) => write!(f, "Buy ship type {kind}"),
            Self::Name(name) => write!(f, "Buy it with the name {}", read_name(name)),
            Self::Sell(record) => write!(f, "Sell ship {record}"),
            Self::Remodel(record) => write!(f, "Remodel ship {record}"),
            Self::Edit(part) => write!(f, "Change the {part}"),
            Self::Place(record, number) => write!(f, "Give ship {record} number {number}"),
            Self::Move(number, place) => {
                let depth = ["back", "centre", "front"][place % 3];
                let line = place / 3 + 1;
                write!(f, "Move number {number} to the {depth} of line {line}")
            }
            Self::Tick(kind, row) => write!(f, "Tick or untick {kind} {row}"),
            Self::TickAll => write!(f, "Tick all"),
            Self::Assign(person, post) => write!(f, "Give person {person} post {post}"),
            Self::Relieve(post) => write!(f, "Clear post {post}"),
            Self::Install(module) => write!(f, "Add module {module}"),
            Self::Fit(at, [x, y]) => write!(f, "Put module number {} at {x}, {y}", at + 1),
            Self::Remove(at) => write!(f, "Remove module number {}", at + 1),
            Self::Equip(slot, weapon) => write!(f, "Put weapon {weapon} into slot {}", slot + 1),
            Self::Unequip(slot) => write!(f, "Empty slot {}", slot + 1),
            Self::Board(fighter) => write!(f, "Take a fighter {fighter} on board"),
            Self::Muster(count) => write!(f, "Have {count} fighters"),
            Self::Clear => write!(f, "Clear"),
            Self::Back => write!(f, "Back"),
            Self::RunGroup(group) => write!(f, "Run group {group:#x}"),
        }
    }
}

/// What the game needs in order to continue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    /// Nothing. The next segment runs by itself.
    Nothing,
    /// One of the player's choices. There are none in scenes that do not work yet.
    Choice(Vec<Choice>),
    /// Nothing can continue it, because the script made an error.
    Fault(ScriptFault),
}

/// What happened when the game advanced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// The segment that ran, if any.
    pub step: Option<Step>,
    /// The player's choice in it, if one was made.
    pub choice: Option<Choice>,
    /// Whether a scene was entered, even if it is the same one again.
    pub entered: bool,
}

impl From<Choice> for Event {
    /// Describes a choice that runs no segment and enters no scene.
    fn from(choice: Choice) -> Self {
        Self {
            step: None,
            choice: Some(choice),
            entered: false,
        }
    }
}

/// What a scene does with the route its script asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Exit {
    Follow,
    Ignore,
    /// The route is no scene, but says what happens on a voyage.
    Travel,
    /// The scene follows it if there is one, and otherwise goes to the ground.
    Descend,
    /// The scene follows it if there is one, and otherwise goes up to the station.
    Ascend,
    /// The scene leaves the space port.
    CastOff,
    /// The scene goes on to another one after the script.
    Enter(Scene),
    /// The scene looks at the player's ships from this one on, before it opens or goes on.
    Inspect(usize, usize),
    /// The scene follows it if there is one, and otherwise goes to the space port.
    Return,
}

impl Exit {
    /// Tells whether the scene goes where the route leads, if that is another scene.
    const fn follows(self) -> bool {
        matches!(
            self,
            Self::Follow | Self::Descend | Self::Ascend | Self::Return
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Activity {
    Script(Exit),
    Waiting,
    Fault(ScriptFault),
}

/// The scenes whose main loop runs, with their state.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names are those of the scenes")]
pub enum SceneState {
    /// The main loop of the scene does not run.
    None,
    Logo(Box<Logo>),
    Movie(Box<Movie>),
    Dialogue(Box<Dialogue>),
    Map(Box<StarMap>),
    GateMap(Box<GateMap>),
    Voyage(Box<Voyage>),
    Port(Box<Port>),
    Saves(Box<SaveScreen>),
    Title(Box<Title>),
    TitleMenu(Box<TitleMenu>),
    Config(Box<ConfigScreen>),
    Library(Box<Library>),
    ShipMenu(Box<ShipMenu>),
    Formation(Box<Formation>),
    Blueprints(Box<BlueprintShop>),
    CrewEditor(Box<CrewEditor>),
    ModuleEditor(Box<ModuleEditor>),
    WeaponEditor(Box<WeaponEditor>),
    FighterEditor(Box<FighterEditor>),
    Status(Box<StatusScreen>),
    Ranking(Box<Ranking>),
    Help(Box<HelpScreen>),
    Encounter(Box<Encounter>),
    Battle(Box<Battle>),
    Results(Box<Results>),
}

/// How the current scene ends once it has disappeared.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Departure {
    /// What ends it.
    event: Event,
    /// The scene that comes next, unless that is up to the script. If no script has run yet, the
    /// player's choice starts it.
    scene: Option<Scene>,
}

/// The whole state of a running game.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    /// State of the script engine.
    pub script: ScriptState,
    /// Everything else that scripts can change.
    pub world: World,
    /// The fade between scenes.
    pub curtain: Curtain,
    /// How the scene ends, once the curtain has closed.
    leaving: Option<Departure>,
    state: SceneState,
    scene: Scene,
    activity: Activity,
}

impl Game {
    /// Turns the console on, with a card for the saves. The game starts with the logos.
    ///
    /// The dice decide what the title screen shows.
    pub fn new(data: &GameData, card: Arc<Card>, dice: Dice) -> Self {
        Self::start_at(data, card, dice, Scene::Logo)
    }

    /// Starts the game at its title screen, as after a reset of the program.
    pub fn at_title(data: &GameData, card: Arc<Card>, dice: Dice) -> Self {
        Self::start_at(data, card, dice, Scene::Title)
    }

    fn start_at(data: &GameData, card: Arc<Card>, dice: Dice, scene: Scene) -> Self {
        let mut script = ScriptState::new(&data.script);
        let mut world = World::new(data, Arc::clone(&card), dice);
        card.load_progress(&mut script, &mut world);

        let mut game = Self {
            script,
            world,
            curtain: Curtain::default(),
            leaving: None,
            state: SceneState::None,
            scene,
            activity: Activity::Waiting,
        };
        game.enter(data, scene);
        game
    }

    /// Returns the current scene.
    pub const fn scene(&self) -> Scene {
        self.scene
    }

    /// Returns the state of the current scene.
    pub const fn scene_state(&self) -> &SceneState {
        &self.state
    }

    /// Returns the state of the dialogue scene, while in it.
    pub fn dialogue(&self) -> Option<&Dialogue> {
        match &self.state {
            SceneState::Dialogue(dialogue) => Some(dialogue),
            _ => None,
        }
    }

    /// Returns the state of the map of the galaxy, while in it.
    pub fn gate_map(&self) -> Option<&GateMap> {
        match &self.state {
            SceneState::GateMap(map) => Some(map),
            _ => None,
        }
    }

    /// Returns the state of the star map, while in it.
    pub fn map(&self) -> Option<&StarMap> {
        match &self.state {
            SceneState::Map(map) => Some(map),
            _ => None,
        }
    }

    /// Returns the state of the voyage, while on one.
    pub fn voyage(&self) -> Option<&Voyage> {
        match &self.state {
            SceneState::Voyage(voyage) => Some(voyage),
            _ => None,
        }
    }

    /// Returns the state of the space port, while at one.
    pub fn port(&self) -> Option<&Port> {
        match &self.state {
            SceneState::Port(port) => Some(port),
            _ => None,
        }
    }

    /// Returns the state of the list of saves, while in it.
    pub fn saves(&self) -> Option<&SaveScreen> {
        match &self.state {
            SceneState::Saves(saves) => Some(saves),
            _ => None,
        }
    }

    /// Returns the state of a logo, while one shows.
    pub fn logo(&self) -> Option<&Logo> {
        match &self.state {
            SceneState::Logo(logo) => Some(logo),
            _ => None,
        }
    }

    /// Returns the state of a film, while one plays.
    pub fn movie(&self) -> Option<&Movie> {
        match &self.state {
            SceneState::Movie(movie) => Some(movie),
            _ => None,
        }
    }

    /// Returns the state of the title screen, while in it.
    pub fn title(&self) -> Option<&Title> {
        match &self.state {
            SceneState::Title(title) => Some(title),
            _ => None,
        }
    }

    /// Returns the state of the screen before a battle, while in it.
    pub fn encounter(&self) -> Option<&Encounter> {
        match &self.state {
            SceneState::Encounter(encounter) => Some(encounter),
            _ => None,
        }
    }

    /// Returns the state of the battle, while in one.
    pub fn battle(&self) -> Option<&Battle> {
        match &self.state {
            SceneState::Battle(battle) => Some(battle),
            _ => None,
        }
    }

    /// Returns the state of the screen after a battle, if that is the current scene.
    pub fn results(&self) -> Option<&Results> {
        match &self.state {
            SceneState::Results(results) => Some(results),
            _ => None,
        }
    }

    /// Returns the state of the title menu, while in it.
    pub fn title_menu(&self) -> Option<&TitleMenu> {
        match &self.state {
            SceneState::TitleMenu(menu) => Some(menu),
            _ => None,
        }
    }

    /// Returns the state of the settings, while in them.
    pub fn config(&self) -> Option<&ConfigScreen> {
        match &self.state {
            SceneState::Config(config) => Some(config),
            _ => None,
        }
    }

    /// Returns the state of the overview of the player's progress, while in it.
    pub fn status(&self) -> Option<&StatusScreen> {
        match &self.state {
            SceneState::Status(status) => Some(status),
            _ => None,
        }
    }

    /// Returns the state of the ranking of fleets, while in it.
    pub fn ranking(&self) -> Option<&Ranking> {
        match &self.state {
            SceneState::Ranking(ranking) => Some(ranking),
            _ => None,
        }
    }

    /// Returns the state of the help, while in it.
    pub fn help(&self) -> Option<&HelpScreen> {
        match &self.state {
            SceneState::Help(help) => Some(help),
            _ => None,
        }
    }

    /// Returns the state of the database, while in it.
    pub fn library(&self) -> Option<&Library> {
        match &self.state {
            SceneState::Library(library) => Some(library),
            _ => None,
        }
    }

    /// Returns the state of the shop for blueprints, while in it.
    pub fn blueprint_shop(&self) -> Option<&BlueprintShop> {
        match &self.state {
            SceneState::Blueprints(shop) => Some(shop),
            _ => None,
        }
    }

    /// Returns the state of the screen for giving people posts, while in it.
    pub fn crew_editor(&self) -> Option<&CrewEditor> {
        match &self.state {
            SceneState::CrewEditor(editor) => Some(editor),
            _ => None,
        }
    }

    /// Returns the state of the screen for building modules into a ship, while in it.
    pub fn module_editor(&self) -> Option<&ModuleEditor> {
        match &self.state {
            SceneState::ModuleEditor(editor) => Some(editor),
            _ => None,
        }
    }

    /// Returns the state of the screen for changing the weapons of a ship, while in it.
    pub fn weapon_editor(&self) -> Option<&WeaponEditor> {
        match &self.state {
            SceneState::WeaponEditor(editor) => Some(editor),
            _ => None,
        }
    }

    /// Returns the state of the screen for changing the fighters of a ship, while in it.
    pub fn fighter_editor(&self) -> Option<&FighterEditor> {
        match &self.state {
            SceneState::FighterEditor(editor) => Some(editor),
            _ => None,
        }
    }

    /// Returns the state of the shipyard, while in it.
    pub fn ship_menu(&self) -> Option<&ShipMenu> {
        match &self.state {
            SceneState::ShipMenu(menu) => Some(menu),
            _ => None,
        }
    }

    /// Tells whether the player enters a name, so that they can type it.
    pub fn is_typing(&self) -> bool {
        self.ship_menu()
            .is_some_and(|menu| menu.page == DockPage::Naming)
    }

    /// Changes how much money the player has, also if they are in the middle of buying something.
    pub fn set_credits(&mut self, credits: i32) {
        purse::set_credits(&mut self.script, credits);

        match &mut self.state {
            SceneState::Port(port) => port.credits = credits,
            SceneState::ShipMenu(menu) => menu.credits = credits,
            SceneState::Blueprints(shop) => shop.credits = credits,
            _ => {}
        }
    }

    /// Returns the state of the screen for arranging the fleet, while in it.
    pub fn formation(&self) -> Option<&Formation> {
        match &self.state {
            SceneState::Formation(formation) => Some(formation),
            _ => None,
        }
    }

    /// Prepares the game to be written to a file, where little of the ROM should be.
    pub fn pack(&mut self, data: &GameData) {
        self.world.differ(data);
    }

    /// Prepares the game to go on after it was read from a file, with a card for the saves.
    pub fn unpack(&mut self, data: &GameData, card: Arc<Card>) {
        self.world.differ(data);
        if let SceneState::Saves(screen) = &mut self.state {
            screen.look_up(&card);
        }
        self.world.card = card;
    }

    /// Keeps a voyage or a battle where it is, while everything else goes on.
    pub fn hold(&mut self) {
        if let SceneState::Battle(battle) = &mut self.state {
            battle.is_held = true;
        }
        if let SceneState::Voyage(voyage) = &mut self.state {
            voyage.measure(&self.world, &self.script);
            voyage.heed(&self.script, Voyage::interval(&self.script));
            voyage.is_held = true;
        }
    }

    /// Tells whether the scene has a main loop, for which [`Self::pass`] has to be called.
    pub const fn is_live(&self) -> bool {
        !matches!(self.state, SceneState::None)
    }

    /// Tells whether nothing changes any more until the player does something.
    pub fn is_waiting(&self) -> bool {
        match &self.state {
            SceneState::None => true,
            SceneState::Dialogue(dialogue) => dialogue.is_waiting(),
            SceneState::Map(map) => map.is_still(),
            SceneState::GateMap(map) => map.is_still() && self.curtain.is_open(),
            SceneState::Voyage(voyage) => voyage.is_held && self.curtain.is_open(),
            SceneState::Port(port) => port.is_still(),
            SceneState::Saves(saves) => saves.is_still() && self.curtain.is_open(),
            SceneState::TitleMenu(menu) => menu.is_still() && self.curtain.is_open(),
            SceneState::ShipMenu(menu) => menu.is_still() && self.curtain.is_open(),
            SceneState::Formation(formation) => formation.is_still() && self.curtain.is_open(),
            SceneState::Blueprints(shop) => shop.is_still() && self.curtain.is_open(),
            SceneState::CrewEditor(editor) => editor.is_still() && self.curtain.is_open(),
            SceneState::ModuleEditor(editor) => editor.is_still() && self.curtain.is_open(),
            SceneState::WeaponEditor(editor) => editor.is_still() && self.curtain.is_open(),
            SceneState::FighterEditor(editor) => editor.is_still() && self.curtain.is_open(),
            SceneState::Battle(battle) => battle.is_still() && self.curtain.is_open(),
            SceneState::Logo(_)
            | SceneState::Movie(_)
            | SceneState::Title(_)
            | SceneState::Config(_)
            | SceneState::Library(_)
            | SceneState::Status(_)
            | SceneState::Encounter(_) => self.curtain.is_open(),
            SceneState::Ranking(ranking) => ranking.is_still() && self.curtain.is_open(),
            SceneState::Help(help) => help.is_still() && self.curtain.is_open(),
            SceneState::Results(results) => results.is_still() && self.curtain.is_open(),
        }
    }

    /// Tells whether the scene is over, and only has to disappear.
    pub const fn is_leaving(&self) -> bool {
        self.leaving.is_some()
    }

    /// Returns the segment that runs next, if a script is running.
    pub fn segment(&self) -> Option<usize> {
        matches!(self.activity, Activity::Script(_)).then_some(self.script.segment)
    }

    /// Returns what the game needs in order to continue.
    pub fn pending(&self, data: &GameData) -> Pending {
        match self.activity {
            Activity::Fault(fault) => Pending::Fault(fault),
            Activity::Waiting => Pending::Choice(self.scene_choices(data)),
            Activity::Script(_) => match self.question(data) {
                Some((_, replies)) => Pending::Choice((0..replies).map(Choice::Reply).collect()),
                None => Pending::Nothing,
            },
        }
    }

    /// Returns whether the script does the same again from here as from an earlier moment.
    pub fn repeats(&self, earlier: &Self) -> bool {
        self.script == earlier.script
            && self.scene == earlier.scene
            && self.activity == earlier.activity
            && self.world == earlier.world
    }

    /// Continues with a choice, or by itself if nothing is pending.
    ///
    /// Without a choice, a game that needs one stays as it is.
    pub fn advance(&mut self, data: &GameData, choice: Option<Choice>) -> Event {
        let nothing = Event {
            step: None,
            choice,
            entered: false,
        };

        match (choice, self.activity) {
            (Some(Choice::RunGroup(group)), _) => {
                self.start(data, group, Exit::Follow);
                Event {
                    entered: true,
                    ..nothing
                }
            }
            (Some(Choice::Reply(reply)), Activity::Script(exit)) => {
                self.run_segment(data, exit, Some(reply))
            }
            (None, Activity::Script(exit)) if self.question(data).is_none() => {
                self.run_segment(data, exit, None)
            }
            (Some(choice), Activity::Waiting) => Event {
                entered: self.choose(data, choice),
                ..nothing
            },
            _ => nothing,
        }
    }

    /// Lets the scene go through one pass of its main loop.
    ///
    /// Passes alternate between the two screens. Returns what happened, which is nothing
    /// for most passes. What leaves the scene ends when the scene has disappeared.
    pub fn pass(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_over = self.leaving.is_some() && self.curtain.is_closed();
        if self.is_live() {
            self.world.played.tick();
            self.world.clock = self.world.clock.wrapping_add(u32::from(!lower));
        }

        let mut events = self.finish_run(data);
        events.extend(match &self.state {
            SceneState::None => return events,
            SceneState::Dialogue(_) => self.pass_dialogue(data, input, lower),
            SceneState::Map(_) => self.pass_map(data, input, lower),
            SceneState::GateMap(_) => self.pass_gate_map(data, input, lower),
            SceneState::Voyage(_) => self.pass_voyage(data, input, lower),
            SceneState::Port(_) => self.pass_port(data, input, lower),
            SceneState::Saves(_) => self.pass_saves(data, input),
            SceneState::Logo(_) => self.pass_logo(input),
            SceneState::Movie(_) => self.pass_movie(data, input),
            SceneState::Title(_) => self.pass_title(input),
            SceneState::TitleMenu(_) => self.pass_title_menu(data, input, lower),
            SceneState::Config(_) => self.pass_config(data, input),
            SceneState::Library(_) => self.pass_library(data, input, lower),
            SceneState::Status(_) => self.pass_status(data, input),
            SceneState::Help(_) => self.pass_help(data, input, lower),
            SceneState::Ranking(_) => self.pass_ranking(data, input, lower),
            SceneState::ShipMenu(_) => self.pass_ship_menu(data, input, lower),
            SceneState::Formation(_) => self.pass_formation(data, input, lower),
            SceneState::Blueprints(_) => self.pass_blueprints(data, input, lower),
            SceneState::CrewEditor(_)
            | SceneState::ModuleEditor(_)
            | SceneState::WeaponEditor(_)
            | SceneState::FighterEditor(_) => self.pass_editor(data, input, lower),
            SceneState::Encounter(_) => self.pass_encounter(data, input, lower),
            SceneState::Battle(_) => self.pass_battle(data, input, lower),
            SceneState::Results(_) => self.pass_results(data, input),
        });

        // A choice that is only carried out now can lead to where the scene goes.
        while is_over && let Some(departure) = self.leaving.take() {
            events.extend(self.depart(data, departure));
        }
        events
    }

    /// Returns the screens that the last pass drew: 0 is the lower one, and 1 the upper.
    pub fn drawn(&self, lower: bool) -> &'static [usize] {
        match self.movie() {
            // The lower screen never changes during a film.
            Some(movie) if movie.passes <= 1 => &[0, 1],
            Some(_) => &[1],
            None if lower => &[0],
            None => &[1],
        }
    }

    fn pass_dialogue(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let SceneState::Dialogue(dialogue) = &mut self.state else {
            return Vec::new();
        };

        let is_leaving = self.leaving.is_some();
        let was_hidden = dialogue.hidden;
        if !is_leaving {
            if lower {
                dialogue.prepare();
            }
            dialogue.listen(input, &mut self.world.sounds);
        } else if lower {
            dialogue.disappear();
        }
        let mut result = Ok(Vec::new());

        if lower {
            let ship_name = self.world.ship_name().to_vec();
            let clock = self.world.clock;
            let mut host = WorldHost::new(data, &mut self.world);
            let mut engine = Engine {
                script: &data.script,
                state: &mut self.script,
                host: &mut host,
            };
            if !was_hidden && !is_leaving {
                result = dialogue.read(&mut engine, &data.font, &ship_name);
            }
            result = result.and_then(|steps| dialogue.present(&mut engine).map(|()| steps));
            dialogue.quake(clock);
        }
        let layer = usize::from(!lower);
        let repeats = self.world.shows_record;
        if let Some(cue) = dialogue.play(data, &mut self.world.dice, layer, repeats) {
            self.world.play_cue(&self.script, cue);
        }
        dialogue.change(usize::from(lower), self.script.parameters[0]);
        dialogue.load(data, &self.world.setting());

        if is_leaving {
            self.curtain.close();
        } else {
            if !dialogue.is_ready() {
                self.curtain.shut();
            }
            self.curtain.open();
        }

        // Only the first segment that ends can be the one with the choice.
        let ended = result.as_ref().is_ok_and(|steps| !steps.is_empty());
        let mut choice = dialogue
            .picked
            .take_if(|_| ended)
            .and_then(|picked| i16::try_from(picked).ok())
            .map(Choice::Reply);

        let steps = match result {
            Ok(steps) => steps,
            Err(fault) => {
                self.activity = Activity::Fault(fault);
                return Vec::new();
            }
        };

        let mut events = Vec::new();
        for step in steps {
            let event = Event {
                step: Some(step),
                choice: choice.take(),
                entered: false,
            };
            if leads_to_scene(step) {
                self.leave(event, None);
                break;
            }

            let entered = self.continue_after(data, step, Exit::Follow);
            events.push(Event { entered, ..event });
        }

        events
    }

    fn pass_map(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Map(map) = &mut self.state else {
            return Vec::new();
        };
        let world = &mut self.world;
        let parting = map.listen(data, world, input, is_open);
        let choice = match parting {
            Some(Parting::Launch) => {
                map.launch(&world.route, &mut self.script);
                Some(Choice::Launch)
            }
            Some(Parting::Return) => Some(Choice::Back),
            None => None,
        };
        let picked = if lower {
            map.chart(data, world, input.touch)
        } else {
            map.turn(data, world);
            None
        };

        let mut events = Vec::new();
        if let Some(row) = picked.and_then(|row| u16::try_from(row).ok()) {
            events.push(Event::from(Choice::Pick(row)));
        }
        match choice {
            Some(Choice::Launch) => {
                events.push(Event::from(Choice::Launch));
                self.start_own(data, LAUNCH_SCRIPT);
                events.extend(self.run_through(data));
            }
            Some(choice) => {
                let scene = self.leave_map(data);
                self.leave(Event::from(choice), scene);
            }
            None => {}
        }

        events
    }

    fn pass_gate_map(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::GateMap(map) = &mut self.state else {
            return Vec::new();
        };
        let wish = map.listen(data, &mut self.world, input, is_open);
        if !lower {
            map.present(data, &self.world);
        }

        match wish {
            Some(GateWish::Warp(row)) => {
                map.warp(data, &self.world, &mut self.script, row);
                let choice = u16::try_from(row).ok().map(Choice::Warp);
                let mut events: Vec<_> = choice.map(Event::from).into_iter().collect();

                self.start_own(data, WARP_SCRIPT);
                events.extend(self.run_through(data));
                self.world.sounds.reply(Reply::Decide);
                events
            }
            Some(GateWish::Return) => {
                let scene = self.leave_map(data);
                self.leave(Event::from(Choice::Back), scene);
                self.world.sounds.reply(Reply::Return);
                Vec::new()
            }
            None => Vec::new(),
        }
    }

    fn pass_voyage(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let events = self.travel(data);
        let SceneState::Voyage(voyage) = &mut self.state else {
            return events;
        };

        voyage.passes += 1;
        let is_over = self.leaving.is_some();
        let opens_map = voyage.listen(data, &mut self.world, input, is_open, is_over);
        if !lower {
            voyage.look(data, &mut self.world, &self.script);
        }
        if opens_map {
            Voyage::interrupt(&mut self.script);
            self.leave(Event::from(Choice::OpenMap), Some(Scene::Map3));
        }

        events
    }

    /// Lets the fleet cover the distance of a pass, and asks the script what is ahead if it is
    /// time for that.
    fn travel(&mut self, data: &GameData) -> Vec<Event> {
        let interval = Voyage::interval(&self.script);
        let is_over = self.leaving.is_some();
        let SceneState::Voyage(voyage) = &mut self.state else {
            return Vec::new();
        };
        if voyage.is_held || is_over {
            return Vec::new();
        }

        if !voyage.is_due(interval) {
            voyage.travel(1);
            return Vec::new();
        }

        let mut events = vec![Event::from(Choice::Travel)];
        self.start(data, TRAVEL_SCRIPT, Exit::Travel);
        events.extend(self.run_through(data));

        let is_over = self.leaving.is_some();
        if let SceneState::Voyage(voyage) = &mut self.state {
            voyage.heed(&self.script, interval);
            if voyage.is_hurrying && !is_over {
                voyage.travel(interval);
            }
        }
        events
    }

    fn pass_port(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Port(port) = &mut self.state else {
            return Vec::new();
        };

        let mut events = Vec::new();
        if port.part(self.world.card_delay) {
            events = self.run_through(data);
        }
        let SceneState::Port(port) = &mut self.state else {
            return events;
        };

        match port.pass(data, &self.world, input, is_open, lower) {
            Some(Wish::Depart) => {
                self.world.sounds.reply(Reply::Decide);
                events.push(Event::from(Choice::Depart));
                self.cast_off(data);
                events.extend(self.run_through(data));
            }
            Some(Wish::Select(item)) => {
                let event = Event::from(Choice::Select(item));
                let is_undecided = match item.result() {
                    port::Outcome::Descent(_) => true,
                    port::Outcome::Return => port.is_in_town(),
                    _ => false,
                };
                if !is_undecided {
                    self.world.sounds.reply(Reply::Press);
                }

                if let port::Outcome::Scene(scene) = item.result() {
                    self.world.errand = errand(item);
                    self.world.help.is_kept = false;
                    self.leave(event, Some(scene));
                } else {
                    events.push(event);
                    self.select(data, item);
                    events.extend(self.run_through(data));
                }
            }
            None => {}
        }

        events
    }

    fn pass_saves(&mut self, data: &GameData, input: Input) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Saves(saves) = &mut self.state else {
            return Vec::new();
        };
        let errand = saves.errand;
        let world = &mut self.world;
        let Some(wish) = saves.pass(data, input, is_open, world.card_delay, &mut world.sounds)
        else {
            return Vec::new();
        };

        match wish {
            SaveWish::Back if errand == Errand::LoadAtTitle => {
                self.leave(Event::from(Choice::Back), Some(Scene::TitleMenu));
                Vec::new()
            }
            SaveWish::Back => {
                self.return_to_port(data, errand);
                let mut events = vec![Event::from(Choice::Back)];
                events.extend(self.run_through(data));
                events
            }
            SaveWish::Save(slot) => {
                self.save(slot);
                self.return_to_port(data, errand);
                vec![Event::from(Choice::Save(slot))]
            }
            SaveWish::Load(slot) => {
                let is_readable = self.load(data, slot);
                if let SceneState::Saves(saves) = &mut self.state {
                    saves.report(is_readable);
                }
                if !is_readable {
                    return Vec::new();
                }

                let mut events = vec![Event::from(Choice::Load(slot))];
                // The player sees that a game is loaded, but not that a new one starts.
                if self.activity == Activity::Script(Exit::Follow) {
                    events.extend(self.run_through(data));
                }
                events
            }
            SaveWish::Finish => self.run_through(data),
        }
    }

    fn pass_logo(&mut self, input: Input) -> Vec<Event> {
        if self.leaving.is_some() {
            self.curtain.close();
            return Vec::new();
        }

        let is_open = self.curtain.is_open();
        self.curtain.open();
        if let SceneState::Logo(logo) = &mut self.state
            && is_open
            && let Some(choice) = logo.pass(input)
        {
            self.leave(Event::from(choice), None);
        }
        Vec::new()
    }

    /// Shows a film, which ends without fading away.
    fn pass_movie(&mut self, data: &GameData, input: Input) -> Vec<Event> {
        let SceneState::Movie(movie) = &mut self.state else {
            return Vec::new();
        };
        for _ in 0..movie.pass() {
            self.curtain.open();
        }
        let Some(choice) = movie.ending(input) else {
            return Vec::new();
        };

        let entered = self.choose(data, choice);
        vec![Event {
            entered,
            ..Event::from(choice)
        }]
    }

    fn pass_title(&mut self, input: Input) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Title(title) = &mut self.state else {
            return Vec::new();
        };
        match title.pass(input, is_open, &mut self.world.dice, &self.script) {
            Some(Choice::Start) => {
                self.world.sounds.reply(Reply::Decide);
                self.leave(Event::from(Choice::Start), Some(Scene::TitleMenu));
            }
            Some(choice) => self.leave(Event::from(choice), None),
            None => {}
        }
        Vec::new()
    }

    fn pass_title_menu(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::TitleMenu(menu) = &mut self.state else {
            return Vec::new();
        };
        let Some(choice) = menu.pass(data, input, is_open, lower, &mut self.world.sounds) else {
            return Vec::new();
        };

        if let Some(scene) = self.scene_after_menu(choice) {
            self.leave(Event::from(choice), Some(scene));
            return Vec::new();
        }
        self.choose(data, choice);
        let mut events = vec![Event::from(choice)];
        events.extend(self.run_through(data));
        events
    }

    fn pass_config(&mut self, data: &GameData, input: Input) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Config(config) = &mut self.state else {
            return Vec::new();
        };
        let Some(choice) = config.pass(data, input, is_open) else {
            return Vec::new();
        };

        self.world.sounds.reply(match choice {
            Choice::Back => Reply::Return,
            Choice::Done => Reply::Decide,
            _ => Reply::Choose,
        });
        self.settle(choice);
        if matches!(choice, Choice::Set(_) | Choice::Defaults) {
            return vec![Event::from(choice)];
        }
        self.world.port_view = SYSTEM_PANEL;
        self.leave(Event::from(choice), Some(Scene::Spaceport));
        Vec::new()
    }

    fn pass_status(&mut self, data: &GameData, input: Input) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Status(status) = &mut self.state else {
            return Vec::new();
        };
        let Some(choice) = status.pass(data, input, is_open) else {
            return Vec::new();
        };

        self.world.sounds.reply(Reply::Decide);
        if let Some((scene, view)) = scene_after(self.scene) {
            self.prepare(scene, view);
            self.leave(Event::from(choice), Some(scene));
        }
        Vec::new()
    }

    fn pass_ranking(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Ranking(ranking) = &mut self.state else {
            return Vec::new();
        };
        let (choice, reply) = ranking.pass(data, input, is_open, lower);
        if let Some(reply) = reply {
            self.world.sounds.reply(reply);
        }
        let Some(choice) = choice else {
            return Vec::new();
        };

        let mut events = vec![Event::from(choice)];
        self.start_own(data, RANKED_SCRIPT);
        events.extend(self.run_through(data));
        events
    }

    fn pass_help(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Help(help) = &mut self.state else {
            return Vec::new();
        };
        let (choice, reply) = help.pass(data, &self.script, input, is_open, lower);
        if let Some(reply) = reply {
            self.world.sounds.reply(reply);
        }

        match choice {
            Some(Choice::Explain(article)) => {
                self.leave_help(data, article);
                self.leave(Event::from(Choice::Explain(article)), Some(Scene::Text));
                Vec::new()
            }
            Some(choice) => {
                let mut events = vec![Event::from(choice)];
                self.start_own(data, HELPED_SCRIPT);
                events.extend(self.run_through(data));
                events
            }
            None => Vec::new(),
        }
    }

    fn pass_library(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Library(library) = &mut self.state else {
            return Vec::new();
        };
        let Some(wish) = library.pass(data, input, is_open, lower, &mut self.world.sounds) else {
            return Vec::new();
        };

        let choice = match wish {
            LibraryWish::Back => Choice::Back,
            LibraryWish::Read => {
                let record = library.records.get(library.selected);
                let row = record.and_then(|record| u16::try_from(record.row).ok());
                Choice::Read(row.unwrap_or_default())
            }
        };
        let scene = self.leave_library(data, wish);
        self.leave(Event::from(choice), Some(scene));
        Vec::new()
    }

    fn pass_ship_menu(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let mut events = Vec::new();
        if let SceneState::ShipMenu(menu) = &mut self.state
            && let Some(wish) =
                menu.advance(data, &mut self.world, &mut self.script, input, is_open)
        {
            events.extend(self.grant(data, wish));
        }
        if let SceneState::ShipMenu(menu) = &mut self.state
            && let Some(wish) = menu.present(data, &mut self.world, input, is_open, lower)
        {
            events.extend(self.grant(data, wish));
        }

        events
    }

    /// Does what the shipyard cannot do by itself.
    fn grant(&mut self, data: &GameData, wish: DockWish) -> Vec<Event> {
        let mut events = Vec::new();

        match wish {
            DockWish::Back => {
                events.push(Event::from(Choice::Back));
                self.start_own(data, UNDOCKING_SCRIPT);
            }
            DockWish::Finish => {
                self.world.dock.page = DockPage::Fleet;
                self.leave(Event::from(Choice::Done), Some(Scene::ShipMenu));
            }
            DockWish::Edit(part) => {
                self.world.dock.page = DockPage::Refit;
                self.leave(Event::from(Choice::Edit(part)), Some(editor(part)));
            }
            DockWish::Welcome(record) => {
                if let Some(menu) = self.ship_menu() {
                    events.push(Event::from(Choice::Name(menu.naming.name)));
                }
                self.inspect_ships(data, record..record + 1);
            }
            DockWish::Restore => {
                events.push(Event::from(Choice::Back));
                self.inspect_ships(data, 0..SHIP_COUNT);
            }
            DockWish::Note(choice) => events.push(Event::from(choice)),
        }

        events.extend(self.run_through(data));
        events
    }

    fn pass_formation(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Formation(formation) = &mut self.state else {
            return Vec::new();
        };
        let world = &mut self.world;
        let choice = formation.pass(data, world, &self.script, input, is_open, lower);
        let Some(choice) = choice else {
            return Vec::new();
        };

        let mut events = vec![Event::from(choice)];
        if matches!(choice, Choice::Done | Choice::Back) {
            self.start_own(data, REGROUPED_SCRIPT);
        }
        events.extend(self.run_through(data));
        events
    }

    fn pass_editor(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let world = &mut self.world;
        let choice = match &mut self.state {
            SceneState::CrewEditor(editor) => editor.pass(data, world, input, is_open, lower),
            SceneState::ModuleEditor(editor) => {
                editor.pass(data, world, &self.script, input, is_open, lower)
            }
            SceneState::WeaponEditor(editor) => {
                editor.pass(data, world, &self.script, input, is_open, lower)
            }
            SceneState::FighterEditor(editor) => {
                editor.pass(data, world, &self.script, input, is_open, lower)
            }
            _ => None,
        };
        let Some(choice) = choice else {
            return Vec::new();
        };

        let event = Event::from(choice);
        let next =
            scene_after(self.scene).filter(|_| matches!(choice, Choice::Done | Choice::Back));
        let Some((scene, view)) = next else {
            return vec![event];
        };
        self.prepare(scene, view);
        self.leave(event, Some(scene));
        Vec::new()
    }

    fn pass_blueprints(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Blueprints(shop) = &mut self.state else {
            return Vec::new();
        };
        let Some(choice) = shop.pass(data, input, is_open, lower, &mut self.world.sounds) else {
            return Vec::new();
        };

        if matches!(choice, Choice::Done | Choice::Back) {
            self.leave(Event::from(choice), None);
            return Vec::new();
        }
        vec![Event::from(choice)]
    }

    fn pass_encounter(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Encounter(encounter) = &mut self.state else {
            return Vec::new();
        };
        let Some(choice) = encounter.pass(data, input, is_open, lower, &mut self.world.dice) else {
            return Vec::new();
        };

        let mut events = Vec::new();
        if choice == Choice::Escape {
            events.push(Event::from(choice));
            self.start_own(data, ESCAPE_SCRIPT);
            events.extend(self.run_through(data));
        } else {
            self.leave(Event::from(choice), Some(Scene::Game));
        }
        self.world.sounds.reply(Reply::Decide);
        self.world.sounds.stop_recording(&self.script);

        events
    }

    fn pass_results(&mut self, data: &GameData, input: Input) -> Vec<Event> {
        let is_open = self.curtain.is_open() && self.leaving.is_none();
        if self.leaving.is_some() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }

        let SceneState::Results(results) = &mut self.state else {
            return Vec::new();
        };
        if !results.pass(data, &mut self.world, input, is_open) {
            return Vec::new();
        }

        if results.outcome == Outcome::Defeat {
            self.world
                .sounds
                .stop_music(&mut self.script, GAME_OVER_FADE);
            self.leave(Event::from(Choice::Accept), Some(Scene::Title));
            return Vec::new();
        }

        self.world.port_view = 0;
        self.start_own(data, HOMEWARD_SCRIPT);
        let mut events = vec![Event::from(Choice::Accept)];
        events.extend(self.run_through(data));
        events
    }

    fn pass_battle(&mut self, data: &GameData, input: Input, lower: bool) -> Vec<Event> {
        let is_leaving = self.leaving.is_some();
        let is_open = self.curtain.is_open() && !is_leaving;
        let SceneState::Battle(battle) = &mut self.state else {
            return Vec::new();
        };

        let orders = (!lower && !battle.is_held).then(|| battle.take_orders());
        let mut events: Vec<_> = orders
            .filter(|_| !is_leaving)
            .map(Choice::Fight)
            .map(Event::from)
            .into_iter()
            .collect();
        self.fight(data, orders);

        let curtain = self.curtain;
        let SceneState::Battle(battle) = &mut self.state else {
            return events;
        };
        battle.listen(data, &mut self.world, &self.script, input, is_open);
        battle.follow(data, &mut self.world, &self.script, input, lower);
        if !is_leaving && !battle.is_held && battle.is_over(curtain) {
            events.push(Event::from(Choice::LeaveBattle));
            self.start_own(data, AFTERMATH_SCRIPT);
            events.extend(self.run_through(data));
        }

        events
    }

    /// Lets a battle go through a pass, in which orders are carried out if there are any.
    fn fight(&mut self, data: &GameData, orders: Option<Orders>) {
        let SceneState::Battle(battle) = &mut self.state else {
            return;
        };

        let result = battle.pass(
            data,
            &mut self.world,
            &mut self.script,
            self.curtain,
            orders,
        );
        if self.leaving.is_some() || battle.is_disappearing() {
            self.curtain.close();
        } else {
            self.curtain.open();
        }
        if let Err(fault) = result {
            self.activity = Activity::Fault(fault);
        }
    }

    /// Prepares to leave the help for an article, after which the player comes back.
    fn leave_help(&mut self, data: &GameData, article: Article) {
        if let SceneState::Help(help) = &mut self.state {
            help.turn_to(article);
            self.world.help = help.place();
        }

        let (group, offset) = article.script();
        let start = data.script.group_start(group);
        self.world.next_segment = start.map(|start| start + offset);
    }

    /// Prepares to leave the database, and returns the scene that comes next.
    fn leave_library(&mut self, data: &GameData, wish: LibraryWish) -> Scene {
        let category = self.world.category;
        let bookmark = &mut self.world.bookmarks[category as usize];
        if wish == LibraryWish::Back {
            self.world.sounds.stop_music(&mut self.script, 0);
            *bookmark = Bookmark::default();
            self.world.opens_database = true;
            self.world.shows_record = false;
            return Scene::TitleMenu;
        }

        if let SceneState::Library(library) = &self.state {
            *bookmark = library.bookmark();
            let record = library.records.get(library.selected);
            self.world.next_segment = record
                .and_then(|record| library::text(category, record.row))
                .and_then(|(group, offset)| Some(data.script.group_start(group)? + offset));
        }
        self.world.shows_record = true;
        Scene::Text
    }

    /// Carries out a choice in the settings, about the crew, or about a ship, except for leaving the scene.
    fn settle(&mut self, choice: Choice) {
        match (&mut self.state, choice) {
            (SceneState::Config(config), Choice::Set(option)) => config.set(option),
            (SceneState::Config(config), Choice::Defaults) => config.restore(),
            (SceneState::Config(config), Choice::Done) => config.apply(&mut self.script),
            (SceneState::CrewEditor(editor), Choice::Done) => editor.accept(),
            (SceneState::ModuleEditor(editor), Choice::Done) => editor.accept(),
            (SceneState::WeaponEditor(editor), Choice::Done) => editor.accept(),
            (SceneState::FighterEditor(editor), Choice::Done) => editor.accept(),
            _ => {}
        }
    }

    /// Returns the scene that comes after a logo, a film, or a title screen that nobody touches.
    fn scene_after_show(&mut self) -> Scene {
        let (reel, emblem) = (self.world.reel, self.world.emblem);

        match self.scene {
            Scene::Logo => self.world.reel = Reel::PlatinumGames,
            Scene::Movie if reel == Reel::PlatinumGames => self.world.reel = Reel::NudeMaker,
            Scene::Movie if reel == Reel::NudeMaker => {
                self.world.emblem = Emblem::Mobiclip;
                return Scene::Logo2;
            }
            Scene::Movie if reel == Reel::Ending => return Scene::Text,
            Scene::Movie => return Scene::Title,
            Scene::Logo2 if let Some(next) = emblem.next() => {
                self.world.emblem = next;
                return Scene::Logo2;
            }
            _ => self.world.reel = Reel::Opening,
        }

        Scene::Movie
    }

    /// Returns the scene to which a choice in the title menu leads, unless a script decides that.
    fn scene_after_menu(&mut self, choice: Choice) -> Option<Scene> {
        match choice {
            Choice::LoadGame => {
                self.world.errand = Errand::LoadAtTitle;
                Some(Scene::Save)
            }
            Choice::Browse(category) => {
                self.world.category = category;
                Some(Scene::Library)
            }
            Choice::Back => Some(Scene::Title),
            _ => None,
        }
    }

    /// Finishes a script that the scene itself would have run without a pause.
    fn finish_run(&mut self, data: &GameData) -> Vec<Event> {
        let is_departing = self.port().is_some_and(Port::is_departing)
            || self.saves().is_some_and(SaveScreen::is_busy);
        let runs_scripts = matches!(self.state, SceneState::Dialogue(_));
        if runs_scripts || is_departing || self.leaving.is_some() || !self.curtain.is_open() {
            return Vec::new();
        }

        self.run_through(data)
    }

    /// Runs a script until it leaves the scene or ends, and returns the segments before that.
    fn run_through(&mut self, data: &GameData) -> Vec<Event> {
        let mut events = Vec::new();

        while let Activity::Script(exit) = self.activity
            && let Some(step) = self.run_commands(data, None)
        {
            let event = Event {
                step: Some(step),
                choice: None,
                entered: false,
            };
            let scene = match exit {
                Exit::Enter(scene) if !matches!(step.next, Next::Segment(_)) => Some(scene),
                Exit::Return if ends_here(step) => Some(Scene::Spaceport),
                _ => meeting(step, exit),
            };
            if scene.is_some() || exit.follows() && leads_to_scene(step) {
                self.leave(event, scene);
                break;
            }

            let entered = self.continue_after(data, step, exit);
            events.push(Event { entered, ..event });
            if events.len() >= ScriptFault::LONGEST_RUN {
                let segment = self.script.segment;
                self.activity = Activity::Fault(ScriptFault::Endless(segment));
                break;
            }
            if self.port().is_some_and(Port::is_departing) && exit == Exit::CastOff {
                break;
            }
        }

        events
    }

    /// Starts to leave the scene, for another one or for the one that the script asks for.
    fn leave(&mut self, event: Event, scene: Option<Scene>) {
        self.leaving = Some(Departure { event, scene });
        self.curtain.close();
    }

    /// Goes on to what comes after the scene, now that it has disappeared.
    fn depart(&mut self, data: &GameData, Departure { event, scene }: Departure) -> Vec<Event> {
        let entered = match (scene, event.step, event.choice) {
            (Some(scene), ..) => self.change(data, scene),
            (None, Some(step), _) => self.continue_after(data, step, Exit::Follow),
            (None, None, Some(choice)) => self.choose(data, choice),
            (None, None, None) => false,
        };

        let mut events = vec![Event { entered, ..event }];
        if scene.is_none() && event.step.is_none() {
            events.extend(self.run_through(data));
        }
        events
    }

    /// Goes back from one of the maps, and returns the scene that comes next.
    fn leave_map(&mut self, data: &GameData) -> Option<Scene> {
        match &self.state {
            SceneState::Map(map) => Some(map.leave(data, &mut self.world, &mut self.script)),
            SceneState::GateMap(map) => Some(map.leave(data, &self.world, &mut self.script)),
            _ => None,
        }
    }

    /// Counts the choices in the dialogue of the current segment, if it has any.
    fn question(&self, data: &GameData) -> Option<(Operand, i16)> {
        let segment = data.script.segments().get(self.script.segment)?;
        let parts = TextPart::parse(data.script.source(segment));
        let (start, result) = parts.iter().enumerate().find_map(|(at, part)| match part {
            TextPart::ChoiceStart { result, .. } => Some((at, *result)),
            _ => None,
        })?;
        let count = parts[start..]
            .iter()
            .take_while(|part| !matches!(part, TextPart::PageEnd | TextPart::ChunkEnd))
            .filter(|part| **part == TextPart::ChoiceEnd)
            .count();

        Some((result, i16::try_from(count).ok()?))
    }

    fn run_segment(&mut self, data: &GameData, exit: Exit, reply: Option<i16>) -> Event {
        let step = self.run_commands(data, reply);

        Event {
            step,
            choice: reply.map(Choice::Reply),
            entered: step.is_some_and(|step| self.continue_after(data, step, exit)),
        }
    }

    /// Runs the commands of the current segment, unless they are faulty.
    fn run_commands(&mut self, data: &GameData, reply: Option<i16>) -> Option<Step> {
        let ship_name = self.world.ship_name().to_vec();
        let result = self.question(data).map(|(result, _)| result);
        let mut host = WorldHost::new(data, &mut self.world);
        let mut engine = Engine {
            script: &data.script,
            state: &mut self.script,
            host: &mut host,
        };

        let step = match &mut self.state {
            SceneState::Dialogue(dialogue) => {
                let reply = reply.map(i32::from);
                let step = dialogue.finish_segment(&mut engine, &data.font, &ship_name, reply);
                dialogue.load(data, &self.world.setting());
                if dialogue.is_ready() {
                    self.curtain.clear();
                }
                step
            }
            // A script that was started by hand can ask something in any scene.
            _ => engine
                .run_commands()
                .and_then(|()| match (result, reply) {
                    (Some(result), Some(reply)) => engine.write(result, reply.into()),
                    _ => Ok(()),
                })
                .and_then(|()| engine.choose_next()),
        };

        step.map_err(|fault| self.activity = Activity::Fault(fault))
            .ok()
    }

    /// Does what the script asks for after a segment, and returns whether a scene was entered.
    fn continue_after(&mut self, data: &GameData, step: Step, exit: Exit) -> bool {
        match (step.next, exit) {
            (Next::Segment(_), _) => false,
            (Next::Scene { route, .. }, Exit::Follow) => self.follow(data, route),
            (Next::Scene { route, .. }, Exit::Travel) => self.meet(data, step, route),
            (Next::Scene { route, .. }, Exit::Descend | Exit::Ascend) if leads_to_scene(step) => {
                self.follow(data, route)
            }
            (_, Exit::Enter(scene)) => self.change(data, scene),
            (_, Exit::Inspect(first, end)) => {
                self.inspect_ships(data, first..end);
                false
            }
            (Next::Scene { route, .. }, Exit::Return) if !ends_here(step) => {
                self.follow(data, route)
            }
            (_, Exit::Return) => self.change(data, Scene::Spaceport),
            (_, Exit::CastOff) => {
                let saves = self.script.variables[MAY_SAVE].value == 1;
                if saves {
                    self.save(AUTOMATIC_SLOT);
                }
                self.world.has_departed = true;
                if let SceneState::Port(port) = &mut self.state {
                    port.cast_off(saves);
                }
                self.start_own(data, DEPARTURE_SCRIPT)
            }
            (_, Exit::Descend | Exit::Ascend) => {
                self.activity = Activity::Waiting;
                self.world.sounds.reply(Reply::Press);
                if let SceneState::Port(port) = &mut self.state {
                    if exit == Exit::Descend {
                        port.descend();
                    } else {
                        port.ascend();
                    }
                }
                false
            }
            (Next::Scene { .. }, Exit::Ignore) | (Next::Stop, _) => self.finish_script(data),
        }
    }

    /// Deals with what the travel script found, and returns whether that is in another scene.
    fn meet(&mut self, data: &GameData, step: Step, route: u16) -> bool {
        if let Some(scene) = meeting(step, Exit::Travel) {
            self.enter(data, scene);
            return true;
        }

        let has_arrived = Incident::from_route(route) == Some(Incident::Arrival);
        if has_arrived && !Voyage::pass_place(&mut self.world, &mut self.script) {
            return self.start_own(data, ARRIVAL_SCRIPT);
        }

        self.finish_script(data)
    }

    /// Goes where a script route leads. Every change of scene by a script passes here.
    fn follow(&mut self, data: &GameData, route: u16) -> bool {
        match Destination::from_route(route) {
            Some(Destination::Scene(scene, view)) => {
                if scene == Scene::Movie {
                    self.world.reel = Reel::Ending;
                }
                if let Some(view) = view {
                    self.prepare(scene, view);
                }
                self.world.errand = Errand::Save;
                return self.change(data, scene);
            }
            Some(Destination::Reset) => self.reset(data),
            None => {
                self.activity = Activity::Waiting;
                return false;
            }
        }

        true
    }

    /// Chooses the view with which a scene opens that has several.
    fn prepare(&mut self, scene: Scene, view: u8) {
        match scene {
            Scene::Spaceport => self.world.port_view = view,
            Scene::Library => {
                let category = Category::from_number(view);
                self.world.category = category.unwrap_or(self.world.category);
            }
            Scene::ShipMenu => self.world.dock.page = DockPage::from_number(view),
            Scene::Plan => self.world.blueprints = BlueprintKind::from_number(view),
            Scene::Help => self.world.help.is_kept = view == 1,
            _ => {}
        }
    }

    /// Starts the whole program again. Only the card stays as it is.
    fn reset(&mut self, data: &GameData) {
        let has_more_slots = self.world.has_more_slots;
        *self = Self::at_title(data, Arc::clone(&self.world.card), self.world.dice);
        self.world.has_more_slots = has_more_slots;
        self.world.sounds.begin_in_silence();
    }

    /// Saves the game in a slot.
    fn save(&mut self, slot: usize) {
        let mut card = Card::clone(&self.world.card);
        card.save(slot, &mut self.script, &self.world);
        self.world.card = Arc::new(card);
    }

    /// Loads the game from a slot, and starts the script for that, unless the slot is damaged.
    fn load(&mut self, data: &GameData, slot: usize) -> bool {
        let card = Arc::clone(&self.world.card);
        if !card.is_intact(slot) {
            return false;
        }

        let loaded = card.load(slot, &mut self.script, &mut self.world);
        card.load_progress(&mut self.script, &mut self.world);
        self.world.sounds.restart_music(&mut self.script);

        match loaded {
            Loaded::Game => self.return_to_port(data, Errand::Load),
            Loaded::Legacy => self.start(data, NEW_GAME_SCRIPT, Exit::Follow),
        }
        true
    }

    /// Starts the script that decides where the player goes from the list of saves.
    fn return_to_port(&mut self, data: &GameData, errand: Errand) {
        self.world.port_view = SYSTEM_PANEL;
        let group = match errand {
            Errand::Save => SAVED_SCRIPT,
            Errand::Load | Errand::LoadAtTitle => LOADED_SCRIPT,
        };
        self.start(data, group, Exit::Return);
    }

    /// Lets a script work out the values of some of the player's ships, and then opens the scene
    /// or goes on with it.
    fn inspect_ships(&mut self, data: &GameData, records: Range<usize>) {
        const FROM: usize = 37;
        const TO: usize = 35;

        for record in records.clone() {
            if let Some(row) = self.world.muster_ship(data, record, Muster::Inspection) {
                self.script.set(FROM, row);
                self.script.set(TO, row);
                self.start(
                    data,
                    INSPECTION_SCRIPT,
                    Exit::Inspect(record + 1, records.end),
                );
                return;
            }
        }

        self.activity = Activity::Waiting;
        if self.is_live() {
            return;
        }

        self.curtain.open();
        self.state = match self.scene {
            Scene::ShipMenu => {
                let menu = ShipMenu::open(data, &mut self.world, &self.script);
                SceneState::ShipMenu(Box::new(menu))
            }
            Scene::Formation => {
                let formation = Formation::open(data, &mut self.world, &self.script);
                SceneState::Formation(Box::new(formation))
            }
            _ => {
                let is_finished = self.script.variables[IS_FINISHED].value == 1;
                let saves = SaveScreen::open(&self.world, is_finished);
                SceneState::Saves(Box::new(saves))
            }
        };
    }

    /// Tells whether the screen after a battle says that the game is over.
    fn has_lost(&self) -> bool {
        self.results()
            .is_some_and(|results| results.outcome == Outcome::Defeat)
    }

    /// Leaves the current scene for another, and returns whether that has already been entered.
    fn change(&mut self, data: &GameData, scene: Scene) -> bool {
        const SERVICES: usize = 1760;
        const IS_CHANGED: usize = 927;
        /// The value of the highest bits of the services at every ordinary place.
        const ORDINARY: i32 = 1;

        // A finished game that has been saved is over, and so is one that was lost.
        let is_finished = self.script.variables[IS_FINISHED].value == 1;
        let is_saved = self
            .saves()
            .is_some_and(|saves| saves.errand == Errand::Save);
        if is_finished && is_saved || scene == Scene::Title && self.has_lost() {
            self.reset(data);
            return true;
        }

        let is_changed = self.script.variables[IS_CHANGED].value == 1;
        let musters = match self.state {
            SceneState::Dialogue(_) => is_changed,
            SceneState::Port(_) => {
                let here = self.script.variables[HERE].value.into();
                let services = self.world.cell(data, Table::MapS, here, SERVICES);
                is_changed || services >> 14 == ORDINARY
            }
            _ => false,
        };

        if musters {
            self.script.variables[IS_CHANGED].value = 0;
            self.world.muster(data);
            self.state = SceneState::None;
            self.start(data, MUSTER_SCRIPT, Exit::Enter(scene));
            return false;
        }

        self.enter(data, scene);
        true
    }

    /// Enters a scene, which starts with its opening script if it has one.
    pub fn enter(&mut self, data: &GameData, scene: Scene) {
        if self.title().is_some() {
            self.world.sounds.stop_recording(&self.script);
            self.world.sounds.stop_music(&mut self.script, 0);
        }
        if self.movie().is_some() {
            self.world.sounds.stop_film();
        }
        if self.encounter().is_some() {
            self.world.sounds.stop_effect(HUM, HUM_FADE);
            self.world.sounds.stop_effect(FLYBY, 0);
        }
        if self.results().is_some() && !self.has_lost() {
            self.world.sounds.stop_effect(FLYBY, 0);
        }
        if let SceneState::ShipMenu(menu) = &self.state {
            menu.close(data, &mut self.world, &mut self.script);
        }
        if let SceneState::Formation(formation) = &self.state {
            formation.close(&mut self.world);
        }
        if let SceneState::CrewEditor(editor) = &self.state {
            editor.close(&mut self.world);
        }
        if let SceneState::ModuleEditor(editor) = &self.state {
            editor.close(&mut self.world);
        }
        if let SceneState::WeaponEditor(editor) = &self.state {
            editor.close(&mut self.world);
        }
        if let SceneState::FighterEditor(editor) = &self.state {
            editor.close(&mut self.world);
        }
        if let SceneState::Battle(battle) = &self.state {
            battle.quieten(&mut self.world, &mut self.script);
        }
        if !matches!(
            self.scene,
            Scene::Logo | Scene::Logo2 | Scene::Title | Scene::Movie
        ) {
            self.world.highlights = self.world.area.highlights;
        }

        self.scene = scene;
        self.leaving = None;
        self.curtain = Curtain::default();
        self.state = match scene {
            Scene::Text => SceneState::Dialogue(Box::default()),
            Scene::Map3 => {
                self.curtain.open();
                let map = StarMap::open(data, &mut self.world, &mut self.script);
                SceneState::Map(Box::new(map))
            }
            Scene::Map4 => {
                self.curtain.open();
                let map = GateMap::open(data, &self.world, &self.script);
                SceneState::GateMap(Box::new(map))
            }
            Scene::Navi => {
                self.curtain.open();
                let voyage = Voyage::open(data, &self.world, &self.script);
                SceneState::Voyage(Box::new(voyage))
            }
            Scene::Logo => {
                self.curtain.open();
                SceneState::Logo(Box::new(Logo::open(Emblem::Sega)))
            }
            Scene::Logo2 => {
                self.curtain.open();
                SceneState::Logo(Box::new(Logo::open(self.world.emblem)))
            }
            Scene::Movie => {
                self.world.sounds.stop_music(&mut self.script, 0);
                let movie = Movie::open(data, self.world.reel);
                if movie.has_sound {
                    self.world.sounds.play_film(self.world.reel);
                }
                SceneState::Movie(Box::new(movie))
            }
            Scene::Title => {
                self.curtain.open();
                let title = Title::open(data, &mut self.world, &self.script);
                self.play_title_music();
                SceneState::Title(Box::new(title))
            }
            Scene::TitleMenu => {
                self.curtain.open();
                let menu = TitleMenu::open(data, &mut self.world, &self.script);
                SceneState::TitleMenu(Box::new(menu))
            }
            Scene::Config => {
                self.curtain.open();
                SceneState::Config(Box::new(ConfigScreen::open(&self.script)))
            }
            Scene::Library => {
                const FADE_SPEED: i16 = 4;

                self.curtain.open();
                self.script.parameters[0] = FADE_SPEED;
                self.world
                    .sounds
                    .play_music(&mut self.script, LIBRARY_MUSIC);
                SceneState::Library(Box::new(Library::open(data, &self.world)))
            }
            Scene::Status => {
                self.curtain.open();
                let status = StatusScreen::open(data, &self.world, &self.script);
                SceneState::Status(Box::new(status))
            }
            Scene::Help => {
                const FADE_SPEED: i16 = 4;

                self.curtain.open();
                self.script.parameters[0] = FADE_SPEED;
                let help = HelpScreen::open(data, &self.world, &self.script);
                SceneState::Help(Box::new(help))
            }
            Scene::Plan => {
                self.curtain.open();
                let shop = BlueprintShop::open(data, &self.world, &self.script);
                SceneState::Blueprints(Box::new(shop))
            }
            Scene::CrewEdit => {
                self.curtain.open();
                SceneState::CrewEditor(Box::new(CrewEditor::open(data, &self.world)))
            }
            Scene::ShipEdit => {
                self.curtain.open();
                SceneState::ModuleEditor(Box::new(ModuleEditor::open(data, &self.world)))
            }
            Scene::WeaponEdit => {
                self.curtain.open();
                SceneState::WeaponEditor(Box::new(WeaponEditor::open(data, &self.world)))
            }
            Scene::FighterEdit => {
                self.curtain.open();
                let editor = FighterEditor::open(data, &self.world, &self.script);
                SceneState::FighterEditor(Box::new(editor))
            }
            Scene::Game => {
                self.curtain.open();
                let battle = Battle::open(data, &mut self.world, &mut self.script);
                SceneState::Battle(Box::new(battle))
            }
            _ => SceneState::None,
        };

        match scene {
            Scene::Text => {
                self.start(data, 0x1d7, Exit::Follow);
                if let Some(segment) = self.world.next_segment.take() {
                    self.script.segment = segment;
                }
            }
            Scene::Encounter => self.start(data, ENEMY_SCRIPT, Exit::Ignore),
            Scene::Result => self.start(data, REWARD_SCRIPT, Exit::Ignore),
            Scene::Spaceport => self.start(data, MOORING_SCRIPT, Exit::Ignore),
            Scene::Ranking => self.start(data, RIVALS_SCRIPT, Exit::Ignore),
            Scene::Save | Scene::ShipMenu | Scene::Formation => {
                self.inspect_ships(data, 0..SHIP_COUNT);
            }
            _ => self.activity = Activity::Waiting,
        }
    }

    /// Starts the music of the title, or a song once the game was finished in every way.
    fn play_title_music(&mut self) {
        const MUSIC: i32 = 15;
        const SONG: i32 = 119;

        let sounds = &mut self.world.sounds;
        if is_finished_twice(&self.script) {
            sounds.play_recording(&self.script, recording(SONG));
        } else {
            sounds.play_music(&mut self.script, MUSIC);
        }
    }

    /// Hands control back to the scene, and returns whether it left for another.
    fn finish_script(&mut self, data: &GameData) -> bool {
        self.activity = Activity::Waiting;

        if self.scene == Scene::Encounter && matches!(self.state, SceneState::None) {
            if self.script.variables[SKIP_ENCOUNTER].value == 1 {
                self.enter(data, Scene::Game);
                return true;
            }

            self.curtain.open();
            self.world.sounds.play_effect(HUM);
            let encounter = Encounter::open(data, &mut self.world, &self.script);
            self.state = SceneState::Encounter(Box::new(encounter));
        }

        if self.scene == Scene::Result && matches!(self.state, SceneState::None) {
            self.curtain.open();
            let results = Results::open(data, &mut self.world, &self.script);
            if results.outcome == Outcome::Victory {
                self.world.sounds.play_effect(TRIUMPH);
            }
            self.state = SceneState::Results(Box::new(results));
        }

        if self.scene == Scene::Ranking && matches!(self.state, SceneState::None) {
            self.curtain.open();
            let ranking = Ranking::open(data, &self.world, &mut self.script);
            self.state = SceneState::Ranking(Box::new(ranking));
        }

        if self.scene == Scene::Spaceport && matches!(self.state, SceneState::None) {
            self.curtain.open();
            let port = Port::open(data, &mut self.world, &self.script);
            self.state = SceneState::Port(Box::new(port));
        }

        false
    }

    fn scene_choices(&self, data: &GameData) -> Vec<Choice> {
        match self.scene {
            Scene::Title => vec![Choice::Start, Choice::Wait],
            Scene::Movie if !self.world.reel.can_be_skipped() => vec![Choice::Wait],
            Scene::Logo | Scene::Logo2 | Scene::Movie => vec![Choice::Skip, Choice::Wait],
            Scene::Encounter if can_escape(data, &self.world) => {
                vec![Choice::Battle, Choice::Escape]
            }
            Scene::Encounter => vec![Choice::Battle],
            Scene::Result => vec![Choice::Accept],
            _ => match &self.state {
                SceneState::Map(map) => map.choices(data, &self.world),
                SceneState::GateMap(map) => map.choices(),
                SceneState::Voyage(_) => vec![Choice::Travel, Choice::OpenMap],
                SceneState::Port(port) => {
                    let items = port.items().into_iter().map(Choice::Select);
                    let depart = self.world.has_flagship().then_some(Choice::Depart);
                    items.chain(depart).collect()
                }
                SceneState::Saves(saves) => {
                    let choice = match saves.errand {
                        Errand::Save => Choice::Save,
                        Errand::Load | Errand::LoadAtTitle => Choice::Load,
                    };
                    let card = &self.world.card;
                    let slots = saves
                        .order()
                        .filter(|slot| saves.is_open(*slot))
                        .filter(|slot| saves.errand == Errand::Save || card.is_intact(*slot));
                    let back = saves.can_leave().then_some(Choice::Back);
                    slots.map(choice).chain(back).collect()
                }
                SceneState::TitleMenu(menu) => menu.choices(),
                SceneState::Config(config) => config.choices(),
                SceneState::Battle(battle) if battle.is_over(self.curtain) => {
                    vec![Choice::LeaveBattle]
                }
                SceneState::Battle(battle) => {
                    let orders = battle.choices(&self.script).into_iter().map(Choice::Fight);
                    let outcomes = [Outcome::Victory, Outcome::Defeat, Outcome::Draw];
                    orders.chain(outcomes.map(Choice::EndBattle)).collect()
                }
                SceneState::Library(library) => library.choices(),
                SceneState::Ranking(_) => vec![Choice::Back],
                SceneState::Help(_) => HelpScreen::choices(data, &self.script),
                SceneState::ShipMenu(menu) => menu.choices(data, &self.world),
                SceneState::Formation(formation) => {
                    formation.choices(data, &self.world, &self.script)
                }
                SceneState::Blueprints(shop) => shop.choices(),
                SceneState::CrewEditor(editor) => editor.choices(&self.world),
                SceneState::ModuleEditor(editor) => editor.choices(data, &self.world, &self.script),
                SceneState::WeaponEditor(editor) => editor.choices(data, &self.world, &self.script),
                SceneState::FighterEditor(editor) => {
                    editor.choices(data, &self.world, &self.script)
                }
                _ if scene_after(self.scene).is_some() => vec![Choice::Back],
                _ => Vec::new(),
            },
        }
    }

    /// Carries out a choice, and returns whether it entered another scene.
    fn choose(&mut self, data: &GameData, choice: Choice) -> bool {
        match choice {
            Choice::Start => {
                self.world.sounds.reply(Reply::Decide);
                self.enter(data, Scene::TitleMenu);
            }
            Choice::Wait | Choice::Skip => {
                let scene = self.scene_after_show();
                self.enter(data, scene);
            }
            Choice::Battle => self.enter(data, Scene::Game),
            Choice::NewGame => return self.start_own(data, NEW_GAME_SCRIPT),
            Choice::ExtraMode => return self.start_own(data, EXTRA_MODE_SCRIPT),
            Choice::LoadGame | Choice::Browse(_) => {
                let Some(scene) = self.scene_after_menu(choice) else {
                    return false;
                };
                self.enter(data, scene);
            }
            Choice::Escape => return self.start_own(data, ESCAPE_SCRIPT),
            Choice::Accept if self.has_lost() => return self.change(data, Scene::Title),
            Choice::Accept => {
                self.world.port_view = 0;
                return self.start_own(data, HOMEWARD_SCRIPT);
            }
            Choice::Fight(orders) => {
                // A step takes a pass of each screen.
                self.fight(data, Some(orders));
                self.fight(data, None);
                return false;
            }
            Choice::LeaveBattle => return self.start_own(data, AFTERMATH_SCRIPT),
            Choice::EndBattle(outcome) => {
                if let SceneState::Battle(battle) = &mut self.state {
                    battle.finish(&mut self.script, outcome);
                }
                return self.start_own(data, AFTERMATH_SCRIPT);
            }
            Choice::Pick(row) => {
                if let SceneState::Map(map) = &mut self.state {
                    map.pick(&mut self.world.route, row.into());
                    map.measure(data, &mut self.world);
                }
                return false;
            }
            Choice::Launch => {
                if let SceneState::Map(map) = &mut self.state {
                    map.launch(&self.world.route, &mut self.script);
                }
                return self.start_own(data, LAUNCH_SCRIPT);
            }
            Choice::Warp(row) => {
                if let SceneState::GateMap(map) = &self.state {
                    map.warp(data, &self.world, &mut self.script, row.into());
                }
                return self.start_own(data, WARP_SCRIPT);
            }
            Choice::Travel => {
                if let SceneState::Voyage(voyage) = &mut self.state {
                    voyage.measure(&self.world, &self.script);
                }
                self.start(data, TRAVEL_SCRIPT, Exit::Travel);
                return false;
            }
            Choice::OpenMap => {
                Voyage::interrupt(&mut self.script);
                self.enter(data, Scene::Map3);
            }
            Choice::Select(item) => return self.select(data, item),
            Choice::Depart => return self.cast_off(data),
            Choice::Save(slot) => {
                self.save(slot);
                self.return_to_port(data, Errand::Save);
                return false;
            }
            Choice::Load(slot) => {
                self.load(data, slot);
                return false;
            }
            Choice::Set(_) | Choice::Defaults => {
                self.settle(choice);
                return false;
            }
            Choice::Explain(article) => {
                self.leave_help(data, article);
                self.enter(data, Scene::Text);
            }
            Choice::Back if self.help().is_some() => {
                return self.start_own(data, HELPED_SCRIPT);
            }
            Choice::Back if self.ranking().is_some() => {
                return self.start_own(data, RANKED_SCRIPT);
            }
            Choice::Back if self.title_menu().is_some() => self.enter(data, Scene::Title),
            Choice::Read(row) => {
                if let SceneState::Library(library) = &mut self.state {
                    library.select(row.into());
                }
                let scene = self.leave_library(data, LibraryWish::Read);
                self.enter(data, scene);
            }
            Choice::Back if self.library().is_some() => {
                let scene = self.leave_library(data, LibraryWish::Back);
                self.enter(data, scene);
            }
            Choice::Back if let Some(errand) = self.saves().map(|saves| saves.errand) => {
                if errand == Errand::LoadAtTitle {
                    self.enter(data, Scene::TitleMenu);
                    return true;
                }
                self.return_to_port(data, errand);
                return false;
            }
            Choice::Buy(_)
            | Choice::Name(_)
            | Choice::Sell(_)
            | Choice::Remodel(_)
            | Choice::Edit(_)
            | Choice::Clear
            | Choice::Done
            | Choice::Back
                if self.ship_menu().is_some() =>
            {
                return self.use_dock(data, choice);
            }
            Choice::Place(..) | Choice::Move(..) | Choice::Clear | Choice::Done | Choice::Back
                if self.formation().is_some() =>
            {
                return self.regroup(data, choice);
            }
            Choice::Tick(..) | Choice::TickAll | Choice::Clear | Choice::Done | Choice::Back
                if self.blueprint_shop().is_some() =>
            {
                return self.trade(data, choice);
            }
            Choice::Assign(..) | Choice::Relieve(_) | Choice::Clear
                if self.crew_editor().is_some() =>
            {
                self.change_crew(choice);
                return false;
            }
            Choice::Install(_) | Choice::Fit(..) | Choice::Remove(_) | Choice::Clear
                if self.module_editor().is_some() =>
            {
                self.change_modules(data, choice);
                return false;
            }
            Choice::Equip(..) | Choice::Unequip(_) => {
                self.change_weapons(data, choice);
                return false;
            }
            Choice::Board(_) | Choice::Muster(_) | Choice::Clear
                if self.fighter_editor().is_some() =>
            {
                self.change_fighters(data, choice);
                return false;
            }
            Choice::Done | Choice::Back if let Some((scene, view)) = scene_after(self.scene) => {
                self.settle(choice);
                self.prepare(scene, view);
                self.enter(data, scene);
            }
            Choice::Back => {
                let Some(scene) = self.leave_map(data) else {
                    return false;
                };
                self.enter(data, scene);
            }
            Choice::Buy(_)
            | Choice::Name(_)
            | Choice::Sell(_)
            | Choice::Remodel(_)
            | Choice::Edit(_)
            | Choice::Place(..)
            | Choice::Move(..)
            | Choice::Tick(..)
            | Choice::TickAll
            | Choice::Assign(..)
            | Choice::Relieve(_)
            | Choice::Install(_)
            | Choice::Fit(..)
            | Choice::Remove(_)
            | Choice::Board(_)
            | Choice::Muster(_)
            | Choice::Clear
            | Choice::Done
            | Choice::Reply(_)
            | Choice::RunGroup(_) => return false,
        }

        true
    }

    /// Carries out a choice at the shipyard, and returns whether it entered another scene.
    fn use_dock(&mut self, data: &GameData, choice: Choice) -> bool {
        let SceneState::ShipMenu(menu) = &mut self.state else {
            return false;
        };
        let world = &mut self.world;
        let script = &mut self.script;

        let bought = match choice {
            Choice::Name(name) => menu.accept_name(data, world, script, name),
            Choice::Done => {
                menu.pay();
                world.dock.page = DockPage::Fleet;
                self.enter(data, Scene::ShipMenu);
                return true;
            }
            Choice::Edit(part) => {
                world.dock.page = DockPage::Refit;
                self.enter(data, editor(part));
                return true;
            }
            Choice::Back => {
                match menu.go_back(data, world) {
                    Some(true) => self.inspect_ships(data, 0..SHIP_COUNT),
                    Some(false) => {}
                    None => return self.start_own(data, UNDOCKING_SCRIPT),
                }
                return false;
            }
            _ => {
                menu.handle(data, world, choice);
                None
            }
        };

        if let Some(record) = bought {
            self.inspect_ships(data, record..record + 1);
        }
        false
    }

    /// Carries out a choice about the formation, and returns whether it entered another scene.
    fn regroup(&mut self, data: &GameData, choice: Choice) -> bool {
        let SceneState::Formation(formation) = &mut self.state else {
            return false;
        };
        let world = &mut self.world;

        match choice {
            Choice::Place(record, number) => {
                let mut cells = formation.cells.iter();
                if let Some(place) = cells.position(|cell| cell.number == number) {
                    formation.place(world, record, place);
                }
                false
            }
            Choice::Move(number, place) => {
                formation.move_number(number, place);
                false
            }
            Choice::Clear => {
                formation.clear(world);
                false
            }
            Choice::Done => {
                formation.accept();
                self.start_own(data, REGROUPED_SCRIPT)
            }
            _ => self.start_own(data, REGROUPED_SCRIPT),
        }
    }

    /// Carries out a choice about who has which post.
    fn change_crew(&mut self, choice: Choice) {
        let SceneState::CrewEditor(editor) = &mut self.state else {
            return;
        };
        let world = &mut self.world;

        match choice {
            Choice::Assign(person, post) => editor.assign(world, person.into(), post),
            Choice::Relieve(post) => editor.relieve(world, post),
            _ => editor.clear(world),
        }
    }

    /// Carries out a choice about the modules of a ship.
    fn change_modules(&mut self, data: &GameData, choice: Choice) {
        let SceneState::ModuleEditor(editor) = &mut self.state else {
            return;
        };

        match choice {
            Choice::Install(module) => editor.install(data, &self.world, module.into()),
            Choice::Fit(at, place) => {
                editor.fit(at, place);
            }
            Choice::Remove(at) => editor.remove(at),
            _ => editor.clear(),
        }
        editor.charge(&mut self.world);
    }

    /// Carries out a choice about the weapons of a ship.
    fn change_weapons(&mut self, data: &GameData, choice: Choice) {
        let SceneState::WeaponEditor(editor) = &mut self.state else {
            return;
        };

        match choice {
            Choice::Equip(slot, weapon) => editor.equip(data, &self.world, slot, weapon.into()),
            Choice::Unequip(slot) => editor.unequip(slot),
            _ => {}
        }
        editor.charge(&mut self.world);
    }

    /// Carries out a choice about the fighters of a ship.
    fn change_fighters(&mut self, data: &GameData, choice: Choice) {
        let SceneState::FighterEditor(editor) = &mut self.state else {
            return;
        };

        match choice {
            Choice::Board(kind) => editor.board_type(data, &self.world, kind.into()),
            Choice::Muster(count) => editor.muster(count),
            _ => editor.clear(),
        }
        editor.charge(&mut self.world);
    }

    /// Carries out a choice in a shop for blueprints, and returns whether it entered another scene.
    fn trade(&mut self, data: &GameData, choice: Choice) -> bool {
        let SceneState::Blueprints(shop) = &mut self.state else {
            return false;
        };

        match choice {
            Choice::Done => shop.sell(data, &mut self.world, &mut self.script),
            Choice::Back => {}
            _ => {
                shop.mark(choice);
                return false;
            }
        }
        self.start_own(data, SHOPPED_SCRIPT)
    }

    /// Carries out a choice at a space port, and returns whether it entered another scene.
    fn select(&mut self, data: &GameData, item: Offer) -> bool {
        port::visit(&mut self.script, item);

        let (group, exit) = match item.result() {
            port::Outcome::Scene(scene) => {
                self.world.errand = errand(item);
                self.world.help.is_kept = false;
                return self.change(data, scene);
            }
            port::Outcome::Script(group) => (group, Exit::Follow),
            port::Outcome::Descent(group) => (group, Exit::Descend),
            port::Outcome::Prepared(group, scene) => (group, Exit::Enter(scene)),
            port::Outcome::Panel | port::Outcome::Return => {
                let SceneState::Port(port) = &mut self.state else {
                    return false;
                };
                if item != Offer::Back {
                    port.open_panel(item);
                    return false;
                }
                if !port.is_in_town() {
                    port.close_panel();
                    return false;
                }
                (ASCENT_SCRIPT, Exit::Ascend)
            }
        };

        self.start(data, group, exit);
        false
    }

    /// Prepares to leave a space port, and asks the script whether the game may be saved.
    fn cast_off(&mut self, data: &GameData) -> bool {
        self.script.variables[DEPARTS].value = 0;
        self.start(data, SAVE_CHECK_SCRIPT, Exit::CastOff);
        false
    }

    /// Starts one of the current scene's own scripts, without leaving the scene.
    fn start_own(&mut self, data: &GameData, group: u16) -> bool {
        self.start(data, group, Exit::Follow);
        false
    }

    fn start(&mut self, data: &GameData, group: u16, exit: Exit) {
        self.script.calls.clear();
        self.activity = match data.script.group_start(group) {
            Some(segment) => {
                self.script.segment = segment;
                Activity::Script(exit)
            }
            None => Activity::Fault(ScriptFault::MissingGroup(group)),
        };
    }
}

/// Returns the scene to which one without a script goes back, and the view with which it opens.
const fn scene_after(scene: Scene) -> Option<(Scene, u8)> {
    /// The page of the shipyard on which a ship is remodeled.
    const REFIT: u8 = 3;

    match scene {
        Scene::NetPlay => Some((Scene::Spaceport, 0)),
        Scene::CrewEdit | Scene::Status => Some((Scene::Spaceport, 1)),
        Scene::Config => Some((Scene::Spaceport, SYSTEM_PANEL)),
        Scene::ShipEdit | Scene::WeaponEdit | Scene::FighterEdit => Some((Scene::ShipMenu, REFIT)),
        _ => None,
    }
}

/// Returns the scene in which the player changes a part of a ship.
const fn editor(part: Part) -> Scene {
    match part {
        Part::Modules => Scene::ShipEdit,
        Part::Weapons => Scene::WeaponEdit,
        Part::Fighters => Scene::FighterEdit,
    }
}

/// Returns the scene of what the fleet meets on its way, if it meets something in this step.
fn meeting(step: Step, exit: Exit) -> Option<Scene> {
    let Next::Scene { route, .. } = step.next else {
        return None;
    };
    if exit != Exit::Travel {
        return None;
    }

    match Incident::from_route(route)? {
        Incident::Arrival => None,
        Incident::Enemies => Some(Scene::Encounter),
        Incident::Story => Some(Scene::Text),
    }
}

/// Returns what the player wants from the list of saves after choosing something at a port.
const fn errand(item: Offer) -> Errand {
    match item {
        Offer::Load => Errand::Load,
        _ => Errand::Save,
    }
}

/// Tells whether a script ends with a step, and does not say where to go next.
const fn ends_here(step: Step) -> bool {
    match step.next {
        Next::Segment(_) => false,
        Next::Scene { route, .. } => Destination::from_route(route).is_none(),
        Next::Stop => true,
    }
}

/// Tells whether a step leads to another scene, for which the current one has to disappear.
fn leads_to_scene(step: Step) -> bool {
    let Next::Scene { route, .. } = step.next else {
        return false;
    };

    matches!(Destination::from_route(route), Some(Destination::Scene(..)))
}
