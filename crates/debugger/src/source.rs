//! How the player gets the blueprints of ships and what goes into them.

use std::collections::{BTreeMap, HashMap};

use perihelion_game::Game;
use perihelion_script::{
    Command, Comparison, Condition, Join, Line, Operand, Relation, Requirement, Site, SitePart,
    Table, TextPart,
};
use serde::Serialize;

use crate::{Session, state::SCRATCH};

/// The kinds of blueprints, with the tables that hold them.
pub(crate) const KINDS: [(&str, Table); 4] = [
    ("Ships", Table::Ship),
    ("Fighters", Table::Cv),
    ("Modules", Table::Module),
    ("Weapons", Table::Weapon),
];

/// End of the name of the column that says whether the player has something.
const HOLD: &str = "_HOLD";

/// Callers that are followed back from a place.
const MAX_CALLERS: usize = 8;

/// Something that can be built, and where it comes from.
#[derive(Debug, Serialize)]
pub(crate) struct Blueprint {
    pub(crate) row: i32,
    pub(crate) name: String,
    /// 0 if the player does not have it, 1 while a shop sells it, and 2 once it is owned.
    pub(crate) hold: u16,
    pub(crate) ways: Vec<Origin>,
}

/// A place in the scripts that gives something, or lets a shop sell it.
#[derive(Debug, Serialize)]
pub(crate) struct Origin {
    is_sold: bool,
    #[serde(flatten)]
    place: Place,
}

/// A place in the scripts, and what has to be the case on the way there.
#[derive(Debug, Serialize)]
pub(crate) struct Place {
    group: u16,
    offset: usize,
    name: String,
    needs: Vec<Need>,
    /// Whether the scripts that were looked at lead there from their start.
    is_reached: bool,
    /// Number of groups that can lead there, if that is where the search for conditions ends.
    callers: usize,
}

/// Something that has to be the case on every way to a place.
#[derive(Debug, Serialize)]
struct Need {
    text: String,
    /// Whether the player chooses it.
    is_choice: bool,
    /// Whether it is the case now, if that is known.
    holds: Option<bool>,
}

impl Place {
    /// Tells whether everything that has to be the case on the way there is the case.
    pub(crate) fn is_open(&self) -> bool {
        let is_met = |need: &Need| need.is_choice || need.holds == Some(true);
        self.is_reached && self.needs.iter().all(is_met)
    }
}

/// What the scripts say about the way to a segment, whatever the state of the game.
#[derive(Debug)]
pub(crate) struct Approach {
    demands: Vec<Demand>,
    is_reached: bool,
    callers: usize,
}

/// Something that the scripts ask for on the way to a segment.
#[derive(Debug)]
struct Demand {
    text: String,
    check: Check,
}

#[derive(Debug, Clone, Copy)]
enum Check {
    /// The player chooses it.
    Choice,
    /// It depends on a working variable, and what that will hold is not known.
    Unknown,
    /// A condition has to hold or to fail.
    Condition { id: usize, expected: bool },
}

impl Session {
    /// Lists everything of one kind that has a name or a source, with all places that it comes from.
    pub(crate) fn blueprints(&self, table: Table, game: &Game) -> Vec<Blueprint> {
        let mut origins: BTreeMap<i32, Vec<(Site, bool)>> = BTreeMap::new();
        let mut column = None;

        for (cell, uses) in self.index.cells() {
            let names = &self.phrasing.columns;
            let name = cell.column.and_then(|column| names.get(cell.table, column));
            if cell.table != table || !name.is_some_and(|name| name.ends_with(HOLD)) {
                continue;
            }

            column = cell.column;
            let Some(row) = cell.row else {
                continue;
            };
            for site in &uses.writes {
                if let Some(value @ 1..) = self.written(*site) {
                    origins.entry(row).or_default().push((*site, value == 1));
                }
            }
        }

        let cells = game.world.table(table);
        let rows = (1..cells.rows()).filter_map(|row| i32::try_from(row).ok());
        rows.filter_map(|row| {
            let mut sites = origins.remove(&row).unwrap_or_default();
            sites.sort_unstable();
            // Without names, rows that nothing leads to cannot be told from unused ones.
            let name = match self.phrasing.row(table, row) {
                Some(name) => name.to_owned(),
                None if sites.is_empty() => return None,
                None => format!("{table:?} {row}"),
            };

            Some(Blueprint {
                row,
                name,
                hold: column.map_or(0, |column| cells.get(row, column)),
                ways: sites
                    .into_iter()
                    .map(|(site, is_sold)| Origin {
                        is_sold,
                        place: self.place(site.segment, game),
                    })
                    .collect(),
            })
        })
        .collect()
    }

