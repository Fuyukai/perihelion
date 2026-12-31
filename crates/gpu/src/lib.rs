//! Draws pictures of the Nintendo DS with a graphics card, larger than the original.

mod album;
mod bytes;
mod compose;
mod exposure;
mod painter;
mod screen;
mod space;

pub use album::Album;
pub use exposure::Exposure;
pub use painter::{Painter, Part};
pub use screen::Screen;
