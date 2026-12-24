use crate::picture::Plane;

/// A square whose surroundings are already known.
#[derive(Debug, Clone, Copy)]
pub struct Block {
    /// Its corner.
    pub corner: [i32; 2],
    /// Its width and height.
    pub size: i32,
}

/// How a block follows from what is around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// It continues in the direction with this number.
    Direction(u8),
    /// It leads over from its top and left to a value at the opposite corner.
    Slope,
    /// It has the mean of its surroundings.
    Mean,
    /// It stays as it is.
    Keep,
}

impl Mode {
    /// Returns the mode with a number.
    pub const fn new(number: u8) -> Self {
        match number {
            2 => Self::Slope,
            3 => Self::Mean,
            9.. => Self::Keep,
            _ => Self::Direction(number),
        }
    }
}

impl Block {
    /// Fills the block. `read_bend` returns how far the corner of a slope is from the mean
    /// of its neighbours.
    pub fn fill(self, plane: &mut Plane, mode: Mode, read_bend: impl FnOnce() -> i32) {
        match mode {
            Mode::Direction(number) => {
                for y in 0..self.size {
                    for x in 0..self.size {
                        let value = self.continued(plane, number, [x, y]);
                        self.set(plane, [x, y], value);
                    }
                }
            }
            Mode::Slope => self.slope(plane, read_bend()),
            Mode::Mean => {
                let value = self.mean(plane);
                for y in 0..self.size {
                    for x in 0..self.size {
                        self.set(plane, [x, y], value);
                    }
                }
            }
            Mode::Keep => {}
        }
    }

    fn set(self, plane: &mut Plane, [x, y]: [i32; 2], value: i32) {
        let at = [self.corner[0] + x, self.corner[1] + y].map(|part| part as usize);
        if let Some([sample]) = plane.row_mut(at, 1) {
            *sample = value as u8;
        }
    }

    /// Returns a value next to the block, or in it.
    fn near(self, plane: &Plane, at: [i32; 2]) -> i32 {
        let [x, y] = match at {
            [-1, y] if y >= self.size => [-1, self.size - 1],
            [-1, -2] => [0, -1],
            [-2, -1] => [-1, 0],
            _ => at,
        };
        plane.nearest([self.corner[0] + x, self.corner[1] + y])
    }

    /// Returns the value of a pixel in a block that continues in a direction.
    fn continued(self, plane: &Plane, direction: u8, [x, y]: [i32; 2]) -> i32 {
        let near = |x: i32, y: i32| self.near(plane, [x, y]);
        let half = |a: i32, b: i32| (a + b + 1) >> 1;
        let across = |x: i32, y: i32| smooth([near(x - 1, y), near(x, y), near(x + 1, y)]);
        let down = |x: i32, y: i32| smooth([near(x, y - 1), near(x, y), near(x, y + 1)]);

        match (direction, x, y) {
            (0, ..) => near(x, y - 1),
            (1, ..) => near(x - 1, y),

            (4, ..) if x % 2 == 0 => half(near(-1, y + x / 2), near(-1, y + x / 2 + 1)),
            (4, ..) => down(-1, y + x / 2 + 1),

            (5, 0, _) => half(near(-1, y - 1), near(-1, y)),
            (5, _, 0) => across(x - 2, -1),
            (5, 1, _) => down(-1, y - 1),
            (5, ..) => near(x - 2, y - 1),

            (6, _, 0) => half(near(x - 1, -1), near(x, -1)),
            (6, 0, _) => down(-1, y - 2),
            (6, _, 1) => across(x - 1, -1),
            (6, ..) => near(x - 1, y - 2),

            (7, 0, 0) => smooth([near(-1, 0), near(-1, -1), near(0, -1)]),
            (7, 0, _) => smooth([near(-1, y), near(-1, y - 1), near(-1, y - 2)]),
            (7, _, 0) => smooth([near(x - 2, -1), near(x - 1, -1), near(x, -1)]),
            (7, ..) => near(x - 1, y - 1),

            (_, _, 0) => half(near(x, -1), near(x + 1, -1)),
            (_, _, 1) => across(x + 1, -1),
            _ if x < self.size - 1 => near(x + 1, y - 2),
            _ if y % 2 == 0 => half(near(y / 2 + self.size - 1, -1), near(y / 2 + self.size, -1)),
            _ => across(y / 2 + self.size, -1),
        }
    }

    fn mean(self, plane: &Plane) -> i32 {
        const MIDDLE: i32 = 0x80;

        let [has_left, has_top] = self.corner.map(|part| part > 0);
        let sum = |place: fn(i32) -> [i32; 2]| -> i32 {
            (0..self.size).map(|at| self.near(plane, place(at))).sum()
        };
        let left = if has_left { sum(|y| [-1, y]) } else { 0 };
        let top = if has_top { sum(|x| [x, -1]) } else { 0 };

        let count = self.size * (i32::from(has_left) + i32::from(has_top));
        if count == 0 {
            MIDDLE
        } else {
            (2 * (left + top) + count) / (2 * count)
        }
    }

    fn slope(self, plane: &mut Plane, bend: i32) {
        const LARGE: i32 = 16;

        // Large blocks are calculated with half the precision.
        let adjust = |value: i32| {
            if self.size == LARGE {
                (value + 1) >> 1
            } else {
                value
            }
        };
        let last = self.size - 1;
        let shift = if self.size == 4 { 2 } else { 3 };

        let top: Vec<_> = (0..self.size).map(|x| self.near(plane, [x, -1])).collect();
        let left: Vec<_> = (0..self.size).map(|y| self.near(plane, [-1, y])).collect();
        let [bottom, right] = [self.near(plane, [-1, last]), self.near(plane, [last, -1])];
        let corner = (bottom + right + 1) / 2 + 2 * bend;
        let steps = |edge: &[i32], end: i32| -> Vec<i32> {
            let turn = adjust(corner - end);
            edge.iter()
                .zip(1..)
                .map(|(value, at)| adjust(((end - value) << shift) + turn * at))
                .collect()
        };
        let [down, across] = [steps(&top, bottom), steps(&left, right)];

        for (y, (left, across)) in (0..).zip(left.iter().zip(&across)) {
            for (x, (top, down)) in (0..).zip(top.iter().zip(&down)) {
                let change = (down * (y + 1) + across * (x + 1)) >> (2 * shift);
                self.set(plane, [x, y], (top + left + change + 1) / 2);
            }
        }
    }
}

/// Returns the mean of three values, in which the middle one counts twice.
const fn smooth([a, b, c]: [i32; 3]) -> i32 {
    (a + 2 * b + c + 2) >> 2
}
