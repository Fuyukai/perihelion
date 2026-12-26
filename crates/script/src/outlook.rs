use std::collections::{HashMap, HashSet};

use crate::{
    Command, Comparison, Condition, Join, Operand, Script, Segment, Site, SitePart, TextPart,
    Transfer,
};

/// States to look at for each option before giving up.
const LIMIT: usize = 20_000;

/// Calls inside of each other that are followed.
const MAX_DEPTH: usize = 16;

/// What each option of a choice can change until the next choice, or until the scene ends.
#[derive(Debug, Clone)]
pub struct Outlook {
    /// The changes that not all options have in common, for each option.
    pub options: Vec<Vec<Change>>,
    /// Whether every way onward was followed to its end.
    pub is_complete: bool,
}

/// Something that a script changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The places that do it, at least one of which is passed if it is certain.
    pub sites: Vec<Site>,
    /// What it does.
    pub command: Command,
    /// Whether it happens on every way onward, whatever else is checked or chosen.
    pub is_certain: bool,
}

/// A moment while following a script.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Moment {
    segment: usize,
    calls: Vec<usize>,
    /// The option that was chosen, as long as its variable still holds it.
    chosen: Option<i32>,
}

/// The ways onward from one option.
#[derive(Debug, Default)]
struct Ways {
    /// Each change, with all segments that make it.
    changes: HashMap<Command, Vec<Site>>,
    /// What follows right after the choice.
    starts: Vec<Moment>,
    nexts: HashMap<Moment, Vec<Moment>>,
    is_complete: bool,
}

impl Script {
    /// Follows every option of the choice in a segment. `calls` are the segments that wait for
    /// the group to return.
    ///
    /// Conditions are only decided if they depend on the choice. Otherwise both ways are followed.
    pub fn outlook(&self, segment: usize, calls: &[usize]) -> Option<Outlook> {
        let parts = TextPart::parse(self.source(self.segments().get(segment)?));
        let result = parts.iter().find_map(|part| match part {
            TextPart::ChoiceStart {
                result: Operand::Variable(result),
                ..
            } => Some(*result),
            _ => None,
        })?;
        let count = parts
            .iter()
            .filter(|part| matches!(part, TextPart::ChoiceEnd))
            .count();

        let follower = Follower {
            script: self,
            result,
        };
        let choices = (0..).take(count).map(|option| Moment {
            segment,
            calls: calls.to_vec(),
            chosen: Some(option),
        });
        let ways: Vec<_> = choices.map(|choice| follower.follow(&choice)).collect();

        let options = ways.iter().map(|own| {
            let differs = |command: &Command| {
                ways.iter()
                    .any(|other| !other.changes.contains_key(command))
            };
            let changes = own.changes.iter().filter(|(command, _)| differs(command));
            let mut changes: Vec<_> = changes
                .map(|(command, sites)| Change {
                    sites: sites.clone(),
                    command: command.clone(),
                    is_certain: own.is_complete && !own.avoids(sites),
                })
                .collect();
            changes.sort_by(|left, right| left.sites.cmp(&right.sites));
            changes
        });

        Some(Outlook {
            options: options.collect(),
            is_complete: ways.iter().all(|ways| ways.is_complete),
        })
    }
}

struct Follower<'script> {
    script: &'script Script,
    /// The variable that receives the selection.
    result: u16,
}

