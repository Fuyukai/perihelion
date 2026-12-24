//! Turns the state of a scene into what the screens show.

mod cutscene;
mod dialogue;
mod effects;

use perihelion_rom::RomError;
use thiserror::Error;

pub use cutscene::CutsceneView;
pub use dialogue::DialogueView;

/// An error raised while loading pictures.
#[derive(Debug, Error)]
pub enum ViewError {
    /// A file could not be found.
    #[error(transparent)]
    Rom(#[from] RomError),
    /// A file does not have the expected format.
    #[error("{0} is damaged")]
    Format(String),
}
