//! What the page shows of one moment.

use std::ops::Range;

use perihelion_game::{Article, Battle, Choice, Game, Melee, Pending, WorldHost};
use perihelion_script::{
    Command, Comparison, Condition, Engine, Join, Line, Next, Operand, RouteReader, Segment,
    StepReason, Table, TextPart, Transfer, VariableKind,
};
use serde::Serialize;

use crate::{
    Playback, Record, Session, Target,
    consequence::{Consequences, Remedies},
    session::{Halt, Showing},
    state::{Teller, post_name},
    tree::{Row, outline},
};

/// Segments to look ahead for the scene that a choice leads to.
const FOLLOW_LIMIT: usize = 5_000;

/// Everything the page shows.
#[derive(Debug, Serialize)]
pub struct View {
    position: usize,
    now: usize,
    visits: Vec<Visit>,
    outline: Vec<OutlineRow>,
    path: Vec<Link>,
    title: String,
    subtitle: String,
    group: Option<u16>,
    offset: Option<usize>,
    notices: Vec<String>,
    edits: Vec<Edited>,
    heading: &'static str,
    lead: Option<String>,
    ways: Vec<Way>,
    replaces: usize,
    lines: Vec<Shown>,
    /// The lines on screen at the moment.
    page: Range<usize>,
    values: Vec<Value>,
    playback: Playback,
    revision: u64,
}

/// What the player can do in a scene that is not drawn.
#[derive(Debug)]
pub struct Options {
    /// Name of the scene.
    pub scene: String,
    /// What there is to know about it.
    pub notices: Vec<String>,
    /// The choices, in the order in which [`crate::Request::Choose`] counts them.
    pub choices: Vec<String>,
}

impl Options {
    /// Describes what can be done at a session's current moment.
    pub fn new(session: &Session) -> Self {
        let describer = Describer::new(session);
        let segment = describer.record.segment;

        Self {
            scene: describer.record.scene.to_string(),
            notices: describer.notices(),
            choices: session
                .choices()
                .into_iter()
                .map(|choice| describer.choice_text(choice, segment))
                .collect(),
        }
    }
}

/// A change that was made by hand right before the moment.
#[derive(Debug, Serialize)]
struct Edited {
    name: String,
    target: Target,
    was: i32,
    value: i32,
}

/// A stay in one scene.
#[derive(Debug, Serialize)]
struct Visit {
    at: usize,
    scene: String,
    about: String,
}

/// A row of the outline, with the words to show.
#[derive(Debug, Serialize)]
struct OutlineRow {
    #[serde(flatten)]
    row: Row,
    offset: Option<usize>,
    text: String,
}

/// A place in the history.
#[derive(Debug, Serialize)]
pub(crate) struct Link {
    pub(crate) at: Option<usize>,
    pub(crate) text: String,
}

/// Whether a way onward is the one that is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Taken,
    NotTaken,
    Open,
}

/// One of the ways onward.
#[derive(Debug, Serialize)]
struct Way {
    outcome: Outcome,
    comparisons: Vec<Judged>,
    text: String,
    choice: Option<usize>,
    place: Place,
    /// Scene that follows if the player does nothing else.
    leads: String,
    /// What only this choice changes, or nothing if that is not known.
    consequences: Option<Consequences>,
}

/// A comparison with its current values.
#[derive(Debug, Serialize)]
struct Judged {
    left: Term,
    relation: &'static str,
    right: Term,
    holds: Option<bool>,
    join: &'static str,
    /// What could have made it hold, if it did not.
    remedies: Option<Remedies>,
}

/// A variable or number.
#[derive(Debug, Serialize)]
struct Term {
    name: String,
    /// Number of the variable, if it is one that can change.
    variable: Option<u16>,
    value: Option<i32>,
    /// What the value stands for, if that is known.
    text: String,
}

/// A preview of a destination.
#[derive(Debug, Default, Serialize)]
struct Place {
    title: String,
    lines: Vec<String>,
}

/// A line of what happens.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Shown {
    Speaker { text: String },
    Text { text: String },
    Choose { text: String },
    Reply { text: String, picked: bool },
    Cutscene { id: i32, text: String },
    Command { text: String, change: String },
}

