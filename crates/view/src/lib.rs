//! Turns the state of a scene into what the screens show.

mod battle;
mod battlefield;
mod config;
mod crowd;
mod cutscene;
mod effects;
mod encounter;
mod flyby;
mod game;
mod glimmer;
mod glints;
mod library;
mod map;
mod monitor;
mod panel;
mod port;
mod props;
mod results;
mod saves;
mod sky;
mod stage;
mod station;
mod title;
mod title_menu;
mod voyage;

use perihelion_rom::RomError;
use thiserror::Error;

pub use game::GameView;

/// The moment that a picture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    /// The last step of a layer, as in the original.
    Now,
    /// Halfway to the next step of a layer, right after a step of the other.
    Ahead,
}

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
