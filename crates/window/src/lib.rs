//! The window in which the game is played, on the desktop and in a web page.

mod audio;
mod camera;
mod display;
mod flight;
mod keeper;
mod layout;
mod meter;
mod mixer;
mod notice;
#[cfg(not(target_family = "wasm"))]
mod output;
mod password;
mod settings;
mod shelf;
mod start;
mod strain;
mod times;
mod window;

pub use audio::{Audio, Order};
pub use camera::Photo;
pub use keeper::Keeper;
pub use layout::first_size;
pub use mixer::Mixer;
pub use settings::{Antialiasing, Layout, Settings};
pub use shelf::STATE_COUNT;
pub use start::Start;
pub use window::{Setup, Window};
