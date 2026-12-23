//! The game's script engine: the script file, its commands, and the interpreter.
//!
//! Scripts are made of *segments*, collected into numbered *groups*. A segment
//! runs its commands and then picks the next segment, by branching on script
//! variables, by calling or jumping to another group, or by leaving for another
//! scene.

mod command;
mod engine;
mod listing;
mod names;
mod script;
mod state;
mod text;

pub use command::{BinaryOp, Command, NativeField, Operand, Table};
pub use engine::{Effect, Engine, Next, ScriptFault, ScriptHost, Step, StepReason};
pub use listing::Listing;
pub use names::VariableNames;
pub use script::{
    Branch, Comparison, Condition, Join, Relation, Script, ScriptError, Segment, Transfer,
};
pub use state::{Random, ScriptState, Variable, VariableKind};
pub use text::decode_text;
