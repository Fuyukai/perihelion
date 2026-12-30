//! The part of the hardware that draws in three dimensions.

mod clip;
mod command;
mod edge;
mod geometry;
mod mesh;
mod motion;
mod raster;
mod scene;
mod shell;
mod sketch;
mod surface;
mod texture;
mod viewpoint;

pub use command::{Command, Matrix, MatrixMode, Primitive};
pub use geometry::Geometry;
pub use mesh::{Corner, Mesh, Veil};
pub(crate) use motion::part;
pub use motion::{Motion, Share};
pub use raster::{Backing, Fog, SpaceFrame, SpacePixel, draw};
pub use scene::SpaceScene;
pub use shell::Shell;
pub(crate) use texture::Texture as Texels;
pub use texture::TextureMemory;
pub use viewpoint::Viewpoint;