/// A variable that decided something, and where it was set.
#[derive(Debug, Serialize)]
struct Value {
    id: u16,
    name: String,
    value: i32,
    /// What the value stands for, if that is known.
    text: String,
    source: Link,
}

impl View {
    /// Describes a session's current moment.
    pub fn new(session: &Session) -> Self {
        Describer::new(session).view()
    }
}

/// Puts a moment into words.
pub(crate) struct Describer<'session> {
    pub(crate) session: &'session Session,
    record: &'session Record,
    /// The game right before what happens at the moment.
    pub(crate) before: Game,
    /// The game right after it.
    pub(crate) after: Game,
}

impl<'session> Describer<'session> {
    pub(crate) fn new(session: &'session Session) -> Self {
        let record = &session.history.records()[session.position];
        let before = session.game();
        let mut after = before.clone();
        after.advance(&session.data, record.choice);

        Self {
            session,
            record,
            before,
            after,
        }
    }

    fn view(&self) -> View {
        let segment = self.record.segment.map(|id| self.session.segment(id));
        let (title, subtitle) = match (segment, self.record.segment) {
            (Some(segment), Some(id)) => {
                let subtitle = format!("script {:#x} · segment {id}", segment.group);
                (self.session.place_name(id), subtitle)
            }
            _ => (self.record.scene.to_string(), String::new()),
        };

        let records = self.session.history.records();
        let start = self.session.visit_start(self.record.visit);
        let end = self.session.visit_start(self.record.visit + 1);
        let now = self.session.history.now();

        View {
            position: self.session.position,
            now,
            visits: self.visits(),
            outline: outline(records, start..end, self.session.position)
                .into_iter()
                .map(|row| self.outline_row(row))
                .collect(),
            path: self.path(),
            title,
            subtitle,
            group: segment.map(|segment| segment.group),
            offset: self.record.segment.map(|id| self.session.offset(id)),
            notices: self.notices(),
            edits: self.edits(),
            heading: self.heading(),
            lead: self.lead(),
            ways: self.ways(),
            replaces: now - self.session.position,
            lines: self.lines(),
            page: self.page(),
            values: self.values(),
            playback: self.session.playback,
            revision: self.session.revision,
        }
    }

    // Names

