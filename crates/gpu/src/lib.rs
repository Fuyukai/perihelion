//! Draws pictures of the Nintendo DS with a graphics card, larger than the original.

mod bytes;
mod compose;
mod exposure;
mod painter;
mod screen;
mod space;

pub use exposure::Exposure;
pub use painter::Painter;
pub use screen::Screen;
