//! A debugger for the running game, used from a web page.
//!
//! A [`Session`] holds the game and its history, and answers every [`Request`]
//! with a [`view::View`] of the moment being looked at.

mod history;
mod server;
mod session;
pub mod state;
mod tree;
pub mod view;

pub use history::{History, Record};
pub use server::serve;
pub use session::{Playback, Request, Session};
