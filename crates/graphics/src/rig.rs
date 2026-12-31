use perihelion_fixed::{ONE, dot, sine_cosine};

use crate::Matrix;

/// Rows of a matrix without its last column, where 4096 stands for one.
pub type Rows = [[i32; 3]; 4];

/// The matrix that changes nothing.
pub(crate) const UNIT: Rows = [[ONE, 0, 0], [0, ONE, 0], [0, 0, ONE], [0; 3]];

/// Applies a change to the space that a matrix describes.
fn nest(outer: &Rows, inner: &Rows) -> Rows {
    let mut rows: Rows = inner.map(|row| {
        std::array::from_fn(|column| {
            (0..3).fold(0_i32, |sum, at| {
                let part = (i64::from(outer[at][column]) * i64::from(row[at])) >> 12;
                sum.wrapping_add(part as i32)
            })
        })
    });
    for (value, start) in rows[3].iter_mut().zip(outer[3]) {
        *value = value.wrapping_add(start);
    }

    rows
}

/// Where vertices are, and which way normals point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame3 {
    /// Matrix for positions.
    pub position: Rows,
    /// Matrix for directions.
    pub direction: Rows,
}

impl Frame3 {
    /// Moves the origin.
    pub fn shift(&mut self, by: [i32; 3]) {
        if by != [0; 3] {
            self.position = nest(&self.position, &[UNIT[0], UNIT[1], UNIT[2], by]);
        }
    }

    /// Turns around the first, the second, or the third axis.
    pub fn turn(&mut self, axis: usize, angle: u16) {
        if angle == 0 {
            return;
        }

        let [sine, cosine] = sine_cosine(angle);
        let [next, last] = [(axis + 1) % 3, (axis + 2) % 3];
        let mut rows = UNIT;
        rows[next][next] = cosine;
        rows[next][last] = sine;
        rows[last][next] = -sine;
        rows[last][last] = cosine;

        self.position = nest(&self.position, &rows);
        self.direction = nest(&self.direction, &rows);
    }

    /// Changes the size of what follows.
    pub fn scale(&mut self, by: [i32; 3]) {
        if by != [ONE; 3] {
            let mut rows = UNIT;
            for axis in 0..3 {
                rows[axis][axis] = by[axis];
            }
            self.position = nest(&self.position, &rows);
        }
    }
}

/// The point from which a scene is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Camera {
    /// Position.
    pub eye: [i32; 3],
    /// Pitch and yaw, of which 65,536 make a turn.
    pub angles: [u16; 2],
    /// The matrix that moves the scene in front of the camera.
    pub rows: Rows,
}

impl Camera {
    /// Returns a camera that looks at a point from a distance.
    pub fn around(target: [i32; 3], angles: [u16; 2], distance: i32) -> Self {
        /// Distance from the line straight up or down under which the original has no steady picture.
        const NEAR_POLE: i32 = 0x100;

        let [[rise, level], [sine, cosine]] = angles.map(sine_cosine);
        let level = (level * distance) >> 12;
        let away = [
            (level * sine) >> 12,
            (rise * distance) >> 12,
            (level * cosine) >> 12,
        ];
        let eye = [0, 1, 2].map(|axis| target[axis] + away[axis]);

        let back = normalise(away);
        let right = if distance != 0 && level.abs() < NEAR_POLE {
            // Too little of the way leads aside to tell which side that is.
            let side = if level < 0 { -1 } else { 1 };
            [cosine * side, 0, -sine * side]
        } else {
            normalise(cross([0, ONE, 0], back))
        };
        let up = cross(back, right);
        let axes = [right, up, back];

        Self {
            eye,
            angles,
            rows: [
                axes.map(|axis| axis[0]),
                axes.map(|axis| axis[1]),
                axes.map(|axis| axis[2]),
                axes.map(|axis| -dot(eye, axis)),
            ],
        }
    }

    /// Returns the frame in which the scene's models stand.
    pub const fn frame(&self) -> Frame3 {
        Frame3 {
            position: self.rows,
            direction: self.rows,
        }
    }
}

/// How a camera maps what it sees to the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lens {
    /// Sine and cosine of half the vertical angle of view.
    pub angle: [i32; 2],
    /// Distances between which things are visible.
    pub range: [i32; 2],
    /// Factor that applies to the whole matrix.
    pub scale: i32,
    /// Width of the picture for a height of one.
    pub aspect: i32,
    /// How far the picture moves down, in units of the nearest visible plane.
    pub shift: i32,
}

impl Lens {
    /// Returns the matrix for the projection.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the original calculates the width with floating-point numbers"
    )]
    pub fn matrix(&self) -> Matrix {
        let [sine, cosine] = self.angle;
        let [near, far] = self.range;

        let top = near * sine / cosine;
        let width = f64::from(near) * f64::from(self.aspect) / f64::from(ONE);
        let right = (f64::from(sine) * width / f64::from(cosine)) as i32;

        let inverse = |length: i32| {
            let inverse = (1_i64 << 44) / i64::from(length);
            inverse * i64::from(self.scale) / i64::from(ONE)
        };
        let times = |value: i32, inverse: i64| {
            ((i64::from(value).wrapping_mul(inverse)).wrapping_add(1 << 31) >> 32) as i32
        };

        let [across, down, depth] = [right * 2, top * 2, near - far].map(inverse);
        let product = ((i64::from(near * 2) * i64::from(far) + 0x800) >> 12) as i32;

        Matrix([
            [times(near * 2, across), 0, 0, 0],
            [0, times(near * 2, down), 0, 0],
            [
                0,
                times(self.shift * 2, down),
                times(near + far, depth),
                -self.scale,
            ],
            [0, 0, times(product, depth), 0],
        ])
    }
}

fn cross(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [0, 1, 2].map(|axis| {
        let [next, last] = [(axis + 1) % 3, (axis + 2) % 3];
        let area =
            i64::from(a[next]) * i64::from(b[last]) - i64::from(a[last]) * i64::from(b[next]);
        ((area + 0x800) >> 12) as i32
    })
}

/// Gives a vector the length of one, rounded as by the hardware's divider and square root.
fn normalise(vector: [i32; 3]) -> [i32; 3] {
    let square: i64 = vector.iter().map(|part| i64::from(*part).pow(2)).sum();
    if square == 0 {
        return vector;
    }

    let inverse = (1_i64 << 56) / square;
    let length = (square * 4).isqrt();
    let factor = inverse.wrapping_mul(length);

    vector.map(|part| {
        let part = (factor.wrapping_mul(i64::from(part)) >> 32) as i32;
        (part + ONE) >> 13
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_stay_put_across_a_pole() {
        let right = |pitch| {
            Camera::around([0; 3], [pitch, 0x2000], 0x4000)
                .rows
                .map(|row| row[0])
        };
        let [before, at, after] = [0xbe00, 0xc000, 0xc008].map(right);

        // Beyond the pole, the camera is upside down.
        for axis in [0, 2] {
            assert!(before[axis].abs_diff(-at[axis]) < 0x40);
            assert!(at[axis].abs_diff(after[axis]) < 0x40);
        }
    }
}
