use perihelion_graphics::Colour;

/// Values as shaders read them.
#[derive(Debug, Default)]
pub struct Bytes(pub Vec<u8>);

impl Bytes {
    /// Adds numbers.
    pub fn floats(&mut self, numbers: &[f32]) {
        self.0
            .extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
    }

    /// Adds whole numbers.
    pub fn whole(&mut self, numbers: &[u32]) {
        self.0
            .extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
    }

    /// Adds a colour of five bits for each component, and a fourth number.
    pub fn colour(&mut self, colour: u16, last: f32) {
        let [red, green, blue] = [0, 5, 10].map(|shift| match colour >> shift & 31 {
            0 => 0.0,
            part => f32::from(part * 2 + 1) / 63.0,
        });
        self.floats(&[red, green, blue, last]);
    }
}

/// Packs a colour and a fourth number into the four bytes of a pixel.
pub fn pixel([red, green, blue]: Colour, last: i32) -> [u8; 4] {
    [red, green, blue, last as u8]
}
