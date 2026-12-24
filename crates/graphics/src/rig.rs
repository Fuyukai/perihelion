use crate::Matrix;

/// Rows of a matrix without its last column, where 4096 stands for one.
pub type Rows = [[i32; 3]; 4];

const ONE: i32 = 0x1000;
const UNIT: Rows = [[ONE, 0, 0], [0, ONE, 0], [0, 0, ONE], [0; 3]];

/// Returns the sine and the cosine of an angle, of which 65,536 make a turn.
///
/// Both are multiples of 1/4096, and stay the same for 16 units of the angle.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the values lie between -4096 and 4096"
)]
pub fn sine_cosine(angle: u16) -> [i32; 2] {
    let (sine, cosine) = (f64::from(angle >> 4) * std::f64::consts::PI / 2048.0).sin_cos();
    [sine, cosine].map(|value| (value * f64::from(ONE) + 0.5).floor() as i32)
}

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
        let [[rise, level], [sine, cosine]] = angles.map(sine_cosine);
        let level = (level * distance) >> 12;
        let away = [
            (level * sine) >> 12,
            (rise * distance) >> 12,
            (level * cosine) >> 12,
        ];
        let eye = [0, 1, 2].map(|axis| target[axis] + away[axis]);

        let back = normalise(away);
        let right = normalise(cross([0, ONE, 0], back));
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
            [0, 0, times(near + far, depth), -self.scale],
            [0, 0, times(product, depth), 0],
        ])
    }
}

fn dot(a: [i32; 3], b: [i32; 3]) -> i32 {
    let sum: i64 = (0..3).map(|at| i64::from(a[at]) * i64::from(b[at])).sum();
    ((sum + 0x800) >> 12) as i32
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
