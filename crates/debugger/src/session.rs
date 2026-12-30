use std::{
    cell::{OnceCell, RefCell},
    collections::HashMap,
    mem,
    sync::Arc,
};

use perihelion_game::{Card, Choice, Game, GameData, Input, Pending, PlayTime, TextSpeed};
use perihelion_script::{Annotations, DebugPrint, Index, Operand, Phrasing, Scene, ScriptFault};
use perihelion_sound::Request as SoundRequest;
use serde::{Deserialize, Serialize};

use crate::{
    Cheats, Gift, History,
    edit::{Target, edits},
    gallery::Casts,
    snapshot::{Snapshot, SnapshotError},
    source::Approach,
    state::{Question, State},
    view::{Options, View},
};

/// Segments after which a single request gives up.
const LIMIT: usize = ScriptFault::LONGEST_RUN;

/// Passes after which a picture of a paused moment is taken as it is.
const STILL_LIMIT: usize = 1_200;

/// Something to do with the game or its history.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Request {
    /// Looks at the current moment again.
    Look,
    /// Moves to a position in the history.
    Go {
        /** Position. */
        to: usize,
    },
    /// Moves to what has not happened yet.
    Now,
    /// Moves one step onward.
    Step,
    /// Moves one step back.
    Back,
    /// Moves on to where something is decided.
    NextDecision,
    /// Moves back to where something was decided.
    LastDecision,
    /// Moves on until the current group has returned.
    Leave,
    /// Moves back to where the current group was called.
    Caller,
    /// Moves on to the next scene.
    NextScene,
    /// Moves back to the start of this scene, or of the one before.
    LastScene,
    /// Makes one of the choices at the current moment.
    Choose {
        /** Position in the list of choices. */
        choice: usize,
    },
    /// Runs a script group from the current moment.
    Run {
        /** Group number. */
        group: u16,
    },
    /// Changes a number in the game before what happens at the current moment.
    Edit {
        /** What to change. */
        target: Target,
        /** The new number. */
        value: i32,
    },
    /// Starts the game again.
    Restart,
    /// Lets the game go on by itself.
    Play,
    /// Stops the game where it is.
    Pause,
}

/// Whether the game goes on by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Playback {
    /// It cannot, because there is no window to play it in.
    Unavailable,
    /// It could, but stands still.
    Paused,
    /// It does.
    Running,
}

/// Why a request stopped before it got to where it was going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Halt {
    /// The script repeats itself, and never gets anywhere else.
    Circle,
    /// The script went on for too long.
    Limit,
}

/// How the game that is shown relates to the moment being looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Showing {
    /// It is the game of another moment, and has to be replaced.
    Outdated,
    /// It is a picture of the moment.
    Still,
    /// It is being played, or was until it was paused.
    Live,
    /// The same, but it comes from a save state and has not been drawn yet.
    Restored,
}

/// A script group that can be looked up.
#[derive(Debug, Serialize)]
pub struct GroupEntry<'session> {
    id: u16,
    name: &'session str,
}

/// How far the game is, for a page that follows it.
#[derive(Debug, Serialize)]
pub(crate) struct Progress {
    /// The number from [`Session::revision`].
    revision: u64,
    /// Whether nothing moves on until the player does something.
    is_waiting: bool,
}

/// A game being debugged.
#[derive(Debug)]
pub struct Session {
    pub(crate) data: Arc<GameData>,
    pub(crate) phrasing: Phrasing,
    /// The same with the names of the developers only, which our own lists refer to.
    pub(crate) original: Phrasing,
    pub(crate) index: Index,
    /// The ways to segments that were asked for, since finding them takes long.
    pub(crate) approaches: RefCell<HashMap<usize, Approach>>,
    /// The cutscenes, which take a while to find.
    pub(crate) casts: OnceCell<Casts>,
    pub(crate) history: History,
    pub(crate) position: usize,
    pub(crate) halt: Option<Halt>,
    /// How fast text appears while the game runs.
    pub text_speed: TextSpeed,
    /// Whether buttons light up in any case when they are pressed.
    pub lights_buttons: bool,
    /// Whether things can be touched wherever they are seen.
    pub widens_touch: bool,
    /// Whether what has happened is forgotten after a while, for games that nobody looks into.
    pub forgets: bool,
    /// Whether to print what scripts wanted to print for the developers, once it happens.
    pub prints_debug: bool,
    /// How the player cheats.
    pub cheats: Cheats,
    /// What the player gets as soon as the game goes on.
    gifts: Vec<Gift>,
    pub(crate) playback: Playback,
    pub(crate) revision: u64,
    pub(crate) shown: Game,
    pub(crate) showing: Showing,
    /// Whether the next pass of the dialogue scene is for the lower screen.
    lower: bool,
    /// What is to be heard, and has not been taken yet.
    sounds: Vec<SoundRequest>,
    /// The music that is heard once those are carried out.
    music: SoundRequest,
    /// Whether the game goes on somewhere else than where it was.
    has_jumped: bool,
}

