//! Pictures as the Nintendo DS draws them: tiles, sprites, and how they combine.

mod bands;
mod bytes;
mod flat;
mod flow;
mod model;
mod resource;
mod rig;
mod space;

pub use bands::{Rows, both};
pub use flat::{
    Colour, Fade, Frame, HEIGHT, List, Object, Palette, Pane, Picture, Plane, WIDTH, Window,
};
pub use model::{Finish, Model, MotionSet, Pose, Shape, Skin, Texture};
pub use resource::{Animation, Backdrop, Key, SpriteSheet};
pub use rig::{Camera, Lens};
pub use space::{
    Backing, Command, Corner, Fog, Geometry, Matrix, MatrixMode, Mesh, Motion, Primitive, Share,
    SpaceFrame, SpacePixel, SpaceScene, TextureMemory, Veil, draw,
};
