//! Pictures as the Nintendo DS draws them: tiles, sprites, and how they combine.

mod bands;
mod bytes;
mod flat;
mod flow;
mod model;
mod resource;
mod rig;
mod space;

pub use flat::{
    Colour, Fade, Frame, HEIGHT, List, Object, ObjectWindow, Palette, Picture, Plane, WIDTH,
};
pub use model::{Finish, Model, MotionSet, Pose, Shape, Skin, Texture};
pub use resource::{Animation, Backdrop, Key, SpriteSheet};
pub use rig::{Camera, Lens};
pub use space::{
    Backing, Command, Fog, Geometry, Matrix, MatrixMode, Motion, Primitive, Share, SpaceFrame,
    SpacePixel, SpaceScene, TextureMemory, draw,
};
