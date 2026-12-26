//! A debugger for the running game, used from a web page.
//!
//! A [`Session`] holds the game and its history, and answers every [`Request`]
//! with a [`view::View`] of the moment being looked at.

mod answer;
mod consequence;
mod history;
mod names;
mod reference;
mod session;
mod source;
pub mod state;
mod tree;
pub mod view;

pub use answer::{Answer, Outcome};
pub use history::{History, Record};
pub use names::Names;
pub use reference::{Script, VariableUses};
pub use session::{Playback, Request, Session};

/// The debugger's page. If its `window.game` is set, it asks that for everything, and the server
/// that it came from otherwise.
pub const PAGE: &str = include_str!("page.html");