    fn condition(&self, id: usize) -> &'session Condition {
        &self.session.data.script.conditions()[id]
    }

    // How it got here

    fn visits(&self) -> Vec<Visit> {
        let records = self.session.history.records();

        records
            .chunk_by(|left, right| left.visit == right.visit)
            .scan(0, |at, visit| {
                let first = *at;
                *at += visit.len();
                Some(Visit {
                    at: first,
                    scene: visit[0].scene.to_string(),
                    about: self.about(visit),
                })
            })
            .collect()
    }

    /// Says what sets a visit apart: a cutscene, a choice, or the script.
    fn about(&self, visit: &[Record]) -> String {
        let cutscene = visit.iter().find_map(|record| record.cutscene);
        if let Some(id) = cutscene {
            return self.session.cutscene_name(id);
        }

        let choice = visit.iter().find_map(|record| match record.choice {
            Some(Choice::Reply(_) | Choice::RunGroup(_)) | None => None,
            Some(choice) if choice.is_passive() => None,
            Some(choice) => Some(self.choice_text(choice, None)),
        });
        if let Some(choice) = choice {
            return choice;
        }

        visit
            .iter()
            .find_map(|record| record.segment)
            .map(|id| self.session.group_name(self.session.segment(id).group))
            .unwrap_or_default()
    }

    fn outline_row(&self, row: Row) -> OutlineRow {
        let (offset, text) = match &row {
            Row::Group { segment, .. } | Row::Call { segment, .. } => (
                None,
                self.session
                    .group_name(self.session.segment(*segment).group),
            ),
            Row::Step { at, .. } => {
                let record = &self.session.history.records()[*at];
                (
                    record.segment.map(|id| self.session.offset(id)),
                    self.summary(record),
                )
            }
            Row::Straight { .. } | Row::Loop { .. } => (None, String::new()),
        };

        OutlineRow { row, offset, text }
    }

    /// Says in a few words why a step went where it did, and whether something was changed by hand.
    fn summary(&self, record: &Record) -> String {
        let reason = self.reason(record);
        if record.edits.is_empty() {
            return reason;
        }
        format!("changed by hand; {reason}")
    }

    fn reason(&self, record: &Record) -> String {
        if let Some(choice) = record.choice {
            return format!("player: {}", self.choice_text(choice, record.segment));
        }

        let Some(step) = record.step else {
            return if record.segment.is_some() || record.decides {
                "waits for the player".to_owned()
            } else {
                "stops".to_owned()
            };
        };

        match step.reason {
            StepReason::Call => "calls".to_owned(),
            StepReason::Jump => "jumps".to_owned(),
            StepReason::ReturnToStart => "returns without a caller".to_owned(),
            StepReason::Scene => "leaves the scene".to_owned(),
            StepReason::NoBranch { .. } => "stops".to_owned(),
            StepReason::Branch { owner, branch } => {
                let returns = if owner == step.segment {
                    ""
                } else {
                    "returns; "
                };
                let branches = &self.session.segment(owner).branches;
                let conditions: Vec<_> = branches
                    .iter()
                    .filter_map(|branch| branch.condition)
                    .map(|id| self.session.phrasing.condition(self.condition(id)))
                    .collect();

                let reason = match (branches[branch].condition, conditions.as_slice()) {
                    (Some(id), _) => self.session.phrasing.condition(self.condition(id)),
                    (None, []) => "continues".to_owned(),
                    (None, [only]) => format!("not {only}"),
                    (None, several) => format!("none of {} held", several.len()),
                };
                format!("{returns}{reason}")
            }
        }
    }

    fn choice_text(&self, choice: Choice, segment: Option<usize>) -> String {
        match (choice, segment) {
            (Choice::Reply(reply), Some(id)) => self
                .session
                .phrasing
                .lines(&self.session.parts(id))
                .into_iter()
                .filter_map(|line| match line {
                    Line::Choice(text) => Some(text),
                    _ => None,
                })
                .nth(usize::try_from(reply).unwrap_or_default())
                .unwrap_or_else(|| choice.to_string()),
            (Choice::RunGroup(group), _) => {
                format!("run {} by hand", self.session.group_name(group))
            }
            (Choice::Pick(row), _) => {
                let name = self.session.phrasing.row(Table::MapS, row.into());
                name.map_or_else(|| choice.to_string(), |name| format!("Pick {name}"))
            }
            (Choice::Tick(kind, row), _) => {
                let name = self.session.phrasing.row(kind.table(), row.into());
                name.map_or_else(
                    || choice.to_string(),
                    |name| format!("Tick or untick {name}"),
                )
            }
            (Choice::Assign(person, post), _) => {
                let name = self.session.phrasing.row(Table::Character, person.into());
                name.map_or_else(
                    || choice.to_string(),
                    |name| format!("Make {name} the {}", post_name(post)),
                )
            }
            (Choice::Relieve(post), _) => format!("Clear the post of the {}", post_name(post)),
            (Choice::Install(module), _) => {
                let name = self.session.phrasing.row(Table::Module, module.into());
                name.map_or_else(|| choice.to_string(), |name| format!("Add {name}"))
            }
            (Choice::Fit(at, [x, y]), _) => self.fitting_name(at).map_or_else(
                || choice.to_string(),
                |name| format!("Put {name} at {x}, {y}"),
            ),
            (Choice::Remove(at), _) => self
                .fitting_name(at)
                .map_or_else(|| choice.to_string(), |name| format!("Take out {name}")),
            (Choice::Equip(slot, weapon), _) => {
                let name = self.session.phrasing.row(Table::Weapon, weapon.into());
                name.map_or_else(
                    || choice.to_string(),
                    |name| format!("Put {name} into slot {}", slot + 1),
                )
            }
            (Choice::Board(kind), _) => {
                let name = self.session.phrasing.row(Table::Cv, kind.into());
                name.map_or_else(
                    || choice.to_string(),
                    |name| format!("Take one {name} on board, and nothing else"),
                )
            }
            (Choice::Explain(article), _) => self.excerpt(article).map_or_else(
                || choice.to_string(),
                |excerpt| format!("Read {article}: “{excerpt} …”"),
            ),
            _ => choice.to_string(),
        }
    }

    /// Returns the first words of an article in the help.
    fn excerpt(&self, article: Article) -> Option<String> {
        const WORDS: usize = 9;

        let (group, offset) = article.script();
        let start = self.session.data.script.group_start(group)?;
        let lines = self
            .session
            .phrasing
            .lines(&self.session.parts(start + offset));
        let texts = lines.iter().filter_map(|line| match line {
            Line::Text(text) => Some(text),
            _ => None,
        });
        let words: Vec<_> = texts
            .flat_map(|text| text.split_whitespace())
            .take(WORDS)
            .collect();

        (!words.is_empty()).then(|| words.join(" "))
    }

    /// Returns the name of a module on the ship that the player remodels.
    fn fitting_name(&self, at: usize) -> Option<&str> {
        let fitting = self.before.module_editor()?.fittings.get(at)?;
        self.session
            .phrasing
            .row(Table::Module, fitting.module.number)
    }

    fn path(&self) -> Vec<Link> {
        let records = self.session.history.records();
        let start = self.session.visit_start(self.record.visit);

        self.record
            .calls
            .iter()
            .enumerate()
            .map(|(depth, caller)| Link {
                at: (start..self.session.position).rev().find(|at| {
                    records[*at].segment == Some(*caller) && records[*at].calls.len() == depth
                }),
                text: self.session.place_name(*caller),
            })
            .collect()
    }

    fn edits(&self) -> Vec<Edited> {
        let edits = self.record.edits.iter();
        edits
            .map(|edit| Edited {
                name: Teller::new(self).target_name(edit.target),
                target: edit.target,
                was: edit.was,
                value: edit.value,
            })
            .collect()
    }

    // Where it goes next

    fn notices(&self) -> Vec<String> {
        let mut notices = Vec::new();

        if let Some(halt) = self.session.halt {
            notices.push(
                match halt {
                    Halt::Circle => "The script goes round in circles here, and never ends.",
                    Halt::Limit => "Stopped looking after 50,000 segments.",
                }
                .to_owned(),
            );
        }

        match self.before.pending(&self.session.data) {
            Pending::Fault(fault) => {
                notices.push(format!("The original game stops here: {fault}."));
            }
            Pending::Choice(choices)
                if self.record.segment.is_none() && is_missing(&self.before, &choices) =>
            {
                notices.push(format!("{} does not run yet.", self.record.scene));
            }
            _ => {}
        }

        notices
    }

    fn heading(&self) -> &'static str {
        match self.session.choices().first() {
            Some(_) => "What the player does",
            None => "Where it goes next",
        }
    }

    /// Runs a game until it changes scene or needs the player, and says where that is.
    fn follow(&self, mut game: Game) -> String {
        let data = &self.session.data;
        let scene = game.scene();

        for _ in 0..FOLLOW_LIMIT {
            if game.pending(data) != Pending::Nothing {
                return if game.segment().is_some() {
                    "leads to another choice".to_owned()
                } else {
                    format!("leads to {}", game.scene())
                };
            }

            if game.advance(data, None).entered || game.scene() != scene {
                return format!("leads to {}", game.scene());
            }
        }

        String::new()
    }

    fn lead(&self) -> Option<String> {
        if let Some(battle) = self.before.battle() {
            return Some(battle_text(battle));
        }

        let step = self.record.step?;
        let owner = step.decider();

        (owner != step.segment && self.record.choice.is_none()).then(|| {
            format!(
                "Returns to {}, which decides:",
                self.session.place_name(owner)
            )
        })
    }

    fn ways(&self) -> Vec<Way> {
        let choices = self.session.choices();
        if !choices.is_empty() {
            let segment = self.record.segment;
            let outlook = segment.map(|id| self.session.consequences(id, &self.record.calls));
            let mut outlook: Vec<_> = outlook.into_iter().flatten().map(Some).collect();

            return choices
                .iter()
                .enumerate()
                .map(|(position, choice)| {
                    let option = match choice {
                        Choice::Reply(option) => usize::try_from(*option).ok(),
                        _ => None,
                    };
                    let consequences = option.and_then(|option| outlook.get_mut(option)?.take());

                    Way {
                        consequences,
                        ..self.choice_way(position, *choice)
                    }
                })
                .collect();
        }

        let Some(step) = self.record.step else {
            // A script started by hand can interrupt one that needed no choice.
            return self
                .record
                .choice
                .map(|choice| Way {
                    outcome: Outcome::Taken,
                    comparisons: Vec::new(),
                    text: self.choice_text(choice, None),
                    choice: None,
                    place: self.place(&self.after, 4),
                    leads: String::new(),
                    consequences: None,
                })
                .into_iter()
                .collect();
        };

        let text = match (step.reason, step.next) {
            (StepReason::Branch { owner, branch }, _) => return self.branch_ways(owner, branch),
            (StepReason::Call, _) => "calls".to_owned(),
            (StepReason::Jump, _) => "jumps to".to_owned(),
            (StepReason::ReturnToStart, _) => {
                "returns without having been called, which leads to the first segment".to_owned()
            }
            (StepReason::NoBranch { .. }, _) => "has no way onward, so the script ends".to_owned(),
            (StepReason::Scene, Next::Scene { route, .. })
                if self.after.scene() == self.before.scene()
                    && self.reader(step.segment) == RouteReader::Voyage =>
            {
                format!("ends with {}", self.route(step.segment, route))
            }
            (StepReason::Scene, Next::Scene { route, .. })
                if self.after.scene() == self.before.scene() && self.after.segment().is_none() =>
            {
                format!(
                    "asks for {}, which this scene ignores: its opening script is done",
                    self.route(step.segment, route)
                )
            }
            (StepReason::Scene, _) => format!("leaves for {}", self.after.scene()),
        };

        let mut ways = vec![Way {
            outcome: Outcome::Taken,
            comparisons: Vec::new(),
            text,
            choice: None,
            place: self.place(&self.after, 4),
            leads: String::new(),
            consequences: None,
        }];

        if step.reason == StepReason::Call {
            ways.push(Way {
                outcome: Outcome::NotTaken,
                comparisons: Vec::new(),
                text: "then, when it returns".to_owned(),
                choice: None,
                place: Place {
                    title: String::new(),
                    lines: self.branch_lines(self.session.segment(step.segment)),
                },
                leads: String::new(),
                consequences: None,
            });
        }

        ways
    }

    /// Returns who reads the route with which a segment leaves.
    fn reader(&self, segment: usize) -> RouteReader {
        let group = self.session.segment(segment).group;
        self.session.phrasing.readers.of(group)
    }

    /// Describes a route with which a segment leaves.
    fn route(&self, segment: usize, route: u16) -> String {
        let group = self.session.segment(segment).group;
        self.session.phrasing.route(group, route)
    }

    fn choice_way(&self, position: usize, choice: Choice) -> Way {
        let mut after = self.before.clone();
        after.advance(&self.session.data, Some(choice));
        let taken = self.record.choice.map(|taken| taken == choice);

        Way {
            outcome: match taken {
                Some(true) => Outcome::Taken,
                Some(false) => Outcome::NotTaken,
                None => Outcome::Open,
            },
            comparisons: Vec::new(),
            text: self.choice_text(choice, self.record.segment),
            choice: Some(position),
            place: self.place(&after, if taken == Some(true) { 4 } else { 3 }),
            leads: self.follow(after),
            consequences: None,
        }
    }

    fn branch_ways(&self, owner: usize, taken: usize) -> Vec<Way> {
        let segment = self.session.segment(owner);
        let fallback = segment.fallback();
        let start = owner - self.session.offset(owner);

        let guarded = segment
            .branches
            .iter()
            .enumerate()
            .filter(|(_, branch)| branch.condition.is_some());
        let fallback = fallback.map(|position| (position, &segment.branches[position]));

        guarded
            .chain(fallback)
            .map(|(position, branch)| {
                let taken = position == taken;
                let comparisons = branch
                    .condition
                    .map(|id| self.judge(self.condition(id)))
                    .unwrap_or_default();
                let text = match (branch.condition, segment.branches.len()) {
                    (Some(_), _) => "",
                    (None, 1) => "always",
                    (None, _) => "otherwise",
                };
                let target = start.wrapping_add_signed(branch.offset.into());

                Way {
                    outcome: if taken {
                        Outcome::Taken
                    } else {
                        Outcome::NotTaken
                    },
                    comparisons,
                    text: text.to_owned(),
                    choice: None,
                    place: self.segment_place(
                        format!("+{}", branch.offset),
                        target,
                        if taken { 4 } else { 2 },
                    ),
                    leads: String::new(),
                    consequences: None,
                }
            })
            .collect()
    }

    fn judge(&self, condition: &Condition) -> Vec<Judged> {
        let outcomes = condition
            .judge(&self.after.script)
            .map(|verdict| verdict.comparisons)
            .unwrap_or_default();

        condition
            .comparisons
            .iter()
            .zip(outcomes)
            .map(|(comparison, holds)| self.judged(comparison, holds))
            .collect()
    }

    fn judged(&self, comparison: &Comparison, holds: Option<bool>) -> Judged {
        Judged {
            left: self.term(comparison.left, comparison.right),
            relation: comparison.relation.symbol(),
            right: self.term(comparison.right, comparison.left),
            holds,
            join: match comparison.join {
                Join::Last => "",
                Join::Or => "or",
                Join::And => "and",
                Join::Discard => "ignored",
            },
            remedies: (holds == Some(false))
                .then(|| self.session.remedies(comparison, &self.after.script)),
        }
    }

    /// Returns what a value of a variable stands for, if that is known.
    fn meaning(&self, variable: u16, value: i32) -> String {
        let annotations = &self.session.phrasing.annotations;
        let name = annotations.value(variable, value);
        name.unwrap_or_default().to_owned()
    }

    /// Describes one side of a comparison, given the other one.
    fn term(&self, operand: Operand, other: Operand) -> Term {
        let variable = match operand {
            Operand::Variable(id) => Some(id),
            Operand::Literal(_) => None,
        };
        let changes = |id: &u16| {
            let variable = self.after.script.variables.get(usize::from(*id));
            variable.is_some_and(|variable| variable.kind != VariableKind::Constant)
        };

        let value = match operand {
            Operand::Literal(_) => None,
            Operand::Variable(_) => self.after.script.value(operand).ok(),
        };
        let meaning = variable
            .zip(value)
            .map(|(id, value)| self.meaning(id, value));

        Term {
            name: self.session.phrasing.value(operand, other),
            variable: variable.filter(changes),
            value,
            text: meaning.unwrap_or_default(),
        }
    }

    /// Previews the moment that a game has arrived at.
    fn place(&self, game: &Game, length: usize) -> Place {
        if let Some(id) = game.segment() {
            let mut title = self.session.place_name(id);
            if game.scene() != self.before.scene() {
                title = format!("{} · {title}", game.scene());
            }
            return self.segment_place(title, id, length);
        }

        let line = match game.pending(&self.session.data) {
            Pending::Choice(choices) if is_missing(game, &choices) => "does not run yet".to_owned(),
            Pending::Choice(_) if game.battle().is_some() => {
                game.battle().map(battle_text).unwrap_or_default()
            }
            Pending::Choice(choices) => {
                let choices: Vec<_> = choices.iter().map(ToString::to_string).collect();
                format!("waits for the player: {}", choices.join(", "))
            }
            Pending::Fault(fault) => fault.to_string(),
            Pending::Nothing => String::new(),
        };
        Place {
            title: game.scene().to_string(),
            lines: vec![line],
        }
    }

    fn segment_place(&self, title: String, id: usize, length: usize) -> Place {
        let Some(segment) = self.session.data.script.segments().get(id) else {
            return Place {
                title,
                lines: vec!["does not exist".to_owned()],
            };
        };

        let mut lines: Vec<_> = self
            .session
            .phrasing
            .lines(&self.session.parts(id))
            .into_iter()
            .map(|line| self.session.line_text(line))
            .collect();

        match segment.transfer {
            Transfer::None => lines.extend(self.branch_lines(segment)),
            Transfer::Call(group) => {
                lines.push(format!("call {}", self.session.group_name(group)));
                lines.extend(self.branch_lines(segment));
            }
            Transfer::Jump(group) => {
                lines.push(format!("jump to {}", self.session.group_name(group)))
            }
            Transfer::Return => lines.push("return".to_owned()),
            Transfer::Scene(route) | Transfer::SpecialScene { route, .. } => {
                lines.push(format!(
                    "leave for {}",
                    self.session.phrasing.route(segment.group, route)
                ));
            }
        }

        if lines.len() > length {
            lines.truncate(length);
            lines.push("…".to_owned());
        }
        Place { title, lines }
    }

    fn branch_lines(&self, segment: &Segment) -> Vec<String> {
        let fallback = segment.fallback();
        let conditions = segment.branches.iter().filter_map(|branch| {
            let condition = self.condition(branch.condition?);
            let condition = self.session.phrasing.condition(condition);
            Some(format!("if {condition} → +{}", branch.offset))
        });
        let fallback = fallback.map(|position| format!("→ +{}", segment.branches[position].offset));

        conditions.chain(fallback).collect()
    }

    // What happens here

    fn lines(&self) -> Vec<Shown> {
        let Some(id) = self.record.segment else {
            return Vec::new();
        };

        let mut game = self.before.clone();
        let mut replies = 0..;
        self.session
            .phrasing
            .lines(&self.session.parts(id))
            .into_iter()
            .map(|line| match line {
                Line::Speaker(text) => Shown::Speaker { text },
                Line::Text(text) => Shown::Text { text },
                Line::Choose(text) => Shown::Choose { text },
                Line::Choice(text) => Shown::Reply {
                    text,
                    picked: replies.next().map(Choice::Reply) == self.record.choice,
                },
                Line::Cutscene { id, .. } => Shown::Cutscene {
                    id,
                    text: self.session.cutscene_name(id),
                },
                Line::Direction(text) => Shown::Command {
                    text,
                    change: String::new(),
                },
                Line::Command(command) => Shown::Command {
                    change: self.run(&mut game, &command),
                    text: self.session.phrasing.command(&command),
                },
            })
            .collect()
    }

    /// Finds which lines are on screen.
    fn page(&self) -> Range<usize> {
        let session = self.session;
        let (Some(id), Some(dialogue)) = (self.record.segment, session.shown.dialogue()) else {
            return 0..0;
        };
        if session.showing == Showing::Outdated {
            return 0..0;
        }

        let source = session.data.script.source(self.session.segment(id));
        let page = dialogue.page();
        let [start, end] = [page.start, page.end].map(|end| {
            let parts = TextPart::parse(&source[..end]);
            session.phrasing.lines(&parts).len()
        });

        start..end
    }

    /// Runs a command, and says what it changed.
    fn run(&self, game: &mut Game, command: &Command) -> String {
        let data = &self.session.data;
        let old = target(game, command);
        let mut host = WorldHost::new(data, &mut game.world);
        let result = Engine {
            script: &data.script,
            state: &mut game.script,
            host: &mut host,
        }
        .run(command);

        if let Err(fault) = result {
            return fault.to_string();
        }

        if !host.unhandled.is_empty() {
            return "not carried out yet".to_owned();
        }

        match (old, target(game, command)) {
            (Some(old), Some(new)) if old == new => format!("stays {new}"),
            (Some(old), Some(new)) => format!("{old} → {new}"),
            _ => String::new(),
        }
    }

    // Values behind it

    fn values(&self) -> Vec<Value> {
        let Some(id) = self.record.segment else {
            return Vec::new();
        };

        let owner = self.record.step.map_or(id, |step| step.decider());
        let mut seen = Vec::new();
        let conditions = self
            .session
            .segment(owner)
            .branches
            .iter()
            .filter_map(|branch| branch.condition);

        for comparison in conditions.flat_map(|id| &self.condition(id).comparisons) {
            for operand in [comparison.left, comparison.right] {
                if !seen.contains(&operand) {
                    seen.push(operand);
                }
            }
        }

        seen.into_iter()
            .filter_map(|operand| {
                let Operand::Variable(id) = operand else {
                    return None;
                };
                let variable = self.after.script.variables.get(usize::from(id))?;

                (variable.kind != VariableKind::Constant).then(|| Value {
                    id,
                    name: self.session.phrasing.operand(operand),
                    value: variable.value.into(),
                    text: self.meaning(id, variable.value.into()),
                    source: self.source(id),
                })
            })
            .collect()
    }

    /// Finds where a variable received its current value.
    pub(crate) fn source(&self, variable: u16) -> Link {
        let position = self.session.position;
        let records = self.session.history.records();
        let asked = self.record.segment.is_some_and(|id| {
            self.session.parts(id).iter().any(|part| {
                matches!(part, TextPart::ChoiceStart { result, .. }
                    if *result == Operand::Variable(variable))
            })
        });
        if asked {
            return Link {
                at: None,
                text: match self.record.choice {
                    Some(_) => "chosen by the player",
                    None => "the player decides this now",
                }
                .to_owned(),
            };
        }

        let written = (0..=position)
            .rev()
            .find(|at| records[*at].writes.contains(&variable));
        let target = Target::Variable { id: variable };
        let edited = self.session.history.last_edit(target, position);
        // What was changed by hand at the same moment came before.
        let is_edited = edited > written;
        let Some(at) = edited.max(written) else {
            return Link {
                at: None,
                text: "not set since the game started".to_owned(),
            };
        };
        if at == position {
            return Link {
                at: None,
                text: if is_edited {
                    "changed by hand here".to_owned()
                } else {
                    "set here".to_owned()
                },
            };
        }

        let record = &records[at];
        let scene = if record.visit == self.record.visit {
            "in this scene".to_owned()
        } else {
            format!("in {} {}", record.visit + 1, record.scene)
        };
        let place = match (record.segment, record.choice) {
            (Some(id), _) => self.session.place_name(id),
            (None, Some(choice)) => self.choice_text(choice, None),
            (None, None) => String::new(),
        };
        Link {
            at: Some(at),
            text: if is_edited {
                format!("changed by hand {scene}, {place}")
            } else {
                format!("set {scene}, {place}")
            },
        }
    }
}

