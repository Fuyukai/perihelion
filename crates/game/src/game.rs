use std::fmt::{self, Display, Formatter};

use perihelion_script::{
    Destination, Engine, Next, Operand, Scene, ScriptFault, ScriptState, Step, Table,
    TextPart,
};

use crate::{GameData, World, WorldHost};

const RESULT_FLAG: usize = 1866;
const SKIP_ENCOUNTER: usize = 1335;
const CANNOT_LEAVE: usize = 1491;
const FIRST_ENEMY: i32 = 5;

/// Something the player can do at a moment when the game waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Choice {
    /// Picks one of the choices in dialogue, by position.
    Reply(i16),
    /// Leaves the title screen.
    Start,
    /// Starts a new game.
    NewGame,
    /// Enters battle.
    Battle,
    /// Flees before a battle.
    Escape,
    /// Ends the battle with a victory.
    Win,
    /// Ends the battle with a defeat.
    Lose,
    /// Ends the battle with a draw.
    Draw,
    /// Dismisses the results of a battle.
    Accept,
    /// Runs a script group, which the player cannot do in the game itself.
    RunGroup(u16),
}

impl Display for Choice {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reply(reply) => write!(f, "Reply {reply}"),
            Self::Start => write!(f, "Start"),
            Self::NewGame => write!(f, "New Game"),
            Self::Battle => write!(f, "Battle"),
            Self::Escape => write!(f, "Escape"),
            Self::Win => write!(f, "Victory"),
            Self::Lose => write!(f, "Defeat"),
            Self::Draw => write!(f, "Draw"),
            Self::Accept => write!(f, "Accept"),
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// The segment that ran, if any.
    pub step: Option<Step>,
    /// Whether a scene was entered, even if it is the same one again.
    pub entered: bool,
}

/// What a scene does with the route its script asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exit {
    Follow,
    Ignore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Activity {
    Script(Exit),
    Waiting,
    Fault(ScriptFault),
}

/// The whole state of a running game.
#[derive(Debug, Clone)]
pub struct Game {
    /// State of the script engine.
    pub script: ScriptState,
    /// Everything else that scripts can change.
    pub world: World,
    scene: Scene,
    activity: Activity,
}

impl Game {
    /// Starts the game at its title screen.
    pub fn new(data: &GameData) -> Self {
        Self {
            script: ScriptState::new(&data.script),
            world: World::new(data),
            scene: Scene::Title,
            activity: Activity::Waiting,
        }
    }

    /// Returns the current scene.
    pub const fn scene(&self) -> Scene {
        self.scene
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

    /// Continues with a choice, or by itself if nothing is pending.
    ///
    /// Without a choice, a game that needs one stays as it is.
    pub fn advance(&mut self, data: &GameData, choice: Option<Choice>) -> Event {
        let nothing = Event {
            step: None,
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

    /// Finds the choices in the dialogue of the current segment.
    fn question(&self, data: &GameData) -> Option<(Operand, i16)> {
        let segment = data.script.segments().get(self.script.segment)?;
        let parts = TextPart::parse(data.script.source(segment));
        let (count, result) = parts.iter().find_map(|part| match part {
            TextPart::ChoiceStart { count, result } => Some((*count, *result)),
            _ => None,
        })?;
        let written = parts
            .iter()
            .filter(|part| **part == TextPart::ChoiceEnd)
            .count();

        let count = self.script.value(count).ok()?;
        let written = i32::try_from(written).ok()?;
        Some((result, i16::try_from(count.min(written)).ok()?))
    }

    fn run_segment(&mut self, data: &GameData, exit: Exit, reply: Option<i16>) -> Event {
        let question = self.question(data);
        let mut host = WorldHost::new(data, &mut self.world);
        let mut engine = Engine {
            script: &data.script,
            state: &mut self.script,
            host: &mut host,
        };

        let result = engine.run_commands().and_then(|()| {
            if let (Some(reply), Some((Operand::Variable(id), _))) = (reply, question)
                && let Some(variable) = engine.state.variables.get_mut(usize::from(id))
            {
                variable.value = reply;
            }
            engine.choose_next()
        });

        let step = match result {
            Ok(step) => step,
            Err(fault) => {
                self.activity = Activity::Fault(fault);
                return Event {
                    step: None,
                    entered: false,
                };
            }
        };

        let entered = match (step.next, exit) {
            (Next::Segment(_), _) => false,
            (Next::Scene { route, .. }, Exit::Follow) => self.follow(data, route),
            (Next::Scene { .. }, Exit::Ignore) | (Next::Stop, _) => self.finish_script(data),
        };

        Event {
            step: Some(step),
            entered,
        }
    }

    /// Goes where a script route leads. Every change of scene by a script passes here.
    fn follow(&mut self, data: &GameData, route: u16) -> bool {
        match Destination::from_route(route) {
            Some(Destination::Scene(scene, _)) => self.enter(data, scene),
            Some(Destination::Reset) => *self = Self::new(data),
            None => {
                self.activity = Activity::Waiting;
                return false;
            }
        }

        true
    }

    /// Enters a scene, which starts with its opening script if it has one.
    fn enter(&mut self, data: &GameData, scene: Scene) {
        self.scene = scene;

        match scene {
            Scene::Text => self.start(data, 0x1d7, Exit::Follow),
            Scene::Encounter => self.start(data, 0x155, Exit::Ignore),
            Scene::Result => self.start(data, 0xf8, Exit::Ignore),
            _ => self.activity = Activity::Waiting,
        }
    }

    /// Hands control back to the scene, and returns whether it left for another.
    fn finish_script(&mut self, data: &GameData) -> bool {
        self.activity = Activity::Waiting;

        if self.scene == Scene::Encounter && self.script.variables[SKIP_ENCOUNTER].value == 1 {
            self.enter(data, Scene::Game);
            return true;
        }

        false
    }

    fn scene_choices(&self, data: &GameData) -> Vec<Choice> {
        match self.scene {
            Scene::Title => vec![Choice::Start],
            Scene::TitleMenu => vec![Choice::NewGame],
            Scene::Encounter => {
                let column = data.script.variables()[CANNOT_LEAVE].value;
                let held = self
                    .world
                    .table(Table::Party)
                    .get(FIRST_ENEMY, column.into());

                if held == 0 {
                    vec![Choice::Battle, Choice::Escape]
                } else {
                    vec![Choice::Battle]
                }
            }
            Scene::Game => vec![Choice::Win, Choice::Lose, Choice::Draw],
            Scene::Result => vec![Choice::Accept],
            _ => Vec::new(),
        }
    }

    /// Carries out a choice, and returns whether it entered another scene.
    fn choose(&mut self, data: &GameData, choice: Choice) -> bool {
        match choice {
            Choice::Start => self.enter(data, Scene::TitleMenu),
            Choice::Battle => self.enter(data, Scene::Game),
            Choice::NewGame => return self.start_own(data, 0x1d6),
            Choice::Escape => return self.start_own(data, 0x189),
            Choice::Accept => return self.start_own(data, 0x1b0),
            Choice::Win => return self.end_battle(data, 1),
            Choice::Lose => return self.end_battle(data, 2),
            Choice::Draw => return self.end_battle(data, 3),
            Choice::Reply(_) | Choice::RunGroup(_) => return false,
        }

        true
    }

    /// Stands in for the battle, which does not exist yet, by setting its result.
    fn end_battle(&mut self, data: &GameData, result: i16) -> bool {
        self.script.variables[RESULT_FLAG].value = result;
        self.start_own(data, 0x1d0)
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