    /// Returns the number that a command writes to a table, if it is always the same.
    fn written(&self, site: Site) -> Option<i32> {
        let SitePart::Text(position) = site.part else {
            return None;
        };
        match self.parts(site.segment).into_iter().nth(position)? {
            TextPart::Command(Command::WriteTable { value, .. }) => {
                self.data.script.fixed_value(value)
            }
            _ => None,
        }
    }

    /// Describes a segment, and the conditions that lead to it.
    pub(crate) fn place(&self, target: usize, game: &Game) -> Place {
        let mut approaches = self.approaches.borrow_mut();
        let approach = approaches
            .entry(target)
            .or_insert_with(|| self.approach(target));

        let group = self.segment(target).group;
        Place {
            group,
            offset: self.offset(target),
            name: self.group_name(group),
            needs: approach
                .demands
                .iter()
                .map(|demand| self.need(demand, game))
                .collect(),
            is_reached: approach.is_reached,
            callers: approach.callers,
        }
    }

    /// Finds the conditions that lead to a segment.
    fn approach(&self, target: usize) -> Approach {
        let mut segment = target;
        let mut required = Vec::new();
        let mut callers = 0;
        let mut is_reached = true;

        for _ in 0..MAX_CALLERS {
            let Some(mut own) = self.data.script.requirements(segment) else {
                is_reached = false;
                break;
            };
            own.append(&mut required);
            required = own;

            let sites = self.index.callers(self.segment(segment).group);
            callers = sites.len();
            let [caller] = sites else {
                break;
            };
            segment = caller.segment;
        }

        Approach {
            demands: self.demands(&required),
            is_reached,
            callers,
        }
    }

    fn demands(&self, required: &[Requirement]) -> Vec<Demand> {
        let conditions = |requirement: &Requirement| {
            let branches = &self.segment(requirement.owner).branches;
            let taken = branches[requirement.branch].condition;
            let before = match taken {
                Some(_) => &branches[..requirement.branch],
                None => branches.as_slice(),
            };
            let failed: Vec<_> = before
                .iter()
                .filter_map(|branch| branch.condition)
                .collect();
            (taken, failed)
        };
        let condition = |id: usize| &self.data.script.conditions()[id];

        // What cannot hold because of a value that is needed anyway does not have to be ruled out.
        let settled: Vec<_> = required
            .iter()
            .filter_map(|requirement| conditions(requirement).0)
            .flat_map(|id| settled_by(condition(id)))
            .filter(|(variable, _)| match variable {
                Operand::Variable(id) => !self.is_working(*id),
                Operand::Literal(_) => false,
            })
            .collect();

        let mut demands = Vec::new();
        for requirement in required {
            if let Some(options) = self.data.script.options_for(*requirement) {
                demands.push(Demand {
                    text: self.options_text(requirement.owner, &options),
                    check: Check::Choice,
                });
                continue;
            }

            let (taken, failed) = conditions(requirement);
            let own = taken.map(|id| settled_by(condition(id)));
            let own = own.unwrap_or_default();
            let failed = failed
                .into_iter()
                .filter(|id| {
                    !is_ruled_out(condition(*id), &settled) && !is_ruled_out(condition(*id), &own)
                })
                .map(|id| (id, false));
            for (id, expected) in failed.chain(taken.map(|id| (id, true))) {
                demands.push(self.demand(requirement.owner, id, expected));
            }
        }

        demands.dedup_by(|one, other| one.text == other.text);
        demands
    }

