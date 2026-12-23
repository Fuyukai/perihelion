//! The game's script engine: the script file, its commands, and the interpreter.
//!
//! Scripts are made of *segments*, collected into numbered *groups*. A segment
//! runs its commands and then picks the next segment, by branching on script
//! variables, by calling or jumping to another group, or by leaving for another
//! scene.

mod command;
mod engine;
mod labels;
mod listing;
mod names;
mod route;
mod script;
mod state;
mod text;

pub use command::{BinaryOp, Command, NativeField, Operand, Table};
pub use engine::{Effect, Engine, Next, ScriptFault, ScriptHost, Step, StepReason};
pub use labels::{Character, Labels};
pub use listing::Listing;
pub use names::{SpeakerNames, VariableNames};
pub use route::route_name;
pub use script::{
    Branch, Comparison, Condition, Join, Relation, Script, ScriptError, Segment, Transfer,
};
pub use state::{Random, ScriptState, Variable, VariableKind};
pub use text::TextPart;
