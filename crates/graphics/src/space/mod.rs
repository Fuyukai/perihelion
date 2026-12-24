//! The part of the hardware that draws in three dimensions.

mod clip;
mod command;
mod edge;
mod geometry;
mod raster;
mod texture;

pub use command::{Command, Matrix, MatrixMode, Primitive};
pub use geometry::Geometry;
pub use raster::{Backing, Fog, SpaceFrame, SpacePixel, draw};
pub use texture::TextureMemory;
