//! A debugger for the running game, used from a web page.
//!
//! A [`Session`] holds the game and its history, and answers every [`Request`]
//! with a [`view::View`] of the moment being looked at.

mod answer;
mod cheat;
mod consequence;
mod edit;
mod editor;
mod gallery;
mod history;
mod quest;
mod reference;
mod session;
mod snapshot;
mod source;
pub mod state;
mod tree;
pub mod view;

pub use answer::{Answer, Outcome};
pub use cheat::{Cheats, Gift};
pub use edit::{Edit, Target};
pub use editor::Editor;
pub use gallery::{Album, Exhibit, Gallery, Sheet};
pub use history::{History, Record};
pub use reference::{Script, VariableUses};
pub use session::{Playback, Request, Session};
pub use snapshot::{Heading, SnapshotError};

use perihelion_script::{HIGHLIGHTING, HIGHLIGHTING_PLACE};

const PAGE: &str = concat!(include_str!("page.html"), include_str!("gallery.html"));

/// The debugger's page. If its `window.game` is set, it asks that for everything, and the server
/// that it came from otherwise.
pub fn page() -> String {
    PAGE.replacen(HIGHLIGHTING_PLACE, HIGHLIGHTING, 1)
}
