use std::sync::{Arc, OnceLock};

use super::{
    Backing, Command, Geometry, Mesh, Motion, Share, SpaceFrame, TextureMemory,
    geometry::{Lighting, Polygon},
    motion::Things,
    raster::draw_polygons,
};
use crate::Rows;

/// A picture in three dimensions that can be drawn at any time.
#[derive(Debug, Clone)]
pub struct SpaceScene {
    /// The geometry engine as it was before the commands.
    start: Geometry,
    commands: Vec<Command>,
    /// The polygons that the commands make.
    polygons: Vec<Polygon>,
    things: OnceLock<Things>,
    textures: Arc<TextureMemory>,
    backing: Backing,
    /// Whether its polygons can be flat art, which belongs on whole pixels of the original.
    has_flat_art: bool,
}

impl SpaceScene {
    /// Declares that nothing in the picture is flat art, whatever size it happens to have.
    #[must_use]
    pub fn without_flat_art(mut self) -> Self {
        self.has_flat_art = false;
        self
    }

    /// Tells whether the picture has lines around polygons, which need all rows to be drawn.
    pub const fn has_outlines(&self) -> bool {
        self.backing.outlines.is_some()
    }

    /// Draws some rows of the picture.
    pub fn draw(&self, rows: Rows) -> SpaceFrame {
        draw_polygons(&self.polygons, &self.textures, &self.backing, rows)
    }

    /// Returns the picture as triangles.
    pub fn mesh(&self) -> Mesh {
        let mut engine = self.start.clone();
        engine.lighting = Lighting::Even;
        for command in &self.commands {
            engine.run(command);
        }

        self.build_mesh(&engine.shown)
    }

    /// Compares it with the next picture. `last` is what led to this one.
    pub fn motion(&self, next: &Self, last: &Motion) -> Motion {
        let [before, now] = [self, next].map(|scene| (&scene.commands[..], scene.things()));
        Motion::new(last, before, now).with_direction(next.start.direction)
    }

    /// Draws the picture with everything on its way to the next one.
    pub fn draw_moved(&self, motion: &Motion, share: Share) -> SpaceFrame {
        let polygons = self.moved(motion, share, Lighting::Hardware);
        draw_polygons(&polygons, &self.textures, &self.backing, Rows::ALL)
    }

    /// Returns the picture as triangles, with everything on its way to the next one.
    pub fn moved_mesh(&self, motion: &Motion, share: Share) -> Mesh {
        self.build_mesh(&self.moved(motion, share, Lighting::Even))
    }

    fn build_mesh(&self, polygons: &[Polygon]) -> Mesh {
        Mesh::new(polygons, &self.textures, &self.backing, self.has_flat_art)
    }

    /// Returns the polygons with everything on its way to the next picture.
    fn moved(&self, motion: &Motion, share: Share, lighting: Lighting) -> Vec<Polygon> {
        let mut engine = self.start.clone();
        engine.lighting = lighting;
        engine.direction = motion.direction(share, &engine.direction);
        for command in motion.at(share, &self.commands) {
            engine.run(&command);
        }

        engine.shown
    }

    fn things(&self) -> &Things {
        self.things.get_or_init(|| Things::new(&self.commands))
    }
}

impl Geometry {
    /// Carries out commands, and returns the picture that they make.
    pub fn record(
        &mut self,
        commands: Vec<Command>,
        textures: &Arc<TextureMemory>,
        backing: Backing,
    ) -> SpaceScene {
        self.shown.clear();
        let start = self.clone();
        for command in &commands {
            self.run(command);
        }

        SpaceScene {
            start,
            commands,
            polygons: std::mem::take(&mut self.shown),
            things: OnceLock::new(),
            textures: Arc::clone(textures),
            backing,
            has_flat_art: true,
        }
    }
}
