use std::sync::Arc;

use perihelion_graphics::{Keepsake, Relay, Rows, Skin, TextureMemory};

use crate::Shot;

/// The monitor in a cockpit, which shows what is outside.
#[derive(Debug, Default)]
pub struct Monitor {
    /// The last pictures from outside, with the passes until then.
    outside: Vec<(u32, Outside)>,
}

/// A picture from outside.
#[derive(Debug)]
enum Outside {
    /// Its pixels, in the size of the monitor.
    Drawn(Vec<u16>),
    /// Its name, if the graphics card has it.
    Kept(Keepsake),
}

impl Monitor {
    /// Keeps the upper screen of a pass.
    pub fn watch(&mut self, shot: &Shot, passes: u32) {
        /// How much smaller the monitor is.
        const STEP: usize = 4;

        self.outside
            .retain(|(earlier, _)| (1..=2).any(|age| earlier + 2 * age == passes));
        let rows = Rows {
            first: 0,
            step: STEP,
            columns: STEP,
        };
        let outside = match shot.keepsake() {
            Some(keepsake) => Outside::Kept(keepsake),
            None => Outside::Drawn(shot.rows(rows).texture(STEP)),
        };
        self.outside.push((passes, outside));
    }

    /// Shows the picture from outside that is `age` pictures old, or the oldest one until then.
    ///
    /// Returns how it gets into the texture of the monitor, if the graphics card has it.
    pub fn show(&self, age: usize, skin: Skin, memory: &mut Arc<TextureMemory>) -> Option<Relay> {
        let newest = self.outside.len().saturating_sub(1);
        let (_, outside) = self.outside.get(newest.saturating_sub(age))?;

        match outside {
            Outside::Drawn(picture) => {
                Self::draw(picture, skin, memory);
                None
            }
            Outside::Kept(source) => Some(Relay {
                source: *source,
                texels: skin.texels(),
            }),
        }
    }

    /// Puts a picture into the texture of the monitor.
    pub fn draw(picture: &[u16], skin: Skin, memory: &mut Arc<TextureMemory>) {
        /// Bytes in a row of the texture, which is as wide as the picture.
        const ROW: usize = 128;

        let rows = picture.chunks(ROW / 2);
        let texels = &mut Arc::make_mut(memory).texels[skin.texels()..];
        for (target, row) in texels.as_chunks_mut::<ROW>().0.iter_mut().zip(rows) {
            for (texel, colour) in target.as_chunks_mut().0.iter_mut().zip(row) {
                *texel = colour.to_le_bytes();
            }
        }
    }
}
