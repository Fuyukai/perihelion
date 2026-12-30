use super::Matrix;

/// Units of a coordinate that make a distance of one.
const ONE: f64 = 4096.0;

/// A place to see a scene from, as its own camera sees it: to the right, up, and back.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Viewpoint {
    /// How far it is from the scene's own camera, where 4096 stands for one.
    pub eye: [f64; 3],
    /// How far it is turned to the right, in radians.
    pub yaw: f64,
    /// How far it is turned up, in radians.
    pub pitch: f64,
    /// Whether everything is seen through one lens that keeps proportions, instead of the scene's own.
    pub is_natural: bool,
}

impl Viewpoint {
    /// How high the view through the natural lens is at a distance of two, for an angle of 45 degrees.
    pub const NATURAL_HEIGHT: f64 = 0.414;

    /// Tells whether it is that of the scene's own camera.
    pub fn is_usual(&self) -> bool {
        *self == Self::default()
    }

    /// Moves it to its own right, up, and back.
    pub fn fly(&mut self, way: [f64; 3]) {
        /// Farther away than any scene can be seen from.
        const FARTHEST: f64 = 1000.0 * ONE;

        for (part, axis) in way.into_iter().zip(self.axes()) {
            for (place, share) in self.eye.iter_mut().zip(axis) {
                *place = (*place + part * share).clamp(-FARTHEST, FARTHEST);
            }
        }
    }

    /// Returns the matrix that places vertices and then applies a lens, as seen from here.
    ///
    /// `aspect` is the width of the picture for a height of one. Lenses without perspective show panels and signs, which stay where they are.
    pub(super) fn look(&self, position: &Matrix, lens: &Matrix, aspect: f64) -> Matrix {
        if view_height(lens).is_none() {
            return position.then(lens);
        }

        let seen = multiply(&numbers(position), &self.rows());
        let mut lens = numbers(lens);
        if self.is_natural {
            straighten(&mut lens, aspect);
        }

        let shown = multiply(&seen, &lens);
        Matrix(shown.map(|row| row.map(|part| (part * ONE).floor() as i32)))
    }

    /// Returns the directions to the right, up, and back.
    fn axes(&self) -> [[f64; 3]; 3] {
        let [sine, cosine] = [self.yaw.sin(), self.yaw.cos()];
        let [rise, level] = [self.pitch.sin(), self.pitch.cos()];

        [
            [cosine, 0.0, sine],
            [-sine * rise, level, cosine * rise],
            [-sine * level, -rise, cosine * level],
        ]
    }

    /// Returns the matrix that moves the scene in front of it.
    fn rows(&self) -> [[f64; 4]; 4] {
        let axes = self.axes();
        let mut rows = [[0.0; 4]; 4];

        for (column, axis) in axes.iter().enumerate() {
            for (row, part) in axis.iter().enumerate() {
                rows[row][column] = *part;
                rows[3][column] -= self.eye[row] / ONE * part;
            }
        }
        rows[3][3] = 1.0;

        rows
    }
}

/// Returns how high the view through a lens is at a distance of two, if it has perspective.
///
/// That is the tangent of half its angle.
pub(super) fn view_height(lens: &Matrix) -> Option<f64> {
    let [scale, distance] = [lens.0[1][1], lens.0[2][3]].map(f64::from);
    (distance != 0.0 && scale != 0.0).then(|| (distance / scale).abs())
}

/// Gives a lens the natural angle, and lets it look straight ahead.
fn straighten(lens: &mut [[f64; 4]; 4], aspect: f64) {
    for row in lens.iter_mut() {
        row[0] = 0.0;
        row[1] = 0.0;
    }

    let height = Viewpoint::NATURAL_HEIGHT / lens[2][3].abs();
    lens[0][0] = 1.0 / (height * aspect);
    lens[1][1] = 1.0 / height;
}

fn numbers(matrix: &Matrix) -> [[f64; 4]; 4] {
    matrix.0.map(|row| row.map(|part| f64::from(part) / ONE))
}

fn multiply(first: &[[f64; 4]; 4], next: &[[f64; 4]; 4]) -> [[f64; 4]; 4] {
    first.map(|row| {
        std::array::from_fn(|column| (0..4).map(|at| row[at] * next[at][column]).sum::<f64>())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lens that only puts the distance into the last column.
    const LENS: Matrix = Matrix([
        [4096, 0, 0, 0],
        [0, 4096, 0, 0],
        [0, 0, 4096, -4096],
        [0; 4],
    ]);

    /// Returns where the origin of a model at a place is seen.
    fn seen(viewpoint: &Viewpoint, place: [i32; 3]) -> [i32; 4] {
        let mut position = Matrix::IDENTITY;
        position.0[3][..3].copy_from_slice(&place);

        viewpoint.look(&position, &LENS, 1.0).0[3]
    }

    #[test]
    fn flies_where_it_looks() {
        let mut viewpoint = Viewpoint {
            yaw: std::f64::consts::FRAC_PI_2,
            ..Viewpoint::default()
        };

        // What was to the right is now ahead, and closer after some way.
        assert_eq!(seen(&viewpoint, [8192, 0, 0]), [0, 0, -8192, 8192]);
        viewpoint.fly([0.0, 0.0, -4096.0]);
        assert_eq!(seen(&viewpoint, [8192, 0, 0]), [0, 0, -4096, 4096]);
    }

    #[test]
    fn looks_up() {
        let viewpoint = Viewpoint {
            pitch: std::f64::consts::FRAC_PI_2,
            ..Viewpoint::default()
        };

        assert_eq!(seen(&viewpoint, [0, 8192, 0]), [0, 0, -8192, 8192]);
    }

    #[test]
    fn natural_lens_looks_straight_ahead() {
        let mut lens = LENS;
        lens.0[2][1] = 9000;
        let viewpoint = Viewpoint {
            is_natural: true,
            ..Viewpoint::default()
        };

        let mut position = Matrix::IDENTITY;
        position.0[3][2] = -8192;
        let [x, y, _, distance] = viewpoint.look(&position, &lens, 1.5).0[3];
        assert_eq!([x, y, distance], [0, 0, 8192]);
    }
}