/// Says what is going on in a battle.
pub(crate) fn situation(battle: &Battle) -> String {
    if let Some(outcome) = battle.outcome {
        return format!("The battle has ended: {outcome:?}");
    }

    match battle.event {
        Some(event) => format!("Shows event {}", event.kind),
        None if battle.melee != Melee::None => "The crews fight".to_owned(),
        None => "The fleets fight".to_owned(),
    }
}

/// Says how a battle is going.
fn battle_text(battle: &Battle) -> String {
    let situation = situation(battle);
    if battle.outcome.is_some() {
        return situation;
    }

    let board = &battle.board;
    let ships: Vec<_> = board
        .vessels
        .iter()
        .flatten()
        .map(|vessel| vessel.health[0].to_string())
        .collect();
    format!(
        "{situation} · power {} of {} · durability {}",
        board.gauge[0],
        board.gauge[1],
        ships.join(", ")
    )
}

/// Tells whether a game is in a scene that can only be left.
fn is_missing(game: &Game, choices: &[Choice]) -> bool {
    !game.is_live()
        && choices
            .iter()
            .all(|choice| matches!(choice, Choice::Back | Choice::Skip))
}

/// Reads what a command writes to, if it writes a single value.
fn target(game: &Game, command: &Command) -> Option<i32> {
    if let Some(target) = command.target() {
        return game.script.value(target).ok();
    }

    match command {
        Command::WriteTable {
            table, row, column, ..
        } => {
            let row = game.script.value(*row).ok()?;
            let column = game.script.value(*column).ok()?;
            Some(game.world.table(*table).get(row, column).into())
        }
        Command::SetParameter { index, .. } => {
            game.script.parameters.get(*index).copied().map(i32::from)
        }
        _ => None,
    }
}
