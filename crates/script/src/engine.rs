use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    BinaryOp, Command, NativeField, Operand, Script, ScriptState, Segment, Table, Transfer,
    VariableKind,
};

const MAX_VALUE: i32 = 0x7fff;

/// A request for something outside of the script engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(
    missing_docs,
    reason = "each effect matches the command of the same name"
)]
pub enum Effect {
    PlayMusic(i32),
    StopMusic {
        fade: i32,
    },
    PlayRecording(i32),
    StopRecording,
    PlaySoundEffect(i32),
    StopSoundEffect {
        id: i32,
        fade: i32,
    },
    /// Plays a recording in place of the music, or ends it.
    PlayRecordedMusic(Option<i32>),
    QueueBattleEffect([i32; 4]),
    PrepareEnemies(i32),
    LoadArea(i32),
    /// Replaces a ship record with a new ship of the given type.
    ResetShip {
        record: i32,
        ship: i32,
    },
    UpdateUnlocks {
        category: i32,
        target: Operand,
        value: i32,
    },
    DebugPrint(DebugPrint),
}

/// Values that the developers wanted to see, which the original skips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DebugPrint {
    /// Segment with the command.
    pub segment: usize,
    /// What was to be printed, and its value unless the variable does not exist.
    pub values: [(Operand, Option<i32>); 4],
}

/// The parts of the game that scripts reach outside of their own state.
pub trait ScriptHost {
    /// Reads a table cell.
    fn table_cell(&self, table: Table, row: i32, column: i32) -> u16;

    /// Writes a table cell.
    fn set_table_cell(&mut self, table: Table, row: i32, column: i32, value: u16);

    /// Copies one row of the party table over another.
    fn copy_party_row(&mut self, from: i32, to: i32);

    /// Reads a value owned by native code.
    fn native_field(&self, field: NativeField) -> i32;

    /// Writes a value owned by native code.
    fn set_native_field(&mut self, field: NativeField, value: i32);

    /// Carries out a request.
    fn perform(&mut self, effect: Effect, state: &mut ScriptState);
}

/// An operation that stops the original game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Error, Serialize, Deserialize)]
pub enum ScriptFault {
    /// A command wrote to a variable that cannot be written.
    #[error("segment {segment} writes to read-only variable {variable}")]
    ReadOnly {
        /// Segment that contains the command.
        segment: usize,
        /// Variable that was written.
        variable: u16,
    },
    /// A command or condition used a variable that does not exist.
    #[error("variable {0} does not exist")]
    MissingVariable(u16),
    /// Control passed to a segment that does not exist.
    #[error("segment {0} does not exist")]
    MissingSegment(usize),
    /// Control passed to a group that does not exist.
    #[error("group {0} does not exist")]
    MissingGroup(u16),
    /// Control went around in circles without waiting for anything.
    #[error("segment {0} belongs to a loop that never waits")]
    Endless(usize),
}

impl ScriptFault {
    /// Number of segments that can run at once, before they count as endless.
    pub const LONGEST_RUN: usize = 50_000;
}

/// Why execution moved on from a segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StepReason {
    /// A branch was taken, identified by its position in the segment that owns it.
    Branch {
        /// Segment that owns the branch, which differs after a return.
        owner: usize,
        /// Position in the owner's branches.
        branch: usize,
    },
    /// Another group was called.
    Call,
    /// Execution jumped to another group.
    Jump,
    /// A group returned without having been called.
    ReturnToStart,
    /// The segment leaves the scene.
    Scene,
    /// No branch applied.
    NoBranch {
        /// Segment whose branches were considered.
        owner: usize,
    },
}

/// What happens after a segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Next {
    /// Another segment runs.
    Segment(usize),
    /// The script asks for another scene.
    Scene {
        /// Route number.
        route: u16,
        /// Value given by the special exit.
        parameter: Option<i16>,
    },
    /// The script waits until the scene runs it again.
    Stop,
}

/// A record of one executed segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Step {
    /// Segment that ran.
    pub segment: usize,
    /// What happens next.
    pub next: Next,
    /// Why it happens.
    pub reason: StepReason,
}

impl Step {
    /// Returns the segment whose branches decided what happens next.
    pub const fn decider(&self) -> usize {
        match self.reason {
            StepReason::Branch { owner, .. } | StepReason::NoBranch { owner } => owner,
            _ => self.segment,
        }
    }
}

/// Runs a script against its state and the rest of the game.
#[derive(Debug)]
pub struct Engine<'game, Host> {
    /// Script being run.
    pub script: &'game Script,
    /// State of the script.
    pub state: &'game mut ScriptState,
    /// Rest of the game.
    pub host: &'game mut Host,
}

impl<'game, Host: ScriptHost> Engine<'game, Host> {
    /// Runs one segment and moves to the next one.
    pub fn step(&mut self) -> Result<Step, ScriptFault> {
        self.run_commands()?;
        self.choose_next()
    }

    /// Runs the commands of the current segment.
    pub fn run_commands(&mut self) -> Result<(), ScriptFault> {
        for command in &self.current()?.commands {
            self.run(command)?;
        }

        Ok(())
    }

