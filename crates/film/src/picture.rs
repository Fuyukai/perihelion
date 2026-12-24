/// One component of a picture.
#[derive(Debug, Clone, Default)]
pub struct Plane {
    /// Width and height.
    pub size: [usize; 2],
    /// Values, row by row.
    pub samples: Vec<u8>,
}

impl Plane {
    fn new(size: [usize; 2], value: u8) -> Self {
        Self {
            size,
            samples: vec![value; size[0] * size[1]],
        }
    }

    /// Returns the value at a place, or at the edge next to it.
    pub fn nearest(&self, [x, y]: [i32; 2]) -> i32 {
        let [column, row] = [(x, self.size[0]), (y, self.size[1])]
            .map(|(at, size)| (at.max(0) as usize).min(size - 1));
        i32::from(self.samples[row * self.size[0] + column])
    }

    /// Returns part of a row, if it is inside.
    pub fn row(&self, [x, y]: [usize; 2], length: usize) -> Option<&[u8]> {
        let start = y * self.size[0] + x;
        self.samples
            .get(start..start + length)
            .filter(|_| x + length <= self.size[0])
    }

    /// Returns part of a row for changing it, if it is inside.
    pub fn row_mut(&mut self, [x, y]: [usize; 2], length: usize) -> Option<&mut [u8]> {
        let width = self.size[0];
        let start = y * width + x;
        self.samples
            .get_mut(start..start + length)
            .filter(|_| x + length <= width)
    }
}

/// A picture, with its brightness and two components for the colour at half the size.
#[derive(Debug, Clone, Default)]
pub struct Picture {
    /// Brightness, orange, and green.
    pub planes: [Plane; 3],
}

impl Picture {
    /// Makes a black picture.
    pub fn new([width, height]: [usize; 2]) -> Self {
        let colour = Plane::new([width / 2, height / 2], 0x80);

        Self {
            planes: [Plane::new([width, height], 0), colour.clone(), colour],
        }
    }

    /// Returns the colours row by row, with five bits for each component.
    pub fn colours(&self) -> Vec<u16> {
        /// What every other pixel loses, so that fewer colours look like more.
        const DITHER: i32 = 4;
        const VISIBLE: i32 = 1 << 15;

        let [light, orange, green] = &self.planes;
        let [width, height] = light.size;
        let places = (0..height).flat_map(|y| (0..width).map(move |x| [x, y]));

        places
            .zip(&light.samples)
            .map(|([x, y], light)| {
                let at = y / 2 * (width / 2) + x / 2;
                let [orange, green] =
                    [orange, green].map(|plane| i32::from(plane.samples[at]) - 0x80);
                let light = i32::from(*light) - if (x + y) % 2 == 1 { DITHER } else { 0 };

                let [red, green, blue] = [
                    light + orange - green,
                    light + green,
                    light - orange - green,
                ]
                .map(|component| component.clamp(0, 0xff) >> 3);
                (red | green << 5 | blue << 10 | VISIBLE) as u16
            })
            .collect()
    }
}
