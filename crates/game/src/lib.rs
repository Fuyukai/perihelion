//! The running game: its data, its scenes, and the router that connects them.
//!
//! A [`Game`] advances one script segment or one player's choice at a time. It is
//! an ordinary value, so any moment of it can be kept and continued from.

mod chart;
mod curtain;
mod cutscene;
mod data;
mod dialogue;
mod effects;
mod game;
mod input;
mod map;
mod port;
mod table;
mod voyage;
mod world;

pub use chart::{Landmark, Place, Route, Situation};
pub use curtain::Curtain;
pub use cutscene::{Actor, Area, CameraPose, Cutscene, Light};
pub use data::{GameData, LoadError};
pub use dialogue::{
    Choices, Dialogue, Figure, Font, Glyph, Item, Layer, Mark, Plate, Portrait, Shake, Stage,
    TextSpeed,
};
pub use effects::{Dice, EffectTable, Effects, Particle};
pub use game::{Choice, Event, Game, Pending};
pub use input::{Buttons, Input};
pub use map::{Button, Face, Sheet, Sign, StarMap, Symbol};
pub use port::{Card, Entry, Mode, Motion, Offer, Outlook, Panel, Port, Site, Vista};
pub use table::DataTable;
pub use voyage::{Gauges, Scenery, Unit, Voyage};
pub use world::{World, WorldHost};