impl Session {
    /// Goes on with a game that has just started. The phrasing decides the names that are shown.
    pub fn new(data: Arc<GameData>, phrasing: Phrasing, shown: Game) -> Self {
        let history = History::new(&data, shown.clone());
        let index = Index::new(&data.script);

        Self {
            data,
            original: phrasing.clone().annotated(Annotations::default()),
            phrasing,
            index,
            approaches: RefCell::default(),
            casts: OnceCell::new(),
            history,
            position: 0,
            halt: None,
            text_speed: TextSpeed::Original,
            lights_buttons: false,
            widens_touch: false,
            forgets: false,
            prints_debug: false,
            cheats: Cheats::default(),
            gifts: Vec::new(),
            playback: Playback::Unavailable,
            revision: 0,
            shown,
            showing: Showing::Outdated,
            lower: false,
            sounds: Vec::new(),
            music: SoundRequest::StopMusic { fade: 0 },
            has_jumped: false,
        }
    }

    /// Lets the game go on for one frame if it is running.
    ///
    /// Returns the screens that have to be drawn again: 0 is the lower one, and 1 the upper.
    pub fn frame(&mut self, input: Input) -> &'static [usize] {
        if self.showing == Showing::Restored {
            self.showing = Showing::Live;
            return &[0, 1];
        }

        if self.playback == Playback::Running {
            self.forget();
            return self.run(input);
        }

        if self.showing != Showing::Outdated {
            return &[];
        }

