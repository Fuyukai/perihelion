//! What the options of a choice lead to, and what could have made a condition hold.

use perihelion_script::{
    BinaryOp, Change, Command, Comparison, Operand, ScriptState, Site, SitePart, Table, TextPart,
};
use serde::Serialize;

use crate::{Session, reference::Mention, state::SCRATCH};

/// Changes of one option that the page gets at once.
const CHANGES: usize = 12;

/// Places that could have made a condition hold that the page gets at once.
const REMEDIES: usize = 6;

/// The variables that say how far the story has come.
const POSITION: [&str; 5] = [
    "PS_PART",
    "PS_CHAPTER",
    "PS_CN_EV_STEP",
    "PS_EV_FORCE",
    "SF_W_SHINKOU",
];

/// Variables that only steer how something is shown.
const DISPLAY: [&str; 2] = ["PS_NAMEPLATE", "PS_FADEPATTERN"];

/// What only some of the options of a choice change.
#[derive(Debug, Default, Serialize)]
pub struct Consequences {
    changes: Vec<Effect>,
    /// Number of changes that are not listed.
    more: usize,
    /// Changes of how far the story has come.
    position: Vec<Effect>,
    /// Whether some ways onward were too many to follow.
    is_partial: bool,
}

/// One change.
#[derive(Debug, Serialize)]
struct Effect {
    text: String,
    /// Whether it happens whatever else is checked on the way.
    is_certain: bool,
    variable: Option<u16>,
    /// Number of conditions that check it.
    checks: usize,
    /// The places that make it.
    places: Vec<Place>,
}

/// A segment, by its group and its position there.
#[derive(Debug, Serialize)]
struct Place {
    group: u16,
    offset: usize,
}

/// Places that could have made a comparison hold.
#[derive(Debug, Default, Serialize)]
pub struct Remedies {
    places: Vec<Mention>,
    /// Number of places that are not listed.
    more: usize,
}

impl Session {
    /// Lists what each option of the choice in a segment changes that others do not.
    pub(crate) fn consequences(&self, segment: usize, calls: &[usize]) -> Vec<Consequences> {
        let Some(outlook) = self.data.script.outlook(segment, calls) else {
            return Vec::new();
        };
        let is_partial = !outlook.is_complete;

        outlook
            .options
            .into_iter()
            .map(|changes| {
                let lasting = changes.iter().filter(|change| self.lasts(change));
                let (position, mut changes): (Vec<_>, Vec<_>) = lasting
                    .map(|change| (self.is_position(change), self.effect(change)))
                    .partition(|(is_position, _)| *is_position);
                // What is checked most comes first, and cells of tables last.
                changes.sort_by_key(|(_, effect)| {
                    (effect.variable.is_none(), std::cmp::Reverse(effect.checks))
                });

                let more = changes.len().saturating_sub(CHANGES);
                let effects =
                    |list: Vec<(bool, Effect)>| list.into_iter().map(|(_, effect)| effect);
                Consequences {
                    changes: effects(changes).take(CHANGES).collect(),
                    more,
                    position: effects(position).collect(),
                    is_partial,
                }
            })
            .collect()
    }

    /// Lists the places that set a variable so that a failed comparison could hold.
    pub(crate) fn remedies(&self, comparison: &Comparison, state: &ScriptState) -> Remedies {
        let script = &self.data.script;
        let (variable, relation, goal) = match (comparison.left, comparison.right) {
            (Operand::Variable(id), right) if script.fixed_value(right).is_some() => {
                (id, comparison.relation, script.fixed_value(right))
            }
            (left, Operand::Variable(id)) if script.fixed_value(left).is_some() => {
                (id, comparison.relation.reversed(), script.fixed_value(left))
            }
            _ => return Remedies::default(),
        };
        let (Some(goal), Some(uses)) = (goal, self.index.variable(variable)) else {
            return Remedies::default();
        };
        if self.is_scratch(variable) {
            return Remedies::default();
        }

        let now = state.value(Operand::Variable(variable)).unwrap_or_default();
        let target = Operand::Variable(variable);
        let helps = |site: &&Site| {
            self.part(**site).is_none_or(|part| match part {
                TextPart::Command(Command::Assign { value, .. }) => script
                    .fixed_value(value)
                    .is_none_or(|value| relation.compare(value, goal)),
                TextPart::Command(Command::Compute {
                    left, op, right, ..
                }) if left == target => match (op, script.fixed_value(right)) {
                    (BinaryOp::Add, Some(1..)) => relation.is_met_above(now, goal),
                    (BinaryOp::Subtract, Some(1..)) => relation.is_met_below(now, goal),
                    _ => true,
                },
                _ => true,
            })
        };

        let sites: Vec<_> = uses.writes.iter().filter(helps).copied().collect();
        let shown = &sites[..sites.len().min(REMEDIES)];
        Remedies {
            places: self.mentions(shown),
            more: sites.len() - shown.len(),
        }
    }

    /// Returns the element of a segment's text that is at a place, if one is.
    fn part(&self, site: Site) -> Option<TextPart> {
        let SitePart::Text(position) = site.part else {
            return None;
        };
        self.parts(site.segment).into_iter().nth(position)
    }

    /// Tells whether scripts only work something out in a variable, and forget it afterwards.
    fn is_scratch(&self, variable: u16) -> bool {
        let name = self.phrasing.variables.get(variable).unwrap_or_default();
        let Some(uses) = self.index.variable(variable) else {
            return true;
        };

        let sites = [&uses.writes, &uses.tests, &uses.reads];
        let mut groups = sites
            .into_iter()
            .flatten()
            .map(|site| self.segment(site.segment).group);
        let first = groups.next();
        name.starts_with(SCRATCH) || groups.all(|group| Some(group) == first)
    }

    fn lasts(&self, change: &Change) -> bool {
        match change.command.target() {
            Some(Operand::Variable(id)) => !self.is_scratch(id) && !self.is_among(id, &DISPLAY),
            Some(Operand::Literal(_)) => false,
            // The party only lasts for a battle, and the parameters until the next scene.
            None => !matches!(
                change.command,
                Command::SetParameter { .. }
                    | Command::QueueBattleEffect(_)
                    | Command::CopyPartyRow { .. }
                    | Command::WriteTable {
                        table: Table::Party,
                        ..
                    }
            ),
        }
    }

    fn is_position(&self, change: &Change) -> bool {
        let Some(Operand::Variable(id)) = change.command.target() else {
            return false;
        };
        self.is_among(id, &POSITION)
    }

    fn is_among(&self, variable: u16, names: &[&str]) -> bool {
        let name = self.phrasing.variables.get(variable);
        name.is_some_and(|name| names.contains(&name))
    }

    fn effect(&self, change: &Change) -> Effect {
        let variable = match change.command.target() {
            Some(Operand::Variable(id)) => Some(id),
            _ => None,
        };
        let uses = variable.and_then(|id| self.index.variable(id));

        Effect {
            text: self.phrasing.command(&change.command),
            is_certain: change.is_certain,
            variable,
            checks: uses.map_or(0, |uses| uses.tests.len()),
            places: change
                .sites
                .iter()
                .map(|site| Place {
                    group: self.segment(site.segment).group,
                    offset: self.offset(site.segment),
                })
                .collect(),
        }
    }
}
