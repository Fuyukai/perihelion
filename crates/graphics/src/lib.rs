//! Pictures as the Nintendo DS draws them: tiles, sprites, and how they combine.

mod bytes;
mod flat;
mod resource;
mod space;

pub use flat::{Colour, Fade, Frame, HEIGHT, Object, Palette, Picture, Plane, WIDTH};
pub use resource::{Animation, Backdrop, Key, SpriteSheet};
pub use space::{
    Backing, Command, Geometry, Matrix, MatrixMode, Primitive, SpaceFrame, SpacePixel,
    TextureMemory, draw,
};