        self.shown = self.still();
        self.showing = Showing::Still;
        self.revision += 1;
        &[0, 1]
    }

    /// Forgets what has happened, if it is time for that.
    fn forget(&mut self) {
        /// Records that can wait until then.
        const MOST_RECORDS: usize = 1000;

        let now = self.history.now();
        if self.forgets && self.position == now && now > MOST_RECORDS {
            self.history.forget();
            self.position = 0;
        }
    }

    /// Returns the game as it is to be shown.
    pub const fn shown(&self) -> &Game {
        &self.shown
    }

    /// Takes what is to be heard since the last time.
    pub fn take_sounds(&mut self) -> Vec<SoundRequest> {
        mem::take(&mut self.sounds)
    }

    /// Returns the card with everything that was saved.
    pub const fn card(&self) -> &Arc<Card> {
        self.history.card()
    }

    /// Decides whether the list of saves also has the slots beside the card, from the next time on that it opens.
    pub fn show_more_slots(&mut self, has_more_slots: bool) {
        if self.shown.world.has_more_slots == has_more_slots {
            return;
        }

        self.shown.world.has_more_slots = has_more_slots;
        self.history.show_more_slots(has_more_slots);
    }

    /// Tells whether there is a player who can get something.
    pub fn takes_gifts(&self) -> bool {
        !matches!(
            self.shown.scene(),
            Scene::Logo
                | Scene::Logo2
                | Scene::Movie
                | Scene::Title
                | Scene::TitleMenu
                | Scene::Save
                | Scene::Library
        )
    }

    /// Gives the player something, as soon as the game goes on.
    pub fn give(&mut self, gift: Gift) {
        self.gifts.push(gift);
    }

    /// Returns whether the game goes on by itself.
    pub const fn playback(&self) -> Playback {
        self.playback
    }

    /// Returns a number that grows whenever there is something new to see on the page.
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Tells how far the game is.
    pub(crate) fn progress(&self) -> Progress {
        Progress {
            revision: self.revision,
            is_waiting: self.shown.is_waiting(),
        }
    }

    /// Describes what the player can do at the current moment.
    pub fn options(&self) -> Options {
        Options::new(self)
    }

    fn run(&mut self, input: Input) -> &'static [usize] {
        if self.showing != Showing::Live {
            self.shown = self.game();
            self.showing = Showing::Live;
            self.lower = false;
            self.adjust_sounds();
        }

        if !self.shown.is_live() {
            if self.shown.pending(&self.data) == Pending::Nothing {
                self.run_script();
            }
            return &[];
        }

        if matches!(self.shown.pending(&self.data), Pending::Fault(_)) {
            return &[];
        }

        self.cheat();
        let page = self
            .shown
            .dialogue()
            .map(|dialogue| dialogue.page().clone());
        let input = Input {
            text_speed: self.text_speed,
            lights_buttons: self.lights_buttons,
            widens_touch: self.widens_touch,
            ..input
        };
        let lower = self.lower;
        let events = self.shown.pass(&self.data, input, lower);
        self.lower = !lower;

        let world = &mut self.shown.world;
        self.sounds.extend(world.sounds.take());
        world.prints.clear();
        self.music = world.sounds.music(&self.shown.script);

        let pending = self.shown.pending(&self.data);
        let is_endless = matches!(pending, Pending::Fault(ScriptFault::Endless(_)));
        for event in &events {
            match event.choice {
                Some(choice) => self.choose(choice),
                None if is_endless => break,
                None => {
                    self.onward();
                }
            }
        }

        if is_endless {
            // One round says as much as all of them.
            self.onward_until(|_| false);
            self.playback = Playback::Paused;
            self.outdate();
            return &[];
        }

        let failed = matches!(pending, Pending::Fault(_));
        if failed {
            self.onward();
        }

        if failed || events.iter().any(|event| event.entered) {
            self.outdate();
            return &[];
        }

        let now = self.shown.dialogue().map(|dialogue| dialogue.page());
        let happened = events
            .iter()
            .any(|event| !event.choice.is_some_and(Choice::is_passive));
        if happened || now != page.as_ref() {
            self.revision += 1;
        }

        self.shown.drawn(lower)
    }

    /// Writes the current moment as a save state.
    pub fn snapshot(&self) -> Result<Vec<u8>, String> {
        let start = self.game();
        let is_live = matches!(self.showing, Showing::Live | Showing::Restored);
        let snapshot = Snapshot {
            shown: if is_live {
                self.shown.clone()
            } else {
                start.clone()
            },
            start,
            is_lower: is_live && self.lower,
        };

        snapshot.write(&self.data)
    }

    /// Goes on from a save state, and forgets everything that has happened. The saves on the card stay as they are.
    pub fn restore(&mut self, file: &[u8]) -> Result<(), SnapshotError> {
        let Snapshot {
            mut start,
            mut shown,
            is_lower,
        } = Snapshot::read(file, &self.data)?;
        let has_more_slots = self.shown.world.has_more_slots;
        for game in [&mut start, &mut shown] {
            game.unpack(&self.data, Arc::clone(self.history.card()));
            game.world.has_more_slots = has_more_slots;
        }

        self.history = History::new(&self.data, start);
        self.position = 0;
        self.halt = None;
        self.gifts.clear();
        self.shown = shown;
        self.showing = Showing::Restored;
        self.lower = is_lower;
        self.has_jumped = true;
        self.adjust_sounds();
        self.revision += 1;
        Ok(())
    }

    /// Changes the game as the player cheats. It goes on where it is.
    fn cheat(&mut self) {
        let mut edits = self.cheats.changes(&self.data, &self.shown);
        for gift in mem::take(&mut self.gifts) {
            edits.extend(gift.changes(&self.data, &self.shown));
        }
        if edits.is_empty() {
            return;
        }

        for edit in &edits {
            edit.apply(&mut self.shown);
        }
        let played = self.played();
        self.history
            .change(&self.data, self.position, edits, played);
        self.revision += 1;
    }

    /// Lets the music fit the game that is shown from now on.
    ///
    /// Everything else ends if the game was somewhere else before.
    fn adjust_sounds(&mut self) {
        if mem::take(&mut self.has_jumped) {
            self.sounds.extend([
                SoundRequest::StopRecording,
                SoundRequest::StopFilm,
                SoundRequest::StopEffect {
                    effect: None,
                    fade: 0,
                },
                SoundRequest::MeleeEffects(self.shown.world.sounds.has_melee()),
            ]);

            // Music can be a recording or the sound of a film too, which has just ended.
            if matches!(
                self.music,
                SoundRequest::Recording { .. } | SoundRequest::Film { .. }
            ) {
                self.music = SoundRequest::StopMusic { fade: 0 };
            }
        }

        let world = &mut self.shown.world;
        world.sounds.take();
        let music = world.sounds.music(&self.shown.script);
        if music != self.music {
            self.sounds.push(music.clone());
            self.music = music;
        }
    }

    /// Runs a script of a scene that does not work yet, until it ends or leaves for another scene.
    fn run_script(&mut self) {
        let start = self.position;
        let visit = self.history.records()[start].visit;
        self.onward_until(|session| session.history.records()[session.position].visit != visit);

        if self.halt.is_some() {
            self.playback = Playback::Paused;
        } else {
            let records = &self.history.records()[start..self.position];
            let sounds = records.iter().flat_map(|record| &record.sounds);
            self.sounds.extend(sounds.cloned());

            let game = self.game();
            self.music = game.world.sounds.music(&game.script);
        }
        self.outdate();
    }

    /// Plays the current moment until it waits for the player, or until just before it ends.
    fn still(&self) -> Game {
        let input = Input::default();
        let mut start = self.game();
        start.hold();
        let mut game = start.clone();

        for pass in 0..STILL_LIMIT {
            if game.is_waiting() {
                return game;
            }

            let events = game.pass(&self.data, input, pass % 2 == 1);
            if events.is_empty() && !game.is_leaving() {
                continue;
            }

            let mut game = start;
            for pass in 0..pass {
                game.pass(&self.data, input, pass % 2 == 1);
            }
            return game;
        }

        game
    }

    /// Asks for the current moment to be shown instead of what is shown now.
    const fn outdate(&mut self) {
        self.showing = Showing::Outdated;
        self.revision += 1;
    }

    /// Carries out a request.
    pub fn handle(&mut self, request: Request) {
        self.halt = None;
        let start = self.position;
        let visit = self.history.records()[start].visit;
        let depth = self.history.records()[start].calls.len();

        match request {
            Request::Look => return,
            Request::Play => {
                self.playback = Playback::Running;
                self.revision += 1;
                return;
            }
            Request::Pause => {
                self.playback = Playback::Paused;
                self.revision += 1;
                return;
            }
            Request::Choose { .. }
            | Request::Run { .. }
            | Request::Edit { .. }
            | Request::Restart => {}
            _ if self.playback == Playback::Running => self.playback = Playback::Paused,
            _ => {}
        }
        self.outdate();
        self.has_jumped = true;

        match request {
            Request::Look | Request::Play | Request::Pause => {}
            Request::Go { to } => self.position = to.min(self.history.now()),
            Request::Now => self.position = self.history.now(),
            Request::Step => {
                self.onward();
            }
            Request::Back => self.position = start.saturating_sub(1),
            Request::NextDecision => self.onward_until(|session| {
                let record = &session.history.records()[session.position];
                record.decides || record.visit != visit
            }),
            Request::LastDecision => {
                self.position = self.back_to(|session, at| session.history.records()[at].decides);
            }
            Request::Leave => self.onward_until(|session| {
                let record = &session.history.records()[session.position];
                record.calls.len() < depth || record.visit != visit
            }),
            Request::Caller => {
                self.position = self.back_to(|session, at| {
                    let record = &session.history.records()[at];
                    record.visit != visit || record.calls.len() < depth
                });
            }
            Request::NextScene => self
                .onward_until(|session| session.history.records()[session.position].visit != visit),
            Request::LastScene => {
                let target = match self.visit_start(visit) {
                    first if first == start => self.visit_start(visit.saturating_sub(1)),
                    first => first,
                };
                self.position = target;
            }
            Request::Choose { choice } => {
                if let Some(choice) = self.choices().get(choice) {
                    self.choose(*choice);
                }
            }
            Request::Run { group } => self.choose(Choice::RunGroup(group)),
            Request::Edit { target, value } => self.edit(target, value),
            Request::Restart => {
                let card = Arc::clone(self.history.card());
                let game = Game::at_title(&self.data, card, self.shown.world.dice);
                self.history = History::new(&self.data, game);
                self.position = 0;
            }
        }
    }

    /// Describes the current moment.
    pub fn view(&self) -> View {
        View::new(self)
    }

    /// Describes a part of the state of the game at the current moment.
    pub fn state(&self, question: &Question) -> State {
        State::new(self, question)
    }

    /// Returns every script group.
    pub fn groups(&self) -> impl Iterator<Item = GroupEntry<'_>> {
        let names = &self.phrasing.translations;

        (0..self.data.script.group_count())
            .filter_map(|id| u16::try_from(id).ok())
            .map(move |id| GroupEntry {
                id,
                name: names.group(id).unwrap_or_default(),
            })
    }

    pub(crate) fn game(&self) -> Game {
        self.history.game_at(&self.data, self.position)
    }

    /// Lists what can be chosen at the current moment.
    pub(crate) fn choices(&self) -> Vec<Choice> {
        let game = self.game();
        match game.pending(&self.data) {
            Pending::Choice(choices) => choices,
            _ => Vec::new(),
        }
    }

    fn choose(&mut self, choice: Choice) {
        let taken = self.history.records()[self.position].choice;
        if taken != Some(choice) {
            let played = self.played();
            self.history
                .choose(&self.data, self.position, choice, played);
            self.print_debug();
        }

        self.position += 1;
    }

    /// Changes a number before what happens at the current moment, and forgets what came after.
    fn edit(&mut self, target: Target, value: i32) {
        let edits = edits(&self.game(), target, value);
        if edits.is_empty() {
            return;
        }

        let played = self.played();
        self.history
            .change(&self.data, self.position, edits, played);
    }

    /// Moves one step onward, and returns whether that was possible.
    fn onward(&mut self) -> bool {
        let played = self.played();
        if self.position == self.history.now() {
            if !self.history.advance(&self.data, played) {
                return false;
            }
            self.print_debug();
        }

        self.position += 1;
        true
    }

    /// Prints what the script wanted to print in what has just happened, if that is asked for.
    fn print_debug(&self) {
        if !self.prints_debug {
            return;
        }

        for print in &self.history.records()[self.position].prints {
            eprintln!("{}", self.describe_print(print));
        }
    }

    /// Writes a debug print as a line, with the script that it comes from.
    fn describe_print(&self, print: &DebugPrint) -> String {
        let script = &self.data.script;
        let group = script.segments()[print.segment].group;
        let offset = print.segment - script.group_start(group).unwrap_or(print.segment);
        let values = print.values.map(|(operand, value)| match (operand, value) {
            (Operand::Literal(value), _) => value.to_string(),
            (_, Some(value)) => format!("{} = {value}", self.phrasing.operand(operand)),
            (_, None) => format!("{} does not exist", self.phrasing.operand(operand)),
        });

        format!(
            "{} +{offset}: {}",
            self.phrasing.group(group),
            values.join(", ")
        )
    }

    /// Returns how long the player has been playing, if the game is being played right now.
    fn played(&self) -> Option<PlayTime> {
        (self.showing == Showing::Live).then_some(self.shown.world.played)
    }

    /// Moves onward until it has arrived, something is pending, or there is no way to get there.
    fn onward_until(&mut self, arrived: impl Fn(&Self) -> bool) {
        let mut earlier: Option<Game> = None;

        for count in 1..=LIMIT {
            if !self.onward() || arrived(self) {
                return;
            }

            // The past is known to end.
            if self.position < self.history.now() {
                continue;
            }

            let latest = self.history.latest();
            if earlier.as_ref().is_some_and(|game| latest.repeats(game)) {
                self.halt = Some(Halt::Circle);
                return;
            }

            // Longer and longer waits find circles of any length.
            if count.is_power_of_two() || earlier.is_none() {
                earlier = Some(latest.clone());
            }
        }

        self.halt = Some(Halt::Limit);
    }

    fn back_to(&self, arrived: impl Fn(&Self, usize) -> bool) -> usize {
        (0..self.position)
            .rev()
            .find(|at| arrived(self, *at))
            .unwrap_or_default()
    }

    pub(crate) fn visit_start(&self, visit: usize) -> usize {
        self.history
            .records()
            .partition_point(|record| record.visit < visit)
    }
}
