const TEXEL_BYTES: usize = 0x8_0000;
const PALETTE_BYTES: usize = 0x2_0000;

/// The memory that holds textures and their palettes.
#[derive(Debug, Clone)]
pub struct TextureMemory {
    /// Pictures.
    pub texels: Vec<u8>,
    /// Palettes.
    pub palettes: Vec<u8>,
}

impl Default for TextureMemory {
    fn default() -> Self {
        Self {
            texels: vec![0; TEXEL_BYTES],
            palettes: vec![0; PALETTE_BYTES],
        }
    }
}

/// A texture as commands describe it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Texture<'memory> {
    memory: &'memory TextureMemory,
    word: u32,
    palette: usize,
}

impl<'memory> Texture<'memory> {
    /// Returns the texture, unless the description says that there is none.
    pub fn new(memory: &'memory TextureMemory, word: u32, palette: u16) -> Option<Self> {
        let format = word >> 26 & 7;
        let unit = if format == 2 { 8 } else { 16 };

        (format != 0).then_some(Self {
            memory,
            word,
            palette: usize::from(palette) * unit,
        })
    }

    /// Tells whether no point of it lets anything through.
    pub const fn is_solid(&self) -> bool {
        let is_clear = self.word >> 29 & 1 != 0;
        !is_clear && matches!(self.word >> 26 & 7, 2..=4)
    }

    /// Returns the colour and the alpha at a point, given in sixteenths.
    pub fn texel(&self, point: [i32; 2]) -> (u16, u8) {
        let [x, y] = [0, 1].map(|axis| self.wrap(axis, point[axis] >> 4));
        let at = y * self.extent(0) as usize + x;
        let start = (self.word as usize & 0xffff) << 3;

        // Formats with a palette can have a transparent first colour.
        let is_clear = self.word >> 29 & 1 != 0;
        let entry = |index: u8| {
            let alpha = if index == 0 && is_clear { 0 } else { 31 };
            (self.colour(index), alpha)
        };

        match self.word >> 26 & 7 {
            1 => {
                let texel = self.byte(start + at);
                (self.colour(texel & 31), (texel >> 5 << 2) + (texel >> 6))
            }
            2 => entry(self.byte(start + at / 4) >> (at % 4 * 2) & 3),
            3 => entry(self.byte(start + at / 2) >> (at % 2 * 4) & 15),
            4 => entry(self.byte(start + at)),
            6 => {
                let texel = self.byte(start + at);
                (self.colour(texel & 7), texel >> 3)
            }
            7 => {
                let at = start + at * 2;
                let colour = u16::from_le_bytes([self.byte(at), self.byte(at + 1)]);
                (colour, if colour & 0x8000 != 0 { 31 } else { 0 })
            }
            // The game has no compressed textures.
            _ => (0, 0),
        }
    }

    fn extent(&self, axis: usize) -> i32 {
        8 << (self.word >> (20 + axis * 3) & 7)
    }

    /// Finds the place of a texel that lies outside the texture.
    fn wrap(&self, axis: usize, at: i32) -> usize {
        let extent = self.extent(axis);
        let repeats = self.word >> (16 + axis) & 1 != 0;
        let mirrors = self.word >> (18 + axis) & 1 != 0;

        let within = match repeats {
            false => at.clamp(0, extent - 1),
            true if mirrors && at & extent != 0 => extent - 1 - (at & (extent - 1)),
            true => at & (extent - 1),
        };

        within as usize
    }

    fn byte(&self, at: usize) -> u8 {
        self.memory.texels[at % TEXEL_BYTES]
    }

    fn colour(&self, index: u8) -> u16 {
        let at = (self.palette + usize::from(index) * 2) % PALETTE_BYTES;
        u16::from_le_bytes([self.memory.palettes[at], self.memory.palettes[at + 1]])
    }
}
