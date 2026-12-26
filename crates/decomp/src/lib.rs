//! Turns the game's script file into source files that people can read and edit, and back.
//!
//! The files hold everything that the script file does, so that unchanged files give the same
//! script file again.

mod error;
mod file;
mod labels;
mod notation;
mod reader;
mod rename;
mod resolve;
mod tokens;
mod variables;
mod writer;

pub use error::DecompError;
pub use file::{Branch, Exit, Group, Label, ScriptFile, Segment, Variable};
pub use reader::compile;
pub use rename::{rename, tidy};
pub use variables::{VARIABLES, annotations};
pub use writer::decompile;

use std::collections::BTreeMap;

/// The contents of source files, by their paths.
pub type Sources = BTreeMap<String, String>;
