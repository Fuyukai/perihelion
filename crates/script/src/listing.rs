use std::fmt::{self, Display, Formatter};

use crate::{
    BinaryOp, Command, Condition, Join, Operand, Relation, Script, Segment, Transfer,
    VariableNames, decode_text,
};

/// A readable listing of one script group.
#[derive(Debug, Clone, Copy)]
pub struct Listing<'script> {
    script: &'script Script,
    names: &'script VariableNames,
    group: u16,
}

impl<'script> Listing<'script> {
    /// Prepares the listing of a group.
    pub const fn new(script: &'script Script, names: &'script VariableNames, group: u16) -> Self {
        Self {
            script,
            names,
            group,
        }
    }

    fn write_segment(&self, f: &mut Formatter<'_>, segment: &Segment) -> fmt::Result {
        let source = self.script.source(segment);
        if source.contains(&0x80) {
            writeln!(f, "    text {:?}", decode_text(source))?;
        } else {
            for command in &segment.commands {
                self.write_command(f, command)?;
            }
        }

        match segment.transfer {
            Transfer::None => {}
            Transfer::Call(group) => writeln!(f, "    call {group:#x}")?,
            Transfer::Jump(group) => return writeln!(f, "    jump {group:#x}"),
            Transfer::Return => return writeln!(f, "    return"),
            Transfer::Scene(route) => return writeln!(f, "    scene {route}"),
            Transfer::SpecialScene { route, parameter } => {
                return writeln!(f, "    scene {route} with {parameter}");
            }
        }

        let guarded = segment
            .branches
            .iter()
            .filter_map(|branch| Some((branch.condition?, branch)));
        for (condition, branch) in guarded {
            write!(f, "    if ")?;
            self.write_condition(f, &self.script.conditions()[condition])?;
            writeln!(f, " -> +{}", branch.offset)?;
        }

        match segment
            .branches
            .iter()
            .rfind(|branch| branch.condition.is_none())
        {
            Some(branch) => writeln!(f, "    else -> +{}", branch.offset),
            None => writeln!(f, "    else stop"),
        }
    }

    fn write_condition(&self, f: &mut Formatter<'_>, condition: &Condition) -> fmt::Result {
        for comparison in &condition.comparisons {
            let relation = match comparison.relation {
                Relation::Equal => "==",
                Relation::NotEqual => "!=",
                Relation::AtLeast => ">=",
                Relation::AtMost => "<=",
                Relation::Greater => ">",
                Relation::Less => "<",
                Relation::Never => "never",
            };

            write!(
                f,
                "{} {relation} {}",
                self.name(comparison.left),
                self.name(comparison.right)
            )?;
            match comparison.join {
                Join::Last => {}
                Join::Or => write!(f, " || ")?,
                Join::And => write!(f, " && ")?,
                Join::Discard => write!(f, " (ignored), ")?,
            }
        }

        Ok(())
    }

    fn write_command(&self, f: &mut Formatter<'_>, command: &Command) -> fmt::Result {
        write!(f, "    ")?;
        match command {
            Command::Assign { target, value } => {
                writeln!(f, "{} = {}", self.name(*target), self.name(*value))
            }
            Command::Compute {
                target,
                left,
                op,
                right,
            } => {
                let op = match op {
                    BinaryOp::Add => "+",
                    BinaryOp::Subtract => "-",
                    BinaryOp::Multiply => "*",
                    BinaryOp::Divide => "/",
                    BinaryOp::Remainder => "%",
                    BinaryOp::Percent => "percent",
                };
                writeln!(
                    f,
                    "{} = {} {op} {}",
                    self.name(*target),
                    self.name(*left),
                    self.name(*right)
                )
            }
            Command::ReadTable {
                target,
                table,
                row,
                column,
            } => writeln!(
                f,
                "{} = {table:?}[{}][{}]",
                self.name(*target),
                self.name(*row),
                self.name(*column)
            ),
            Command::WriteTable {
                value,
                table,
                row,
                column,
            } => writeln!(
                f,
                "{table:?}[{}][{}] = {}",
                self.name(*row),
                self.name(*column),
                self.name(*value)
            ),
            Command::CopyPartyRow { from, to } => {
                writeln!(f, "Party[{}] = Party[{}]", self.name(*to), self.name(*from))
            }
            Command::PlayMusic(id) => writeln!(f, "play music {id}"),
            Command::PlayMusicFrom(value) => writeln!(f, "play music {}", self.name(*value)),
            Command::StopMusic { fade } => writeln!(f, "stop music over {fade} frames"),
            Command::PlaySound(id) => writeln!(f, "play sound {id}"),
            Command::StopSound(mode) => writeln!(f, "stop sound, mode {mode}"),
            Command::SetParameter { index, value } => {
                writeln!(f, "parameter {index} = {}", self.name(*value))
            }
            Command::QueueBattleEffect(values) => {
                writeln!(f, "battle effect {}", self.name_all(values))
            }
            Command::PrepareEnemies(table) => writeln!(f, "prepare enemies {}", self.name(*table)),
            Command::LoadArea { selector, area } => {
                writeln!(
                    f,
                    "load area {} if {} == 0",
                    self.name(*area),
                    self.name(*selector)
                )
            }
            Command::ReadNative {
                selector,
                target,
                index,
            } => writeln!(
                f,
                "{} = native {}[{}]",
                self.name(*target),
                self.name(*selector),
                self.name(*index)
            ),
            Command::WriteNative {
                selector,
                first,
                second,
                record,
            } => {
                let values: Vec<_> = [*first, *second].into_iter().chain(*record).collect();
                writeln!(
                    f,
                    "write native {}: {}",
                    self.name(*selector),
                    self.name_all(&values)
                )
            }
            Command::UpdateUnlocks(values) => {
                writeln!(f, "update unlocks {}", self.name_all(values))
            }
            Command::Ignored(source) => writeln!(f, "{source}"),
        }
    }

    fn name_all(&self, operands: &[Operand]) -> String {
        operands
            .iter()
            .map(|operand| self.name(*operand))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn name(&self, operand: Operand) -> String {
        match operand {
            Operand::Literal(value) => value.to_string(),
            Operand::Variable(id) => self
                .names
                .get(id)
                .map_or_else(|| format!("variable_{id}"), str::to_owned),
        }
    }
}

impl Display for Listing<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Some(start) = self.script.group_start(self.group) else {
            return writeln!(f, "group {:#x} does not exist", self.group);
        };

        writeln!(f, "group {:#x}", self.group)?;
        let segments = self.script.segments()[start..]
            .iter()
            .take_while(|segment| segment.group == self.group)
            .enumerate();

        for (offset, segment) in segments {
            writeln!(f, "+{offset} (segment {})", start + offset)?;
            self.write_segment(f, segment)?;
        }

        Ok(())
    }
}
