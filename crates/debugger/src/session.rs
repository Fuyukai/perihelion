use std::{mem, sync::Arc};

use perihelion_game::{Card, Choice, Dice, Game, GameData, Input, Pending, PlayTime, TextSpeed};
use perihelion_script::{Listing, Phrasing, Scene};
use perihelion_sound::Request as SoundRequest;
use serde::{Deserialize, Serialize};

use crate::{
    History,
    state::{Question, State},
    view::{Options, View},
};

/// Segments after which a single request gives up.
const LIMIT: usize = 200_000;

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

/// How the game that is shown relates to the moment being looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Showing {
    /// It is the game of another moment, and has to be replaced.
    Outdated,
    /// It is a picture of the moment.
    Still,
    /// It is being played, or was until it was paused.
    Live,
}

/// A script group that can be looked up.
#[derive(Debug, Serialize)]
pub struct GroupEntry<'session> {
    id: u16,
    name: &'session str,
    original: &'session str,
}

/// A game being debugged.
#[derive(Debug)]
pub struct Session {
    pub(crate) data: Arc<GameData>,
    pub(crate) phrasing: Phrasing,
    pub(crate) history: History,
    pub(crate) position: usize,
    pub(crate) gave_up: bool,
    /// Whether everything moves as smoothly as the display can show it, and not in the original's steps.
    pub is_smooth: bool,
    /// How fast text appears while the game runs.
    pub text_speed: TextSpeed,
    /// Whether buttons light up in any case when they are pressed.
    pub lights_buttons: bool,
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
    /// Starts a game with a card for its saves. The phrasing decides the names that are shown.
    pub fn new(data: Arc<GameData>, phrasing: Phrasing, card: Arc<Card>, dice: Dice) -> Self {
        let shown = Game::new(&data, Arc::clone(&card), dice);
        let history = History::new(&data, card, dice);

        Self {
            data,
            phrasing,
            history,
            position: 0,
            gave_up: false,
            is_smooth: false,
            text_speed: TextSpeed::Original,
            lights_buttons: false,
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
        if self.playback == Playback::Running {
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

    /// Returns whether the game goes on by itself.
    pub const fn playback(&self) -> Playback {
        self.playback
    }

    /// Returns a number that grows whenever there is something new to see on the page.
    pub const fn revision(&self) -> u64 {
        self.revision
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

        let page = self
            .shown
            .dialogue()
            .map(|dialogue| dialogue.page().clone());
        let input = Input {
            text_speed: self.text_speed,
            lights_buttons: self.lights_buttons,
            ..input
        };
        let lower = self.lower;
        let events = self.shown.pass(&self.data, input, lower);
        self.lower = !lower;

        let world = &mut self.shown.world;
        self.sounds.extend(world.sounds.take());
        self.music = world.sounds.music(&self.shown.script);

        for event in &events {
            match event.choice {
                Some(choice) => self.choose(choice),
                None => {
                    self.onward();
                }
            }
        }

        let failed = matches!(self.shown.pending(&self.data), Pending::Fault(_));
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

        if lower { &[0] } else { &[1] }
    }

    /// Lets the music fit the game that is shown from now on.
    ///
    /// Everything else ends if the game was somewhere else before.
    fn adjust_sounds(&mut self) {
        if mem::take(&mut self.has_jumped) {
            self.sounds.extend([
                SoundRequest::StopRecording,
                SoundRequest::StopEffect {
                    effect: None,
                    fade: 0,
                },
            ]);

            // Music can be a recording too, which has just ended.
            if matches!(self.music, SoundRequest::Recording { .. }) {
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

        if self.gave_up {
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
        self.gave_up = false;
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
            Request::Choose { .. } | Request::Run { .. } | Request::Restart => {}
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
            Request::Restart => {
                let card = Arc::clone(self.history.card());
                self.history = History::new(&self.data, card, self.shown.world.dice);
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
        let labels = &self.phrasing.labels;
        let original = self.data.script.labels();

        (0..self.data.script.group_count())
            .filter_map(|id| u16::try_from(id).ok())
            .map(move |id| GroupEntry {
                id,
                name: labels.group(id).unwrap_or_default(),
                original: original.group(id).unwrap_or_default(),
            })
    }

    /// Returns the readable listing of a script group.
    pub fn listing(&self, group: u16) -> String {
        Listing::new(&self.data.script, &self.phrasing, group).to_string()
    }

    pub(crate) fn game(&self) -> Game {
        self.history.game_at(&self.data, self.position)
    }

    /// Lists what can be chosen at the current moment.
    ///
    /// Scenes that do not work yet offer the scripts they are known to run.
    pub(crate) fn choices(&self) -> Vec<Choice> {
        let game = self.game();
        let Pending::Choice(mut choices) = game.pending(&self.data) else {
            return Vec::new();
        };

        if game.segment().is_none() {
            let scripts = scene_scripts(game.scene()).iter();
            choices.extend(scripts.map(|group| Choice::RunGroup(*group)));
        }
        choices
    }

    fn choose(&mut self, choice: Choice) {
        let taken = self.history.records()[self.position].choice;
        if taken != Some(choice) {
            let played = self.played();
            self.history
                .choose(&self.data, self.position, choice, played);
        }

        self.position += 1;
    }

    /// Moves one step onward, and returns whether that was possible.
    fn onward(&mut self) -> bool {
        let played = self.played();
        if self.position == self.history.now() && !self.history.advance(&self.data, played) {
            return false;
        }

        self.position += 1;
        true
    }

    /// Returns how long the player has been playing, if the game is being played right now.
    fn played(&self) -> Option<PlayTime> {
        (self.showing == Showing::Live).then_some(self.shown.world.played)
    }

    fn onward_until(&mut self, arrived: impl Fn(&Self) -> bool) {
        for _ in 0..LIMIT {
            if !self.onward() || arrived(self) {
                return;
            }
        }

        self.gave_up = true;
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

/// Lists the scripts that a scene is known to run, for scenes that do not work yet.
const fn scene_scripts(scene: Scene) -> &'static [u16] {
    match scene {
        Scene::Map4 => &[0x1b4],
        Scene::Plan => &[0x1d4],
        _ => &[],
    }
}
