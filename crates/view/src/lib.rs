//! Turns the state of a scene into what the screens show.

mod battle;
mod battlefield;
mod blueprints;
mod chart;
mod config;
mod crew_editor;
mod crowd;
mod cutscene;
mod effects;
mod encounter;
mod fighter_editor;
mod file_label;
mod flyby;
mod formation;
mod game;
mod gate_map;
mod glimmer;
mod glints;
mod help;
mod library;
mod logo;
mod map;
mod module_editor;
mod monitor;
mod movie;
mod panel;
mod port;
mod preview;
mod props;
mod ranking;
mod results;
mod saves;
mod sheets;
mod ship_menu;
mod shot;
mod showroom;
mod sky;
mod stage;
mod station;
mod status;
mod title;
mod title_menu;
mod voyage;
mod weapon_editor;

use perihelion_rom::RomError;
use thiserror::Error;

use shot::Shot;

pub use game::{GameView, Renderer};
pub use shot::Moment;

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
