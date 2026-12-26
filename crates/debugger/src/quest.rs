//! Quests and other side content, with the places in the scripts where each stage happens.

use std::sync::LazyLock;

use perihelion_game::Game;
use perihelion_script::{Command, Operand, TextPart};
use serde::{Deserialize, Serialize};

use crate::{Session, source::Place};

/// All quests, by kind.
pub(crate) static CHAPTERS: LazyLock<Vec<Chapter>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../quests.json")).expect("the list of quests is valid")
});

/// Quests of one kind.
#[derive(Debug, Deserialize)]
pub(crate) struct Chapter {
    pub(crate) kind: String,
    pub(crate) quests: Vec<Entry>,
}

/// A quest as it is written in the list.
#[derive(Debug, Deserialize)]
pub(crate) struct Entry {
    title: String,
    summary: String,
    stages: Vec<Step>,
}

impl Entry {
    /// Returns everything that the list says about the quest.
    pub(crate) fn texts(&self) -> impl Iterator<Item = &str> {
        let stages = self.stages.iter().map(|stage| stage.text.as_str());
        [self.title.as_str(), self.summary.as_str()]
            .into_iter()
            .chain(stages)
    }

    /// Tells whether a stage is one of several of which only one happens.
    fn is_alternative(&self, number: usize) -> bool {
        let stages = self.stages[number..].iter().take(2);
        let mut marks = stages.map(|stage| stage.is_alternative);
        marks.any(|mark| mark)
    }
}

#[derive(Debug, Deserialize)]
struct Step {
    text: String,
    /// Groups and positions in them. Any of these places will do.
    at: Vec<(u16, usize)>,
    /// The command there that records the stage, as listings show it.
    sets: Option<String>,
    /// Whether this happens instead of the stage before.
    #[serde(default, rename = "or")]
    is_alternative: bool,
}

/// A quest, compared with the state of the game.
#[derive(Debug, Serialize)]
pub(crate) struct Quest {
    title: &'static str,
    summary: &'static str,
    stages: Vec<Stage>,
}

#[derive(Debug, Serialize)]
struct Stage {
    text: &'static str,
    is_alternative: bool,
    /// Whether the state of the game shows that this has happened.
    is_done: bool,
    places: Vec<Place>,
}

/// What a stage sets, and what is there now.
struct Goal {
    /// The variable or the table cell.
    target: &'static str,
    value: i32,
    now: i32,
}

impl Session {
    /// Compares a quest with the state of the game.
    pub(crate) fn quest(&self, entry: &'static Entry, game: &Game) -> Quest {
        let goals: Vec<_> = entry
            .stages
            .iter()
            .map(|step| self.goal(step, game))
            .collect();

        let stages = entry.stages.iter().enumerate();
        Quest {
            title: &entry.title,
            summary: &entry.summary,
            stages: stages
                .map(|(number, step)| Stage {
                    text: &step.text,
                    is_alternative: step.is_alternative,
                    is_done: is_done(entry, &goals, number),
                    places: self
                        .places(step)
                        .map(|segment| self.place(segment, game))
                        .collect(),
                })
                .collect(),
        }
    }

    /// Returns the segments where a stage happens.
    fn places(&self, step: &'static Step) -> impl Iterator<Item = usize> {
        let script = &self.data.script;
        step.at.iter().filter_map(|&(group, offset)| {
            let segment = script.group_start(group)? + offset;
            let found = script.segments().get(segment)?;
            (found.group == group).then_some(segment)
        })
    }

    fn goal(&self, step: &'static Step, game: &Game) -> Option<Goal> {
        let text = step.sets.as_deref()?;
        let (target, _) = text.split_once(" = ")?;
        let segment = self.places(step).next()?;
        let command = self
            .parts(segment)
            .into_iter()
            .find_map(|part| match part {
                TextPart::Command(command) if self.phrasing.command(&command) == text => {
                    Some(command)
                }
                _ => None,
            })?;

        let script = &self.data.script;
        let (value, now) = match command {
            Command::Assign {
                target: target @ Operand::Variable(_),
                value,
            } => (value, game.script.value(target).ok()?),
            Command::WriteTable {
                value,
                table,
                row,
                column,
            } => {
                let cells = game.world.table(table);
                let row = script.fixed_value(row)?;
                (value, cells.get(row, script.fixed_value(column)?).into())
            }
            _ => return None,
        };

        Some(Goal {
            target,
            value: script.fixed_value(value)?,
            now,
        })
    }
}

/// Tells whether a stage has certainly happened, given what each stage sets.
fn is_done(entry: &Entry, goals: &[Option<Goal>], number: usize) -> bool {
    let Some(goal) = &goals[number] else {
        return false;
    };
    let related = || {
        let others = goals.iter().enumerate();
        others
            .filter(|(other, _)| *other != number)
            .filter_map(|(other, found)| Some((other, found.as_ref()?)))
            .filter(|(_, found)| found.target == goal.target)
    };

    if goal.now == goal.value {
        return related().all(|(_, found)| found.value != goal.value);
    }

    // A later stage has happened, but which of several ways led to it is not recorded.
    if goal.now < goal.value || entry.is_alternative(number) {
        return false;
    }
    related().all(|(other, found)| {
        let is_other_way = other < number && entry.is_alternative(other);
        !(is_other_way && found.value == goal.now)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns which stages count as done, for stages that all set one variable.
    fn done(stages: &[(i32, bool)], now: i32) -> Vec<bool> {
        let steps = stages.iter().map(|(_, is_alternative)| Step {
            text: String::new(),
            at: Vec::new(),
            sets: None,
            is_alternative: *is_alternative,
        });
        let entry = Entry {
            title: String::new(),
            summary: String::new(),
            stages: steps.collect(),
        };

        let goals = stages.iter().map(|(value, _)| {
            Some(Goal {
                target: "variable",
                value: *value,
                now,
            })
        });
        let goals: Vec<_> = goals.collect();
        (0..stages.len())
            .map(|number| is_done(&entry, &goals, number))
            .collect()
    }

    #[test]
    fn later_stages_include_earlier_ones() {
        let stages = [(1, false), (2, false), (3, false)];

        assert_eq!(done(&stages, 0), [false, false, false]);
        assert_eq!(done(&stages, 2), [true, true, false]);
    }

    #[test]
    fn only_the_way_taken_is_done() {
        // The second way ends the quest with a higher number than the first way ever reaches.
        let stages = [(1, false), (3, true), (2, false)];

        assert_eq!(done(&stages, 1), [true, false, false]);
        assert_eq!(done(&stages, 3), [false, true, false]);
        assert_eq!(done(&stages, 2), [false, false, true]);
    }

    #[test]
    fn stages_that_set_the_same_are_left_open() {
        assert_eq!(done(&[(1, false), (1, true)], 1), [false, false]);
    }
}
