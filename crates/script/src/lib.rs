//! The game's script engine: the script file, its commands, and the interpreter.
//!
//! Scripts are made of *segments*, collected into numbered *groups*. A segment
//! runs its commands and then picks the next segment, by branching on script
//! variables, by calling or jumping to another group, or by leaving for another
//! scene.

mod command;
mod engine;
mod index;
mod labels;
mod listing;
mod names;
mod outlook;
mod phrasing;
mod requirement;
mod route;
mod script;
mod source;
mod state;
mod structure;
mod text;
mod translations;

pub use command::{BinaryOp, Command, NativeField, Operand, Table};
pub use engine::{DebugPrint, Effect, Engine, Next, ScriptFault, ScriptHost, Step, StepReason};
pub use index::{Cell, Index, Site, SitePart, Uses};
pub use labels::{Character, CutsceneFiles, Labels};
pub use listing::Listing;
pub use names::{
    Annotation, Annotations, ColumnNames, Comment, SpeakerNames, VariableNames, read_name,
    table_behind,
};
pub use outlook::{Change, Outlook};
pub use phrasing::{FALSE, Line, Phrasing, TRUE};
pub use requirement::Requirement;
pub use route::{Destination, RouteReader, RouteReaders, Scene};
pub use script::{
    Branch, Comparison, Condition, Join, Relation, Script, ScriptError, Segment, Transfer, Verdict,
};
pub use source::{LineKind, Source, SourceLine};
pub use state::{Random, ScriptState, Variable, VariableKind};
pub use structure::{Arm, Block, Node, Way, structure};
pub use text::{TextPart, glyph_character};
pub use translations::Translations;

/// How scripts look in a web page: styles, and functions that colour a statement.
pub const HIGHLIGHTING: &str = include_str!("highlighting.html");

/// Where a page wants to have [`HIGHLIGHTING`], which is before its own styles and programs.
pub const HIGHLIGHTING_PLACE: &str = "<!-- highlighting -->";
