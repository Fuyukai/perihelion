use serde::{Deserialize, Serialize};

use crate::{Operand, Script, ScriptFault};

/// How a variable reacts to being read and written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VariableKind {
    /// Holds zero or a positive number.
    Number,
    /// Holds zero or one.
    Flag,
    /// Holds any value, without limits.
    Raw,
    /// Cannot be written.
    Constant,
    /// Takes a new random value whenever a command reads it.
    Random,
}

impl From<u16> for VariableKind {
    fn from(flags: u16) -> Self {
        match flags {
            0x04 => Self::Flag,
            0x08 => Self::Constant,
            0x10 => Self::Raw,
            _ if flags & 0x20 != 0 => Self::Random,
            _ => Self::Number,
        }
    }
}

impl From<VariableKind> for u16 {
    fn from(kind: VariableKind) -> Self {
        match kind {
            VariableKind::Number => 0,
            VariableKind::Flag => 0x04,
            VariableKind::Constant => 0x08,
            VariableKind::Raw => 0x10,
            VariableKind::Random => 0x20,
        }
    }
}

/// A script variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Variable {
    /// Behaviour of the variable.
    pub kind: VariableKind,
    /// Current value.
    pub value: i16,
}

/// The game's random number generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Random {
    /// Current seed.
    pub seed: u32,
}

impl Random {
    /// Returns the next number below a limit.
    pub const fn next(&mut self, limit: u16) -> u32 {
        self.seed = self
            .seed
            .wrapping_mul(0x5d58_8b65)
            .wrapping_add(0x0026_9ec3);
        ((self.seed >> 16) * limit as u32) >> 16
    }
}

/// Everything a running script can change by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptState {
    /// Every script variable.
    pub variables: Vec<Variable>,
    /// Number of the segment that runs next.
    pub segment: usize,
    /// Segments waiting for a called group to return.
    pub calls: Vec<usize>,
    /// Parameters handed to the next scene.
    pub parameters: [i16; 2],
    /// Random number generator shared by the whole game.
    pub random: Random,
}

impl ScriptState {
    /// Creates the state of a newly started game.
    pub fn new(script: &Script) -> Self {
        Self {
            variables: script.variables().to_vec(),
            segment: 0,
            calls: Vec::new(),
            parameters: [0; 2],
            random: Random { seed: 1 },
        }
    }

    /// Sets a number, within the limits that scripts have for it. Unknown variables are left alone.
    pub fn set(&mut self, id: usize, value: i32) {
        if let Some(variable) = self.variables.get_mut(id) {
            variable.value = i16::try_from(value.max(0)).unwrap_or(i16::MAX);
        }
    }

    /// Returns the current value of an operand, leaving random variables unchanged.
    pub fn value(&self, operand: Operand) -> Result<i32, ScriptFault> {
        match operand {
            Operand::Literal(value) => Ok(value),
            Operand::Variable(id) => self
                .variables
                .get(usize::from(id))
                .map(|variable| variable.value.into())
                .ok_or(ScriptFault::MissingVariable(id)),
        }
    }
}
