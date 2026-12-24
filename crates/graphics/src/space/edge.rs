/// A way from one value to another along a line of pixels, with perspective.
#[derive(Debug, Clone, Copy)]
pub(super) struct Blend {
    start: i32,
    length: i32,
    /// Bits after the point of the factor.
    precision: u32,
    /// Whether perspective makes no difference.
    is_even: bool,
    /// Distances at the start and the end, as the hardware's divider takes them.
    numerator: i32,
    divisors: [i32; 2],
    at: i32,
    factor: i64,
}

impl Blend {
    /// Blends over the pixels of a line. The distances are those of the two ends.
    pub fn along_line(ends: [i32; 2], distances: [i32; 2]) -> Self {
        Self {
            start: ends[0],
            length: ends[1] - ends[0],
            precision: 8,
            is_even: distances[0] == distances[1] && distances[0] & 0x7f == 0,
            numerator: distances[0],
            divisors: distances,
            at: 0,
            factor: 0,
        }
    }

    /// Blends over the lines of an edge. The divider takes one bit less of each distance.
    pub fn along_edge(ends: [i32; 2], distances: [i32; 2]) -> Self {
        let [from, to] = distances;
        Self {
            precision: 9,
            is_even: from == to && from & 0x7e == 0,
            numerator: from >> 1,
            divisors: [(from + (from & !to & 1)) >> 1, to >> 1],
            ..Self::along_line(ends, distances)
        }
    }

    /// Goes to a pixel.
    pub fn go_to(&mut self, place: i32) {
        self.at = place - self.start;
        if self.length == 0 {
            return;
        }

        let numerator = (self.at.wrapping_mul(self.numerator) as u32) << self.precision;
        let divisor = self.at.wrapping_mul(self.divisors[0]) as u32;
        let divisor =
            divisor.wrapping_add((self.length - self.at).wrapping_mul(self.divisors[1]) as u32);
        self.factor = numerator.checked_div(divisor).unwrap_or_default().into();
    }

    /// Returns the value at the pixel.
    pub fn value(&self, from: i32, to: i32) -> i32 {
        if !self.is_even {
            return self.depth(from, to);
        }
        if self.length == 0 || from == to {
            return from;
        }

        let [at, length] = [self.at, self.length].map(i64::from);
        let change = i64::from(to) - i64::from(from);
        if change > 0 {
            from + (change * at / length) as i32
        } else {
            to + (-change * (length - at) / length) as i32
        }
    }

    /// Returns the depth at the pixel, which perspective always affects.
    pub fn depth(&self, from: i32, to: i32) -> i32 {
        if self.length == 0 || from == to {
            return from;
        }

        let change = i64::from(to) - i64::from(from);
        if change > 0 {
            from + ((change * self.factor) >> self.precision) as i32
        } else {
            to + ((-change * ((1 << self.precision) - self.factor)) >> self.precision) as i32
        }
    }
}

/// How much of the pixels at an edge the polygon covers, of 32 parts.
#[derive(Debug, Clone, Copy)]
pub(super) enum Coverage {
    /// The same for all pixels of the line.
    Even(u8),
    /// It changes by a step with each pixel. Both have ten bits, of which five are after the point.
    Slanted { start: i32, step: i32 },
}

/// The left or the right edge of a polygon, from one vertex to the next.
#[derive(Debug, Clone, Copy)]
pub(super) struct Edge {
    is_right: bool,
    pub blend: Blend,
    /// Pixels to the side for each line, with 18 bits after the point.
    slope: i32,
    leans_left: bool,
    /// Distance from the first vertex, with 18 bits after the point.
    distance: i32,
    first: i32,
    range: [i32; 2],
    width: i32,
    height: i32,
    line: i32,
}

const ONE: i32 = 1 << 18;

impl Edge {
    /// Creates the edge between two points on the screen, and goes to a line.
    pub fn new(is_right: bool, points: [[i32; 2]; 2], distances: [i32; 2], line: i32) -> Self {
        let [[x0, y0], [x1, y1]] = points;
        let leans_left = x1 < x0;
        let range = if x0 == x1 {
            [x0, x0]
        } else {
            [x0.min(x1), x0.max(x1) - 1]
        };
        let width = range[1] + 1 - range[0];
        let height = y1 - y0;

        // The hardware multiplies with the reciprocal of the height, instead of dividing by it.
        let slope = match height {
            0 => 0,
            height if height == width && width != 1 => ONE,
            height => ((x1 - x0) * (ONE / height)).abs(),
        };

        let is_flat = slope > ONE;
        let half = ONE / 2;
        let offset = match (is_flat, leans_left) {
            (true, true) if is_right => half + ONE,
            (true, true) => slope - half + ONE,
            (true, false) if is_right => slope - half,
            (true, false) => half,
            (false, true) if slope != 0 => ONE,
            (false, _) => 0,
        };

        let early = i32::from(slope >= ONE && is_right != leans_left);
        let mut blend = Blend::along_edge([y0 - early, y1 - early], distances);
        blend.go_to(line);

        Self {
            is_right,
            blend,
            slope,
            leans_left,
            distance: offset + (line - y0) * slope,
            first: x0,
            range,
            width,
            height,
            line,
        }
    }

    /// Goes to the next line.
    pub fn advance(&mut self) {
        self.distance += self.slope;
        self.line += 1;
        self.blend.go_to(self.line);
    }

    /// Returns the pixel of the edge on the line.
    pub fn place(&self) -> i32 {
        let distance = self.distance >> 18;
        let place = if self.leans_left {
            self.first - distance
        } else {
            self.first + distance
        };
        place.clamp(self.range[0], self.range[1])
    }

    pub fn is_upright(&self) -> bool {
        self.slope == 0
    }

    /// Returns how many pixels of the line belong to the edge, and how much of them is covered.
    ///
    /// `crossed` tells that the left edge is on the right, which confuses the hardware.
    pub fn span(&self, crossed: bool) -> (i32, Coverage) {
        if self.slope > ONE {
            return self.flat_span(crossed);
        }

        if self.slope == 0 {
            return (1, Coverage::Even(if crossed { 0 } else { 31 }));
        }

        let covered = ((self.distance >> 9) + (self.slope >> 10)) >> 4;
        let covered = if covered >> 5 == self.distance >> 18 {
            covered & 31
        } else {
            31
        };
        let opens = self.is_right != self.leans_left;
        let covered = if opens == crossed {
            31 - covered
        } else {
            covered
        };

        (1, Coverage::Even(covered as u8))
    }

    fn flat_span(&self, crossed: bool) -> (i32, Coverage) {
        let at = self.distance >> 18;
        let mut length = if self.is_right != self.leans_left {
            at - ((self.distance - self.slope) >> 18)
        } else {
            ((self.distance + self.slope) >> 18) - at
        };
        if crossed && !self.is_right {
            length = 1;
        }

        let mut start = if self.leans_left { self.width - at } else { at };
        if self.is_right {
            start += 1 - length;
        }

        let start = (((start << 10) + 0x1ff) * self.height / self.width) & 0x3ff;
        let coverage = Coverage::Slanted {
            start: if start == 0x3ff { 0 } else { start },
            step: ((self.height << 10) / self.width) & 0x3ff,
        };

        (if crossed { 1 } else { length }, coverage)
    }
}
