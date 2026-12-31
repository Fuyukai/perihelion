use std::sync::Arc;

/// The name of a picture that a screen shows, for those that are made from it later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keepsake {
    /// The screen: the lower one is 0, and the upper one is 1.
    pub layer: usize,
    /// Its number. Later pictures have higher ones.
    pub number: u32,
}

/// A texture that shows a quarter of the rows and columns of an earlier picture.
///
/// Its texels are colours, and it is as large as the picture is then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Relay {
    /// The picture.
    pub source: Keepsake,
    /// Where the texture starts in memory.
    pub texels: usize,
}

/// Sprites on the white spots of an earlier picture, before everything but other sprites.
#[derive(Debug, Clone)]
pub struct Glitter {
    /// The picture.
    pub source: Keepsake,
    /// Column and row of the first spot in each row that has any.
    pub starts: Vec<[i32; 2]>,
    /// How bright the sprites and what is behind them show, in sixteenths.
    pub glow: [i32; 2],
    /// What they look like.
    pub looks: Arc<GlitterLooks>,
}

impl Glitter {
    /// Distance between two spots, and between two rows of them.
    pub const STEP: usize = 8;
    /// Number of different sprites, which take turns.
    pub const LOOKS: usize = 7;
    /// Width and height of a sprite, whose middle is on the spot.
    pub const SIZE: usize = 16;
}

/// The sprites of glitter next to each other, row by row.
///
/// Each pixel has six bits for each of red, green, and blue, and then whether there is anything.
pub type GlitterLooks = [[u8; 4]; Glitter::LOOKS * Glitter::SIZE * Glitter::SIZE];
