use std::{collections::BTreeSet, mem, sync::Arc};

use perihelion_game::{Card, Choice, Event, Game, GameData, Pending, PlayTime};
use perihelion_script::{DebugPrint, Operand, Scene, Step, StepReason, TextPart};
use perihelion_sound::Request as SoundRequest;

use crate::edit::{Edit, Target};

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
    /// What was changed by hand right before.
    pub edits: Vec<Edit>,
    /// Whether something had to be decided, by the script or by the player, or was changed by hand.
    pub decides: bool,
    /// Variables that were written, by the script or otherwise.
    pub writes: Vec<u16>,
    /// First cutscene shown that says something about the scene.
    pub cutscene: Option<i32>,
    /// What was to be heard from then on.
    pub sounds: Vec<SoundRequest>,
    /// What the script wanted to print for the developers.
    pub prints: Vec<DebugPrint>,
    entered: bool,
    /// How long the player had been playing.
    played: PlayTime,
}

impl Record {
    /// Continues from a moment, and describes what happened.
    fn make(data: &GameData, before: &Game, choice: Option<Choice>, visit: usize) -> (Self, Game) {
        let mut after = before.clone();
        after.world.sounds.take();
        after.world.prints.clear();
        let pending = before.pending(data);
        let Event { step, entered, .. } = after.advance(data, choice);
        let sounds = after.world.sounds.take();
        let prints = mem::take(&mut after.world.prints);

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
            edits: Vec::new(),
            step,
            decides: guarded
                || pending != Pending::Nothing && !choice.is_some_and(Choice::is_passive),
            writes: writes.into_iter().collect(),
            cutscene: before.segment().and_then(|segment| cutscene(data, segment)),
            sounds,
            prints,
            entered,
            played: before.world.played,
        };
        (record, after)
    }

    /// Remembers what was changed by hand before it.
    fn note(&mut self, edits: Vec<Edit>) {
        self.decides |= !edits.is_empty();
        self.edits = edits;
    }

    /// Brings a game to the start of what happened, from the end of what came before.
    fn enter(&self, game: &mut Game) {
        for edit in &self.edits {
            edit.apply(game);
        }
        game.world.played = self.played;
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
    /// Everything that was ever saved, even at moments that are forgotten.
    card: Arc<Card>,
}

impl History {
    /// Starts the history of a game.
    pub fn new(data: &GameData, now: Game) -> Self {
        let card = Arc::clone(&now.world.card);
        let (record, next) = Record::make(data, &now, None, 0);

        Self {
            records: vec![record],
            checkpoints: vec![now.clone()],
            now,
            next,
            card,
        }
    }

    /// Returns the card with the latest contents of every slot.
    pub const fn card(&self) -> &Arc<Card> {
        &self.card
    }

    /// Decides whether the list of saves also has the slots beside the card, from the next time on that it opens.
    pub fn show_more_slots(&mut self, has_more_slots: bool) {
        let games = [&mut self.now, &mut self.next];
        for game in games.into_iter().chain(&mut self.checkpoints) {
            game.world.has_more_slots = has_more_slots;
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

    /// Returns the game as it is before the record that is still to happen.
    pub const fn latest(&self) -> &Game {
        &self.now
    }

    /// Recreates the game as it was before a record.
    pub fn game_at(&self, data: &GameData, position: usize) -> Game {
        if position >= self.now() {
            return self.now.clone();
        }

        let checkpoint = position / CHECKPOINT_INTERVAL;
        let mut game = self.checkpoints[checkpoint].clone();
        for record in &self.records[checkpoint * CHECKPOINT_INTERVAL..position] {
            record.enter(&mut game);
            game.advance(data, record.choice);
        }

        self.records[position].enter(&mut game);
        game
    }

    /// Lets the next thing happen, and returns whether it could without a choice.
    ///
    /// `played` corrects how long the player has been playing after it.
    pub fn advance(&mut self, data: &GameData, played: Option<PlayTime>) -> bool {
        if self.now.pending(data) != Pending::Nothing {
            return false;
        }

        // The moment before stays in `next` until that is prepared again.
        mem::swap(&mut self.now, &mut self.next);
        let before = Arc::clone(&self.next.world.card);
        self.keep(&before);
        self.now.world.played = played.unwrap_or(self.now.world.played);
        self.prepare(data);
        true
    }

    /// Makes a choice at a moment in history, and forgets everything after it.
    ///
    /// `played` corrects how long the player has been playing before it.
    pub fn choose(
        &mut self,
        data: &GameData,
        position: usize,
        choice: Choice,
        played: Option<PlayTime>,
    ) {
        let mut before = self.game_at(data, position);
        before.world.played = played.unwrap_or(before.world.played);
        let old = &mut self.records[position];
        let (mut record, after) = Record::make(data, &before, Some(choice), old.visit);
        record.note(mem::take(&mut old.edits));

        self.records.truncate(position);
        self.checkpoints
            .truncate(position / CHECKPOINT_INTERVAL + 1);
        self.records.push(record);
        self.now = after;
        self.keep(&before.world.card);
        self.prepare(data);
    }

    /// Changes the game by hand at a moment in history, and forgets everything after it.
    ///
    /// `played` corrects how long the player has been playing before it.
    pub fn change(
        &mut self,
        data: &GameData,
        position: usize,
        changes: Vec<Edit>,
        played: Option<PlayTime>,
    ) {
        let mut before = self.game_at(data, position);
        before.world.played = played.unwrap_or(before.world.played);

        let mut edits = mem::take(&mut self.records[position].edits);
        for change in changes {
            change.apply(&mut before);
            match edits.iter_mut().find(|edit| edit.target == change.target) {
                Some(edit) => edit.value = change.value,
                None => edits.push(change),
            }
        }
        edits.retain(|edit| edit.value != edit.was);

        self.records.truncate(position);
        self.checkpoints
            .truncate(position.div_ceil(CHECKPOINT_INTERVAL));
        self.now = before;
        self.prepare(data);
        if let Some(record) = self.records.last_mut() {
            record.note(edits);
        }
    }

    /// Forgets everything that has happened. The game goes on from where it is.
    pub fn forget(&mut self) {
        self.records.drain(..self.records.len() - 1);
        self.checkpoints = vec![self.now.clone()];
    }

    /// Returns when something was last changed by hand, up to a moment.
    pub fn last_edit(&self, target: Target, position: usize) -> Option<usize> {
        (0..=position).rev().find(|at| {
            self.records[*at]
                .edits
                .iter()
                .any(|edit| edit.target == target)
        })
    }

    /// Keeps what was saved since an earlier moment, which had this card.
    fn keep(&mut self, before: &Arc<Card>) {
        let after = &self.now.world.card;
        if !Arc::ptr_eq(before, after) {
            Arc::make_mut(&mut self.card).adopt(before, after);
        }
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
