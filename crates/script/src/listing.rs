use std::fmt::{self, Display, Formatter};

use crate::{Line, Phrasing, Script, Segment, TextPart, Transfer};

/// A readable listing of one script group.
#[derive(Debug, Clone, Copy)]
pub struct Listing<'script> {
    script: &'script Script,
    phrasing: &'script Phrasing,
    group: u16,
}

impl<'script> Listing<'script> {
    /// Prepares the listing of a group.
    pub const fn new(script: &'script Script, phrasing: &'script Phrasing, group: u16) -> Self {
        Self {
            script,
            phrasing,
            group,
        }
    }

    fn write_segment(&self, f: &mut Formatter<'_>, segment: &Segment) -> fmt::Result {
        self.write_lines(f, &TextPart::parse(self.script.source(segment)))?;

        match segment.transfer {
            Transfer::None => {}
            Transfer::Call(group) => writeln!(f, "    call {}", self.phrasing.group(group))?,
            Transfer::Jump(group) => {
                return writeln!(f, "    jump to {}", self.phrasing.group(group));
            }
            Transfer::Return => return writeln!(f, "    return"),
            Transfer::Scene(route) => {
                return writeln!(
                    f,
                    "    leave for {}",
                    self.phrasing.route(self.group, route)
                );
            }
            Transfer::SpecialScene { route, parameter } => {
                let destination = self.phrasing.route(self.group, route);
                return writeln!(f, "    leave for {destination} with {parameter}");
            }
        }

        let mut guarded = false;
        for branch in &segment.branches {
            let Some(condition) = branch.condition else {
                continue;
            };

            guarded = true;
            let condition = self
                .phrasing
                .condition(&self.script.conditions()[condition]);
            writeln!(f, "    if {condition} -> +{}", branch.offset)?;
        }

        let otherwise = if guarded { "else " } else { "" };
        match segment.fallback() {
            Some(position) => {
                let offset = segment.branches[position].offset;
                writeln!(f, "    {otherwise}-> +{offset}")
            }
            None => writeln!(f, "    {otherwise}stop"),
        }
    }

    fn write_lines(&self, f: &mut Formatter<'_>, parts: &[TextPart]) -> fmt::Result {
        let mut choice = 0;

        for line in self.phrasing.lines(parts) {
            let text = self.phrasing.describe(&line);
            match line {
                Line::Text(_) => writeln!(f, "      {text}")?,
                Line::Choice(_) => {
                    writeln!(f, "      {choice}: {text}")?;
                    choice += 1;
                }
                _ => writeln!(f, "    {text}")?,
            }
        }

        Ok(())
    }
}

impl Display for Listing<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Some(range) = self.script.group(self.group) else {
            return writeln!(f, "group {:#x} does not exist", self.group);
        };

        writeln!(f, "group {}", self.phrasing.group(self.group))?;

        for (offset, id) in range.enumerate() {
            writeln!(f, "+{offset} (segment {id})")?;
            self.write_segment(f, &self.script.segments()[id])?;
        }

        Ok(())
    }
}
