//! The running game: its data, its scenes, and the router that connects them.
//!
//! A [`Game`] advances one script segment or one player's choice at a time. It is
//! an ordinary value, so any moment of it can be kept and continued from.

mod curtain;
mod cutscene;
mod data;
mod dialogue;
mod effects;
mod game;
mod table;
mod world;

pub use curtain::Curtain;
pub use cutscene::{Actor, Area, CameraPose, Cutscene};
pub use data::{GameData, LoadError};
pub use dialogue::{
    Choices, Dialogue, DialogueInput, Figure, Font, Glyph, Item, Layer, Mark, Plate, Portrait,
    Shake, Stage, TextSpeed,
};
pub use effects::{Dice, EffectTable, Effects, Particle};
pub use game::{Choice, Event, Game, Pending};
pub use table::DataTable;
pub use world::{World, WorldHost};
