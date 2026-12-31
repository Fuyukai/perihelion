use std::sync::{Arc, OnceLock};

use super::{
    Backing, Command, Geometry, MatrixMode, Mesh, Motion, Share, SpaceFrame, TextureMemory,
    Viewpoint,
    geometry::{Lighting, Polygon},
    motion::Things,
    raster::draw_polygons,
    sketch::Sketch,
    viewpoint::view_height,
};
use crate::{Relay, Rows};

/// A picture in three dimensions that can be drawn at any time.
#[derive(Debug, Clone)]
pub struct SpaceScene {
    /// The geometry engine as it was before the commands.
    start: Geometry,
    commands: Vec<Command>,
    /// The polygons that the commands make, once they are needed.
    polygons: OnceLock<Vec<Polygon>>,
    things: OnceLock<Things>,
    textures: Arc<TextureMemory>,
    backing: Backing,
    /// Whether its polygons can be flat art, which belongs on whole pixels of the original.
    has_flat_art: bool,
    /// The texture that shows an earlier picture, if there is one.
    relay: Option<Relay>,
}

impl SpaceScene {
    /// Declares that nothing in the picture is flat art, whatever size it happens to have.
    #[must_use]
    pub fn without_flat_art(mut self) -> Self {
        self.has_flat_art = false;
        self
    }

    /// Shows an earlier picture as a texture, if there is one.
    #[must_use]
    pub const fn with_relay(mut self, relay: Option<Relay>) -> Self {
        self.relay = relay;
        self
    }

    /// Returns the tangent of half the angle that its narrowest lens sees, from top to bottom.
    pub fn narrowest_view(&self) -> Option<f64> {
        let mut mode = None;
        let mut narrowest: Option<f64> = None;

        for command in &self.commands {
            match command {
                Command::Mode(new) => mode = Some(*new),
                Command::Load(lens) if mode == Some(MatrixMode::Projection) => {
                    let height = view_height(lens);
                    narrowest = narrowest.into_iter().chain(height).reduce(f64::min);
                }
                _ => {}
            }
        }

        narrowest
    }

    /// Draws some rows of the picture.
    pub fn draw(&self, rows: Rows) -> SpaceFrame {
        draw_polygons(self.polygons(), &self.textures, &self.backing, rows)
    }

    /// Compares it with the next picture. `last` is what led to this one.
    pub fn motion(&self, next: &Self, last: &Motion) -> Motion {
        let [before, now] = [self, next].map(|scene| (&scene.commands[..], scene.things()));
        Motion::new(last, before, now).with_direction(next.start.direction)
    }

    /// Draws the picture with everything on its way to the next one.
    ///
    /// It is seen from a viewpoint, or else from its own camera.
    pub fn draw_moved(
        &self,
        motion: &Motion,
        share: Share,
        viewpoint: Option<Viewpoint>,
    ) -> SpaceFrame {
        let engine = self.moved(motion, share, viewpoint, self.start.clone());
        draw_polygons(&engine.shown, &self.textures, &self.backing, Rows::ALL)
    }

    /// Returns the picture as triangles, with everything on its way to the next one.
    ///
    /// It is seen from a viewpoint, or else from its own camera.
    pub fn mesh(&self, motion: &Motion, share: Share, viewpoint: Option<Viewpoint>) -> Mesh {
        let mut engine = self.start.clone();
        engine.lighting = Lighting::Even;
        engine.sketch = Some(Sketch::default());

        let engine = self.moved(motion, share, viewpoint, engine);
        let sketch = engine.sketch.unwrap_or_default();
        let mesh = Mesh::new(
            sketch,
            &engine.shown,
            &self.textures,
            &self.backing,
            self.has_flat_art,
        );
        Mesh {
            relay: self.relay,
            ..mesh
        }
    }

    /// Lets an engine draw everything on its way to the next picture.
    fn moved(
        &self,
        motion: &Motion,
        share: Share,
        viewpoint: Option<Viewpoint>,
        mut engine: Geometry,
    ) -> Geometry {
        engine.look_from(viewpoint);
        engine.direction = motion.direction(share, &engine.direction);
        for command in motion.at(share, &self.commands) {
            engine.run(&command);
        }

        engine
    }

    fn polygons(&self) -> &[Polygon] {
        self.polygons.get_or_init(|| {
            let mut engine = self.start.clone();
            for command in &self.commands {
                engine.run(command);
            }

            engine.shown
        })
    }

    fn things(&self) -> &Things {
        self.things.get_or_init(|| Things::new(&self.commands))
    }
}

impl Geometry {
    /// Carries out commands, and returns the picture that they make. They have to end with a swap.
    pub fn record(
        &mut self,
        commands: Vec<Command>,
        textures: &Arc<TextureMemory>,
        backing: Backing,
    ) -> SpaceScene {
        self.shown.clear();
        let start = self.clone();
        self.skim(&commands);

        SpaceScene {
            start,
            commands,
            polygons: OnceLock::new(),
            things: OnceLock::new(),
            textures: Arc::clone(textures),
            backing,
            has_flat_art: true,
            relay: None,
        }
    }
}
