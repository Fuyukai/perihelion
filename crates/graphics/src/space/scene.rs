use std::sync::Arc;

use super::{Backing, Command, Geometry, Motion, Share, SpaceFrame, TextureMemory, raster};

/// A picture in three dimensions that can be drawn at any time.
#[derive(Debug, Clone)]
pub struct SpaceScene {
    /// The geometry engine as it was before the commands.
    start: Geometry,
    commands: Vec<Command>,
    textures: Arc<TextureMemory>,
    backing: Backing,
}

impl SpaceScene {
    /// Draws the picture.
    pub fn draw(&self) -> SpaceFrame {
        self.draw_with(self.commands.iter().copied())
    }

    /// Compares it with the next picture. `last` is what led to this one.
    pub fn motion(&self, next: &Self, last: &Motion) -> Motion {
        Motion::new(last, &self.commands, &next.commands)
    }

    /// Draws the picture with everything on its way to the next one.
    pub fn draw_moved(&self, motion: &Motion, share: Share) -> SpaceFrame {
        self.draw_with(motion.at(share, &self.commands))
    }

    /// Draws the picture with other commands.
    fn draw_with(&self, commands: impl Iterator<Item = Command>) -> SpaceFrame {
        let mut engine = self.start.clone();
        for command in commands {
            engine.run(&command);
        }

        raster::draw(&engine, &self.textures, &self.backing)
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
            textures: Arc::clone(textures),
            backing,
        }
    }
}
