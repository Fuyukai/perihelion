use std::collections::BTreeSet;

use perihelion_game::{Choice, Event, Game, GameData, Pending};
use perihelion_script::{Operand, Scene, Step, StepReason, TextPart};

const CHECKPOINT_INTERVAL: usize = 64;

/// Black and white screens and title cards, which do not tell scenes apart.
const PLAIN_CUTSCENES: [i32; 5] = [3, 35, 466, 467, 748];

/// One thing that happened, or that will happen next.
#[derive(Debug, Clone)]
pub struct Record {
    /// Scene in which it happens.
    pub scene: Scene,
    /// Number of the visit to that scene, counted over the whole history.
    pub visit: usize,
    /// Segment that runs, if any.
    pub segment: Option<usize>,
    /// Segments waiting for a called group to return.
    pub calls: Vec<usize>,
    /// The player's choice, if one was made.
    pub choice: Option<Choice>,
    /// How the segment ended, if it ran.
    pub step: Option<Step>,
    /// Whether something had to be decided, by the script or by the player.
    pub decides: bool,
    /// Variables that were written, by the script or otherwise.
    pub writes: Vec<u16>,
    /// First cutscene shown that says something about the scene.
    pub cutscene: Option<i32>,
    entered: bool,
}

impl Record {
    /// Continues from a moment, and describes what happened.
    fn make(data: &GameData, before: &Game, choice: Option<Choice>, visit: usize) -> (Self, Game) {
        let mut after = before.clone();
        let pending = before.pending(data);
        let Event { step, entered, .. } = after.advance(data, choice);

        let guarded = step.is_some_and(|step| {
            let branches = &data.script.segments()[step.decider()].branches;
            !matches!(step.reason, StepReason::Call | StepReason::Jump)
                && branches.iter().any(|branch| branch.condition.is_some())
        });
        let changed = before
            .script
            .variables
            .iter()
            .zip(&after.script.variables)
            .zip(0..)
            .filter(|((before, after), _)| before.value != after.value)
            .map(|(_, id)| id);
        let assigned = before
            .segment()
            .into_iter()
            .flat_map(|segment| &data.script.segments()[segment].commands)
            .filter_map(|command| match command.target() {
                Some(Operand::Variable(id)) => Some(id),
                _ => None,
            });
        let writes = changed.chain(assigned).collect::<BTreeSet<_>>();

        let record = Self {
            scene: before.scene(),
            visit,
            segment: before.segment(),
            calls: before.script.calls.clone(),
            choice,
            step,
            decides: guarded || pending != Pending::Nothing,
            writes: writes.into_iter().collect(),
            cutscene: before.segment().and_then(|segment| cutscene(data, segment)),
            entered,
        };
        (record, after)
    }
}

fn cutscene(data: &GameData, segment: usize) -> Option<i32> {
    let segment = &data.script.segments()[segment];

    TextPart::parse(data.script.source(segment))
        .iter()
        .find_map(|part| match part {
            TextPart::Cutscene { id, .. } if !PLAIN_CUTSCENES.contains(id) => Some(*id),
            _ => None,
        })
}

/// Everything that happened since the game started.
///
/// The last record describes what comes next, and has not happened yet.
#[derive(Debug)]
pub struct History {
    records: Vec<Record>,
    checkpoints: Vec<Game>,
    now: Game,
    next: Game,
}

impl History {
    /// Starts the history of a new game.
    pub fn new(data: &GameData) -> Self {
        let now = Game::new(data);
        let (record, next) = Record::make(data, &now, None, 0);

        Self {
            records: vec![record],
            checkpoints: vec![now.clone()],
            now,
            next,
        }
    }

    /// Returns the records, of which the last is still to happen.
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    /// Returns the position of the record that is still to happen.
    pub fn now(&self) -> usize {
        self.records.len() - 1
    }

    /// Recreates the game as it was before a record.
    pub fn game_at(&self, data: &GameData, position: usize) -> Game {
        if position >= self.now() {
            return self.now.clone();
        }

        let checkpoint = position / CHECKPOINT_INTERVAL;
        let mut game = self.checkpoints[checkpoint].clone();
        for record in &self.records[checkpoint * CHECKPOINT_INTERVAL..position] {
            game.advance(data, record.choice);
        }

        game
    }

    /// Lets the next thing happen, and returns whether it could without a choice.
    pub fn advance(&mut self, data: &GameData) -> bool {
        if self.now.pending(data) != Pending::Nothing {
            return false;
        }

        self.now = self.next.clone();
        self.prepare(data);
        true
    }

    /// Makes a choice at a moment in history, and forgets everything after it.
    pub fn choose(&mut self, data: &GameData, position: usize, choice: Choice) {
        let before = self.game_at(data, position);
        let visit = self.records[position].visit;
        let (record, after) = Record::make(data, &before, Some(choice), visit);

        self.records.truncate(position);
        self.checkpoints
            .truncate(position / CHECKPOINT_INTERVAL + 1);
        self.records.push(record);
        self.now = after;
        self.prepare(data);
    }

    /// Works out what happens next, now that the last record has happened.
    fn prepare(&mut self, data: &GameData) {
        if self.records.len().is_multiple_of(CHECKPOINT_INTERVAL) {
            self.checkpoints.push(self.now.clone());
        }

        let visit = self
            .records
            .last()
            .map_or(0, |record| record.visit + usize::from(record.entered));
        let (record, next) = Record::make(data, &self.now, None, visit);
        self.records.push(record);
        self.next = next;
    }
}