    /// Describes a condition that a segment checks, and that has to hold or to fail.
    fn demand(&self, owner: usize, id: usize, expected: bool) -> Demand {
        let condition = &self.data.script.conditions()[id];
        let text = self.condition_text(owner, condition);
        // What a working variable will hold at that point is not known.
        let is_known = condition
            .comparisons
            .iter()
            .flat_map(|comparison| [comparison.left, comparison.right])
            .all(|operand| match operand {
                Operand::Variable(id) => !self.is_working(id),
                Operand::Literal(_) => true,
            });

        Demand {
            text: if expected {
                text
            } else {
                format!("not ({text})")
            },
            check: if is_known {
                Check::Condition { id, expected }
            } else {
                Check::Unknown
            },
        }
    }

    /// Compares something that scripts ask for with the state of the game.
    fn need(&self, demand: &Demand, game: &Game) -> Need {
        let holds = match demand.check {
            Check::Choice | Check::Unknown => None,
            Check::Condition { id, expected } => {
                let verdict = self.data.script.conditions()[id].judge(&game.script);
                verdict.ok().map(|verdict| verdict.holds == expected)
            }
        };

        Need {
            text: demand.text.clone(),
            is_choice: matches!(demand.check, Check::Choice),
            holds,
        }
    }

    fn is_working(&self, variable: u16) -> bool {
        let name = self.phrasing.variables.get(variable);
        name.is_some_and(|name| name.starts_with(SCRATCH))
    }

    /// Describes a condition, with the names of the things whose numbers it compares.
    ///
    /// Working variables are replaced by the table cell that the segment has read into them.
    fn condition_text(&self, owner: usize, condition: &Condition) -> String {
        let mut cells = HashMap::new();
        for part in self.parts(owner) {
            let TextPart::Command(command) = part else {
                continue;
            };
            if let Command::ReadTable { target, column, .. } = command
                && let Operand::Variable(id) = target
                && self.is_working(id)
                && let Some((_, cell)) = self.phrasing.command(&command).split_once(" = ")
            {
                cells.insert(target, (cell.to_owned(), column));
            }
        }

        let mut text = condition.describe(|operand, other| {
            if let Some((cell, _)) = cells.get(&operand) {
                return cell.clone();
            }
            let owner = cells.get(&other).map_or(other, |(_, column)| *column);
            self.phrasing.value(operand, owner)
        });

        let names: Vec<_> = condition
            .comparisons
            .iter()
            .filter_map(|comparison| {
                let script = &self.data.script;
                self.phrasing
                    .value_name(script, comparison.left, comparison.right)
            })
            .collect();
        if !names.is_empty() {
            text.push_str(&format!(" ({})", names.join(", ")));
        }
        text
    }

    fn options_text(&self, segment: usize, options: &[usize]) -> String {
        let lines = self.phrasing.lines(&self.parts(segment));
        let texts = lines.into_iter().filter_map(|line| match line {
            Line::Choice(text) => Some(format!("“{}”", text.trim())),
            _ => None,
        });
        let texts: Vec<_> = texts
            .enumerate()
            .filter(|(option, _)| options.contains(option))
            .map(|(_, text)| text)
            .collect();
        format!("choose {}", texts.join(" or "))
    }
}

/// Returns the variables that have a certain value once a condition holds, with that value.
fn settled_by(condition: &Condition) -> Vec<(Operand, Operand)> {
    let comparisons = &condition.comparisons;
    if comparisons
        .iter()
        .any(|comparison| comparison.join == Join::Or)
    {
        return Vec::new();
    }

    comparisons
        .iter()
        .filter(|comparison| comparison.relation == Relation::Equal)
        .map(|comparison| (comparison.left, comparison.right))
        .collect()
}

/// Tells whether some values keep a condition from holding.
fn is_ruled_out(condition: &Condition, settled: &[(Operand, Operand)]) -> bool {
    let comparisons = &condition.comparisons;
    let fails = |comparison: &Comparison| {
        settled.iter().any(|(variable, value)| {
            let (Operand::Literal(value), Operand::Literal(right)) = (value, comparison.right)
            else {
                return false;
            };
            comparison.left == *variable && !comparison.relation.compare(*value, right)
        })
    };

    if comparisons
        .iter()
        .any(|comparison| comparison.join == Join::Or)
    {
        comparisons.iter().all(fails)
    } else {
        comparisons.iter().any(fails)
    }
}
