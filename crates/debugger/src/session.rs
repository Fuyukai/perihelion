use std::sync::Arc;

use perihelion_game::{Choice, Game, GameData, Pending};
use perihelion_script::{Listing, Phrasing, Scene};
use serde::{Deserialize, Serialize};

use crate::{History, view::View};

/// Segments after which a single request gives up.
const LIMIT: usize = 200_000;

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
}

impl Session {
    /// Starts a game. The phrasing decides the names that are shown.
    pub fn new(data: Arc<GameData>, phrasing: Phrasing) -> Self {
        let history = History::new(&data);

        Self {
            data,
            phrasing,
            history,
            position: 0,
            gave_up: false,
        }
    }

    /// Carries out a request.
    pub fn handle(&mut self, request: Request) {
        self.gave_up = false;
        let start = self.position;
        let visit = self.history.records()[start].visit;
        let depth = self.history.records()[start].calls.len();

        match request {
            Request::Look => {}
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
                self.history = History::new(&self.data);
                self.position = 0;
            }
        }
    }

    /// Describes the current moment.
    pub fn view(&self) -> View {
        View::new(self)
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
        let Pending::Choice(choices) = game.pending(&self.data) else {
            return Vec::new();
        };

        if !choices.is_empty() || game.segment().is_some() {
            return choices;
        }

        scene_scripts(game.scene())
            .iter()
            .map(|group| Choice::RunGroup(*group))
            .collect()
    }

    fn choose(&mut self, choice: Choice) {
        let taken = self.history.records()[self.position].choice;
        if taken != Some(choice) {
            self.history.choose(&self.data, self.position, choice);
        }

        self.position += 1;
    }

    /// Moves one step onward, and returns whether that was possible.
    fn onward(&mut self) -> bool {
        if self.position == self.history.now() && !self.history.advance(&self.data) {
            return false;
        }

        self.position += 1;
        true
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
        Scene::Spaceport => &[0x129, 0x1a4],
        Scene::Navi => &[0x171, 0x1a2, 0x188],
        Scene::Map3 => &[0x1a5],
        Scene::Map4 => &[0x1b4],
        Scene::Plan => &[0x1d4],
        _ => &[],
    }
}
