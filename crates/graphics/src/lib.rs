//! Pictures as the Nintendo DS draws them: tiles, sprites, and how they combine.

mod bands;
mod bytes;
mod cutout;
mod flat;
mod flow;
mod keepsake;
mod model;
mod pairing;
mod resource;
mod rig;
mod sculpture;
mod space;

pub use bands::{Rows, both};
pub use cutout::Cutout;
pub use flat::{
    Colour, Fade, Frame, HEIGHT, List, Object, Palette, Pane, Picture, Plane, WIDTH, Window,
};
pub use keepsake::{Glitter, GlitterLooks, Keepsake, Relay};
pub use model::{Finish, Model, MotionSet, Pose, Shape, Skin, Texture};
pub use resource::{Animation, Backdrop, Key, SpriteSheet};
pub use rig::{Camera, Lens};
pub use sculpture::{Surface, Tint, Vertex};
pub use space::{
    Backing, Command, Corner, Fog, Geometry, Matrix, MatrixMode, Mesh, Motion, Primitive, Share,
    Shell, SpaceFrame, SpacePixel, SpaceScene, TextureMemory, Veil, Viewpoint, draw,
};
