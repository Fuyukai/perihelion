//! The window in which the game is played, on the desktop and in a web page.

mod audio;
mod camera;
mod display;
mod keeper;
mod mixer;
#[cfg(not(target_family = "wasm"))]
mod output;
mod settings;
mod start;
mod window;

pub use audio::{Audio, Order};
pub use camera::Photo;
pub use keeper::Keeper;
pub use mixer::Mixer;
pub use settings::Settings;
pub use start::Start;
pub use window::{SIZE, Setup, Window};
