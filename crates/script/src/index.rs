use std::collections::HashMap;

use crate::{Command, Operand, Script, Segment, Table, TextPart, Transfer, VariableKind};

/// A place in a script that uses something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Site {
    /// Number of the segment.
    pub segment: usize,
    /// Which part of the segment it is.
    pub part: SitePart,
}

/// A part of a segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SitePart {
    /// Position among the elements that [`TextPart::parse`] returns.
    Text(usize),
    /// Position of a branch, whose condition uses it.
    Branch(usize),
    /// The call or jump at the end.
    Transfer,
}

/// Every place that uses a certain thing, in the order of the segments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Uses {
    /// Where it is set.
    pub writes: Vec<Site>,
    /// Where a condition compares it.
    pub tests: Vec<Site>,
    /// Where a command or a text uses its value.
    pub reads: Vec<Site>,
}

/// A cell of a table, as far as it is known without running the script.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cell {
    /// Table.
    pub table: Table,
    /// Row, or nothing if the script works it out.
    pub row: Option<i32>,
    /// Column, or nothing if the script works it out or uses the whole row.
    pub column: Option<i32>,
}

/// Where scripts use each variable and table cell, and what calls each group.
#[derive(Debug, Clone)]
pub struct Index {
    variables: Vec<Uses>,
    cells: HashMap<Cell, Uses>,
    callers: Vec<Vec<Site>>,
}

impl Index {
    /// Looks through all segments of a script.
    pub fn new(script: &Script) -> Self {
        let mut index = Self {
            variables: vec![Uses::default(); script.variables().len()],
            cells: HashMap::new(),
            callers: vec![Vec::new(); script.group_count()],
        };

        for (id, segment) in script.segments().iter().enumerate() {
            index.add_text(script, id, segment);
            index.add_transfer(id, segment);
            index.add_branches(script, id, segment);
        }

        index
    }

    /// Returns where a variable is used.
    pub fn variable(&self, id: u16) -> Option<&Uses> {
        self.variables.get(usize::from(id))
    }

    /// Returns every table cell that scripts use, and where.
    pub fn cells(&self) -> impl Iterator<Item = (&Cell, &Uses)> {
        self.cells.iter()
    }

    /// Returns the segments that call a group or jump to it.
    pub fn callers(&self, group: u16) -> &[Site] {
        self.callers
            .get(usize::from(group))
            .map_or(&[], Vec::as_slice)
    }

    fn add_text(&mut self, script: &Script, id: usize, segment: &Segment) {
        let parts = TextPart::parse(script.source(segment));

        for (position, part) in parts.iter().enumerate() {
            let site = Site {
                segment: id,
                part: SitePart::Text(position),
            };

            if let Some(target) = part.target() {
                self.add(target, |uses| &mut uses.writes, site);
            }
            for operand in part.sources() {
                self.add(operand, |uses| &mut uses.reads, site);
            }

            let TextPart::Command(command) = part else {
                continue;
            };
            for (cell, writes) in script.cells(command) {
                let uses = self.cells.entry(cell).or_default();
                let sites = if writes {
                    &mut uses.writes
                } else {
                    &mut uses.reads
                };
                sites.push(site);
            }
        }
    }

    fn add_transfer(&mut self, id: usize, segment: &Segment) {
        let (Transfer::Call(group) | Transfer::Jump(group)) = segment.transfer else {
            return;
        };

        if let Some(callers) = self.callers.get_mut(usize::from(group)) {
            callers.push(Site {
                segment: id,
                part: SitePart::Transfer,
            });
        }
    }

    fn add_branches(&mut self, script: &Script, id: usize, segment: &Segment) {
        if !segment.transfer.reaches_branches() {
            return;
        }

        for (position, branch) in segment.branches.iter().enumerate() {
            let Some(condition) = branch.condition else {
                continue;
            };

            let site = Site {
                segment: id,
                part: SitePart::Branch(position),
            };
            for comparison in &script.conditions()[condition].comparisons {
                for operand in [comparison.left, comparison.right] {
                    self.add(operand, |uses| &mut uses.tests, site);
                }
            }
        }
    }

    /// Notes a use once, even if the same part uses the variable several times.
    fn add(&mut self, operand: Operand, list: impl Fn(&mut Uses) -> &mut Vec<Site>, site: Site) {
        let Operand::Variable(id) = operand else {
            return;
        };
        let Some(uses) = self.variables.get_mut(usize::from(id)) else {
            return;
        };

        let sites = list(uses);
        if sites.last() != Some(&site) {
            sites.push(site);
        }
    }
}

impl Script {
    /// Returns the value of an operand that is the same whenever the script runs.
    pub fn fixed_value(&self, operand: Operand) -> Option<i32> {
        match operand {
            Operand::Literal(value) => Some(value),
            Operand::Variable(id) => self
                .variables()
                .get(usize::from(id))
                .filter(|variable| variable.kind == VariableKind::Constant)
                .map(|variable| variable.value.into()),
        }
    }

    /// Returns the table cells that a command uses, and whether it writes them.
    fn cells(&self, command: &Command) -> Vec<(Cell, bool)> {
        let cell = |table, row, column| Cell {
            table,
            row: self.fixed_value(row),
            column: self.fixed_value(column),
        };
        let party = |row| Cell {
            table: Table::Party,
            row: self.fixed_value(row),
            column: None,
        };

        match *command {
            Command::ReadTable {
                table, row, column, ..
            } => vec![(cell(table, row, column), false)],
            Command::WriteTable {
                table, row, column, ..
            } => vec![(cell(table, row, column), true)],
            Command::CopyPartyRow { from, to } => vec![(party(from), false), (party(to), true)],
            _ => Vec::new(),
        }
    }
}
