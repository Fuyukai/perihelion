use perihelion_graphics::{Frame, Skin, TextureMemory};

/// The monitor in a cockpit, which shows what is outside.
#[derive(Debug, Default)]
pub struct Monitor {
    /// The last pictures from outside, with the passes until then.
    outside: Vec<(u32, Vec<u16>)>,
}

impl Monitor {
    /// Keeps the upper screen of a pass.
    pub fn watch(&mut self, frame: &Frame, passes: u32) {
        /// How much smaller the monitor is.
        const STEP: usize = 4;

        self.outside
            .retain(|(earlier, _)| (1..=2).any(|age| earlier + 2 * age == passes));
        self.outside.push((passes, frame.reduced(STEP)));
    }

    /// Returns the picture from outside that is `age` pictures old, or the oldest one until then.
    pub fn outside(&self, age: usize) -> &[u16] {
        let newest = self.outside.len().saturating_sub(1);

        self.outside
            .get(newest.saturating_sub(age))
            .map(|(_, picture)| &picture[..])
            .unwrap_or_default()
    }

    /// Puts a picture into the texture of the monitor.
    pub fn show(picture: &[u16], skin: Skin, memory: &mut TextureMemory) {
        /// Bytes in a row of the texture, which is as wide as the picture.
        const ROW: usize = 128;

        let rows = picture.chunks(ROW / 2);
        let texels = &mut memory.texels[skin.texels()..];
        for (target, row) in texels.as_chunks_mut::<ROW>().0.iter_mut().zip(rows) {
            for (texel, colour) in target.as_chunks_mut().0.iter_mut().zip(row) {
                *texel = colour.to_le_bytes();
            }
        }
    }
}