impl Follower<'_> {
    fn follow(&self, choice: &Moment) -> Ways {
        let segment = &self.script.segments()[choice.segment];
        let starts = self.nexts(segment, choice, choice.chosen);
        let mut ways = Ways {
            is_complete: starts.is_some(),
            starts: starts.unwrap_or_default(),
            ..Ways::default()
        };
        let mut waiting = ways.starts.clone();

        while let Some(moment) = waiting.pop() {
            if ways.nexts.contains_key(&moment) {
                continue;
            }
            if ways.nexts.len() == LIMIT {
                ways.is_complete = false;
                break;
            }

            let Some(segment) = self.script.segments().get(moment.segment) else {
                continue;
            };
            let mut chosen = moment.chosen;
            let asks = self.run(segment, &moment, &mut chosen, &mut ways.changes);
            if asks {
                ways.nexts.insert(moment, Vec::new());
                continue;
            }

            let Some(nexts) = self.nexts(segment, &moment, chosen) else {
                ways.is_complete = false;
                break;
            };
            waiting.extend(nexts.iter().cloned());
            ways.nexts.insert(moment, nexts);
        }

        ways
    }

    /// Notes what a segment changes, and forgets the choice once its variable is used again.
    ///
    /// Returns whether the player chooses something in it.
    fn run(
        &self,
        segment: &Segment,
        moment: &Moment,
        chosen: &mut Option<i32>,
        changes: &mut HashMap<Command, Vec<Site>>,
    ) -> bool {
        let parts = TextPart::parse(self.script.source(segment));
        let asks = parts
            .iter()
            .any(|part| matches!(part, TextPart::ChoiceStart { .. }));

        for (position, part) in parts.into_iter().enumerate() {
            if part.target() == Some(Operand::Variable(self.result)) {
                *chosen = match &part {
                    TextPart::Command(Command::Assign { value, .. }) => {
                        self.script.fixed_value(*value)
                    }
                    _ => None,
                };
            }

            let TextPart::Command(command) = part else {
                continue;
            };
            if !command.has_effect() {
                continue;
            }

            let site = Site {
                segment: moment.segment,
                part: SitePart::Text(position),
            };
            let sites = changes.entry(command).or_default();
            if !sites.contains(&site) {
                sites.push(site);
            }
        }

        asks
    }

    /// Returns what can follow, or nothing if the calls are too deep.
    fn nexts(
        &self,
        segment: &Segment,
        moment: &Moment,
        chosen: Option<i32>,
    ) -> Option<Vec<Moment>> {
        let mut calls = moment.calls.clone();
        let enter = |group, calls| {
            let start = self.script.group_start(group);
            let nexts = start.map(|segment| Moment {
                segment,
                calls,
                chosen,
            });
            nexts.into_iter().collect()
        };

        Some(match segment.transfer {
            Transfer::None => self.branches(segment, &calls, chosen),
            Transfer::Call(_) if calls.len() >= MAX_DEPTH => return None,
            Transfer::Call(group) => {
                calls.push(moment.segment);
                enter(group, calls)
            }
            Transfer::Jump(group) => enter(group, calls),
            Transfer::Return => match calls.pop() {
                Some(caller) => self.branches(&self.script.segments()[caller], &calls, chosen),
                None => Vec::new(),
            },
            Transfer::Scene(_) | Transfer::SpecialScene { .. } => Vec::new(),
        })
    }

    fn branches(&self, owner: &Segment, calls: &[usize], chosen: Option<i32>) -> Vec<Moment> {
        let Some(start) = self.script.group_start(owner.group) else {
            return Vec::new();
        };
        let mut taken = Vec::new();
        let mut can_fall_back = true;

        for branch in &owner.branches {
            let Some(condition) = branch.condition else {
                continue;
            };

            let [holds, fails] = self.judge(&self.script.conditions()[condition], chosen);
            if holds {
                taken.push(branch);
            }
            if !fails {
                can_fall_back = false;
                break;
            }
        }
        if can_fall_back {
            taken.extend(owner.fallback().map(|position| &owner.branches[position]));
        }

        taken
            .into_iter()
            .map(|branch| Moment {
                segment: start.wrapping_add_signed(branch.offset.into()),
                calls: calls.to_vec(),
                chosen,
            })
            .collect()
    }

    /// Tells whether a condition can hold, and whether it can fail.
    fn judge(&self, condition: &Condition, chosen: Option<i32>) -> [bool; 2] {
        let [mut can_hold, mut can_fail] = [false; 2];

        for comparison in &condition.comparisons {
            let [holds, fails] = self.compare(comparison, chosen);
            let goes_on = match comparison.join {
                Join::Last => {
                    can_hold |= holds;
                    can_fail |= fails;
                    false
                }
                Join::Or => {
                    can_hold |= holds;
                    fails
                }
                Join::And => {
                    can_fail |= fails;
                    holds
                }
                Join::Discard => true,
            };
            if !goes_on {
                return [can_hold, can_fail];
            }
        }

        [can_hold, true]
    }

    fn compare(&self, comparison: &Comparison, chosen: Option<i32>) -> [bool; 2] {
        let value = |operand| {
            if operand == Operand::Variable(self.result) {
                return chosen;
            }
            self.script.fixed_value(operand)
        };

        match (value(comparison.left), value(comparison.right)) {
            (Some(left), Some(right)) => {
                let holds = comparison.relation.compare(left, right);
                [holds, !holds]
            }
            _ => [true, true],
        }
    }
}

impl Ways {
    /// Tells whether the script can end without passing any of some places.
    fn avoids(&self, sites: &[Site]) -> bool {
        let mut seen = HashSet::new();
        let mut waiting: Vec<_> = self.starts.iter().collect();

        while let Some(moment) = waiting.pop() {
            let makes_change = sites.iter().any(|site| site.segment == moment.segment);
            if makes_change || !seen.insert(moment) {
                continue;
            }

            match self.nexts.get(moment) {
                Some(nexts) if !nexts.is_empty() => waiting.extend(nexts),
                _ => return true,
            }
        }

        false
    }
}