    /// Moves on from the current segment, whose commands have run.
    pub fn choose_next(&mut self) -> Result<Step, ScriptFault> {
        let id = self.state.segment;
        let (next, reason) = self.transfer(id, self.current()?.transfer)?;
        if let Next::Segment(target) = next {
            self.state.segment = target;
        }

        Ok(Step {
            segment: id,
            next,
            reason,
        })
    }

    fn current(&self) -> Result<&'game Segment, ScriptFault> {
        let id = self.state.segment;
        self.script
            .segments()
            .get(id)
            .ok_or(ScriptFault::MissingSegment(id))
    }

    fn transfer(
        &mut self,
        id: usize,
        transfer: Transfer,
    ) -> Result<(Next, StepReason), ScriptFault> {
        let step = match transfer {
            Transfer::None => return self.branch(id),
            Transfer::Call(group) => {
                // The original notes at most 127 callers, and later returns to the wrong ones.
                self.state.calls.push(id);
                (Next::Segment(self.group_start(group)?), StepReason::Call)
            }
            Transfer::Jump(group) => (Next::Segment(self.group_start(group)?), StepReason::Jump),
            Transfer::Return => {
                let Some(caller) = self.state.calls.pop() else {
                    return Ok((Next::Segment(0), StepReason::ReturnToStart));
                };

                self.state.segment = caller;
                return self.branch(caller);
            }
            Transfer::Scene(route) => {
                self.state.calls.clear();
                (
                    Next::Scene {
                        route,
                        parameter: None,
                    },
                    StepReason::Scene,
                )
            }
            Transfer::SpecialScene { route, parameter } => {
                self.state.calls.clear();
                (
                    Next::Scene {
                        route,
                        parameter: Some(parameter),
                    },
                    StepReason::Scene,
                )
            }
        };

        Ok(step)
    }

    fn branch(&self, owner: usize) -> Result<(Next, StepReason), ScriptFault> {
        let segment = &self.script.segments()[owner];
        let mut chosen = segment.fallback();

        for (position, branch) in segment.branches.iter().enumerate() {
            let Some(condition) = branch.condition else {
                continue;
            };

            if self.script.conditions()[condition].judge(self.state)?.holds {
                chosen = Some(position);
                break;
            }
        }

        let Some(position) = chosen else {
            return Ok((Next::Stop, StepReason::NoBranch { owner }));
        };

        let start = self.group_start(segment.group)?;
        let target = start.wrapping_add_signed(segment.branches[position].offset.into());
        Ok((
            Next::Segment(target),
            StepReason::Branch {
                owner,
                branch: position,
            },
        ))
    }

    /// Runs one command.
    pub fn run(&mut self, command: &Command) -> Result<(), ScriptFault> {
        match *command {
            Command::Assign { target, value } => {
                let value = self.read(value)?;
                self.write(target, value)?;
            }
            Command::Compute {
                target,
                left,
                op,
                right,
            } => {
                let left = self.read(left)?;
                let right = self.read(right)?;
                self.write(target, compute(left, op, right))?;
            }
            Command::PlayMusic(id) => self.perform(Effect::PlayMusic(id)),
            Command::PlayMusicFrom(value) => {
                let id = self.read(value)?;
                if id != 0 {
                    self.perform(Effect::PlayMusic(id));
                }
            }
            Command::StopMusic { fade } => self.perform(Effect::StopMusic { fade }),
            Command::PlayRecording(id) => self.perform(Effect::PlayRecording(id)),
            Command::StopRecording => self.perform(Effect::StopRecording),
            Command::SetParameter { index, value } => {
                self.state.parameters[index] = truncate(self.read(value)?);
            }
            Command::ReadTable {
                target,
                table,
                row,
                column,
            } => {
                let row = self.read(row)?;
                let column = self.read(column)?;
                let value = self.host.table_cell(table, row, column);
                self.write(target, value.into())?;
            }
            Command::WriteTable {
                value,
                table,
                row,
                column,
            } => {
                let value = self.read(value)?;
                let row = self.read(row)?;
                let column = self.read(column)?;
                self.host
                    .set_table_cell(table, row, column, truncate(value).cast_unsigned());
            }
            Command::CopyPartyRow { from, to } => {
                let from = self.read(from)?;
                let to = self.read(to)?;
                self.host.copy_party_row(from, to);
            }
            Command::QueueBattleEffect([first, second, third, fourth]) => {
                let effect = [
                    self.read(first)?,
                    self.read(second)?,
                    self.read(third)?,
                    self.read(fourth)?,
                ];
                self.perform(Effect::QueueBattleEffect(effect));
            }
            Command::PrepareEnemies(table) => {
                let table = self.read(table)?;
                self.perform(Effect::PrepareEnemies(table));
            }
            Command::LoadArea { selector, area } => {
                if self.read(selector)? == 0 {
                    let area = self.read(area)?;
                    self.perform(Effect::LoadArea(area));
                }
            }
            Command::ReadNative {
                selector,
                target,
                index,
            } => {
                self.read_native(selector, target, index)?;
            }
            Command::WriteNative {
                selector,
                first,
                second,
                record,
            } => {
                self.write_native(selector, first, second, record)?;
            }
            Command::UpdateUnlocks([category, target, value, unused]) => {
                let value = self.read(value)?;
                self.read(unused)?;
                let category = self.read(category)?;
                self.perform(Effect::UpdateUnlocks {
                    category,
                    target,
                    value,
                });
            }
            Command::NoOperation(operands) => {
                let segment = self.state.segment;
                let values = operands.map(|operand| (operand, self.state.value(operand).ok()));
                self.perform(Effect::DebugPrint(DebugPrint { segment, values }));
            }
            Command::Ignored(_) => {}
        }

        Ok(())
    }

    fn read_native(
        &mut self,
        selector: Operand,
        target: Operand,
        index: Operand,
    ) -> Result<(), ScriptFault> {
        let value = match self.read(selector)? {
            0 => {
                let index = self.read(index)?;
                self.host.native_field(NativeField::Post(index))
            }
            1 => {
                let index = self.read(index)?;
                match self.host.native_field(NativeField::ShipType(index)) {
                    -1 => 0,
                    ship => ship,
                }
            }
            _ => return Ok(()),
        };

        self.write(target, value)
    }

    fn write_native(
        &mut self,
        selector: Operand,
        first: Operand,
        second: Operand,
        record: Option<Operand>,
    ) -> Result<(), ScriptFault> {
        match self.read(selector)? {
            0 => {
                let index = self.read(second)?;
                let value = self.read(first)?;
                self.host.set_native_field(NativeField::Post(index), value);
            }
            1 => {
                let ship = self.read(first)?;
                if ship != 0 {
                    let record = self.read(second)?;
                    self.perform(Effect::ResetShip { record, ship });
                    return Ok(());
                }

                let record = self.read(second)?;
                self.host
                    .set_native_field(NativeField::ShipType(record), -1);
                let record = self.read(second)?;
                self.host
                    .set_native_field(NativeField::ShipOrder(record), 0);
                let record = self.read(second)?;
                self.host
                    .set_native_field(NativeField::ShipPlace(record), 0);
            }
            2 => {
                let Some(record) = record else { return Ok(()) };
                let index = self.read(record)?;
                let value = self.read(first)?;
                self.host
                    .set_native_field(NativeField::ShipOrder(index), value);
                let index = self.read(record)?;
                let value = self.read(second)?;
                self.host
                    .set_native_field(NativeField::ShipPlace(index), value);
            }
            _ => {}
        }

        Ok(())
    }

    /// Asks for something outside of the engine.
    pub fn perform(&mut self, effect: Effect) {
        self.host.perform(effect, self.state);
    }

    fn group_start(&self, group: u16) -> Result<usize, ScriptFault> {
        self.script
            .group_start(group)
            .ok_or(ScriptFault::MissingGroup(group))
    }

    /// Reads a value for a command, which refreshes random variables.
    pub fn read(&mut self, operand: Operand) -> Result<i32, ScriptFault> {
        if let Operand::Variable(id) = operand
            && let Some(variable) = self.state.variables.get_mut(usize::from(id))
            && variable.kind == VariableKind::Random
        {
            variable.value = truncate(self.state.random.next(0x7fff).cast_signed());
        }

        self.state.value(operand)
    }

    /// Writes a variable within the limits of its kind. Literals are left alone.
    pub fn write(&mut self, target: Operand, value: i32) -> Result<(), ScriptFault> {
        let Operand::Variable(id) = target else {
            return Ok(());
        };
        let segment = self.state.segment;
        let variable = self
            .state
            .variables
            .get_mut(usize::from(id))
            .ok_or(ScriptFault::MissingVariable(id))?;

        variable.value = truncate(match variable.kind {
            VariableKind::Number => value.clamp(0, MAX_VALUE),
            VariableKind::Flag => value.clamp(0, 1),
            VariableKind::Raw => value,
            VariableKind::Constant | VariableKind::Random => {
                return Err(ScriptFault::ReadOnly {
                    segment,
                    variable: id,
                });
            }
        });

        Ok(())
    }
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "the game computes percentages in single precision"
)]
fn compute(left: i32, op: BinaryOp, right: i32) -> i32 {
    let divisor = if right == 0 { 1 } else { right };

    match op {
        BinaryOp::Add => left.wrapping_add(right).clamp(0, MAX_VALUE),
        BinaryOp::Subtract => left.wrapping_sub(right).clamp(0, MAX_VALUE),
        BinaryOp::Multiply => left.wrapping_mul(right),
        BinaryOp::Divide => left.wrapping_div(divisor),
        BinaryOp::Remainder => left.wrapping_rem(divisor),
        BinaryOp::Percent => (left as f32 / 100.0 * right as f32) as i32,
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "the game stores the low half of the value"
)]
const fn truncate(value: i32) -> i16 {
    value as i16
}
