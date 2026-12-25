//! Divides polygons into triangles that do not depend on where the edges of the screen are.

use super::geometry::{Polygon, Vertex};

/// Cells on each side of an uneven quadrilateral.
const CELLS: usize = 4;

/// A point of a polygon. Everything in it changes evenly between two of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Point {
    /// Position in the visible space, with the distance from the viewer last.
    pub place: [f64; 4],
    /// Components of the colour, up to 511.
    pub shade: [f64; 3],
    /// Point of the texture, in sixteenths.
    pub texture: [f64; 2],
}

impl Point {
    fn new(vertex: &Vertex) -> Self {
        Self {
            place: vertex.place.map(f64::from),
            shade: vertex.drawn_colour().map(f64::from),
            texture: vertex.texture.map(f64::from),
        }
    }

    /// Returns the point at a share of the way to another one.
    fn toward(&self, other: &Self, share: f64) -> Self {
        fn mix<const COUNT: usize>(
            from: [f64; COUNT],
            to: [f64; COUNT],
            share: f64,
        ) -> [f64; COUNT] {
            std::array::from_fn(|at| from[at] + (to[at] - from[at]) * share)
        }

        Self {
            place: mix(self.place, other.place, share),
            shade: mix(self.shade, other.shade, share),
            texture: mix(self.texture, other.texture, share),
        }
    }
}

/// Returns the visible triangles of a polygon.
///
/// The hardware fills polygons line by line, so the texture of an uneven quadrilateral has no crease.
/// Two triangles would have one, and many small ones hide it.
pub(super) fn triangles(polygon: &Polygon) -> Vec<[Point; 3]> {
    let corners: Vec<_> = polygon.whole.iter().map(Point::new).collect();
    let whole = match corners[..] {
        [a, b, c, d] if is_uneven(&[a, b, c, d]) => grid(&[a, b, c, d]),
        [a, b, c, d] => vec![[a, b, c], [a, c, d]],
        [a, b, c] => vec![[a, b, c]],
        _ => Vec::new(),
    };
    if !polygon.vertices.iter().any(|vertex| vertex.clipped) {
        return whole;
    }

    whole.iter().flat_map(visible).collect()
}

/// Tells whether opposite sides of a quadrilateral are far from equal.
fn is_uneven([a, b, c, d]: &[Point; 4]) -> bool {
    /// The largest difference, compared with the diagonals.
    const LIMIT: f64 = 0.02;

    fn exceeds<const COUNT: usize>(points: [[f64; COUNT]; 4], limit: f64) -> bool {
        let [a, b, c, d] = points;
        let length =
            |part: &dyn Fn(usize) -> f64| (0..COUNT).map(|at| part(at).powi(2)).sum::<f64>().sqrt();
        let excess = length(&|at| a[at] + c[at] - b[at] - d[at]);
        let diagonals = length(&|at| a[at] - c[at]) + length(&|at| b[at] - d[at]);

        excess > diagonals * limit
    }

    exceeds([a, b, c, d].map(|point| point.place), LIMIT)
        || exceeds([a, b, c, d].map(|point| point.texture), LIMIT)
}

/// Divides a quadrilateral into small triangles.
fn grid([a, b, c, d]: &[Point; 4]) -> Vec<[Point; 3]> {
    let share = |step: usize| step as f64 / CELLS as f64;
    let point = |row: usize, column: usize| {
        let [left, right] = [a.toward(d, share(row)), b.toward(c, share(row))];
        left.toward(&right, share(column))
    };

    let cells = (0..CELLS).flat_map(|row| (0..CELLS).map(move |column| (row, column)));
    cells
        .flat_map(|(row, column)| {
            let [a, b] = [point(row, column), point(row, column + 1)];
            let [c, d] = [point(row + 1, column + 1), point(row + 1, column)];
            [[a, b, c], [a, c, d]]
        })
        .collect()
}

/// Returns the parts of a triangle inside the visible space.
fn visible(triangle: &[Point; 3]) -> Vec<[Point; 3]> {
    let mut corners = triangle.to_vec();
    for axis in 0..3 {
        for side in [1.0, -1.0] {
            corners = cut(&corners, |point| point.place[3] - side * point.place[axis]);
        }
    }

    let Some((first, others)) = corners.split_first() else {
        return Vec::new();
    };
    let pairs = others.windows(2);
    pairs.map(|pair| [*first, pair[0], pair[1]]).collect()
}

/// Cuts off everything on the far side of a plane. `room` tells how far inside a point is.
fn cut(corners: &[Point], room: impl Fn(&Point) -> f64) -> Vec<Point> {
    let mut result = Vec::with_capacity(corners.len() + 1);
    let following = corners.iter().cycle().skip(1);

    for (corner, next) in corners.iter().zip(following) {
        let [here, there] = [room(corner), room(next)];
        if here >= 0.0 {
            result.push(*corner);
        }
        if (here >= 0.0) != (there >= 0.0) {
            result.push(corner.toward(next, here / (here - there)));
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cutting_keeps_the_texture_in_place() {
        let point = |x: f64, y: f64| Point {
            place: [x, y, 0.0, 1.0],
            shade: [0.0; 3],
            texture: [x * 10.0, y * 10.0],
        };
        let triangles = visible(&[point(0.0, 0.0), point(3.0, 0.0), point(0.0, 3.0)]);

        assert!(!triangles.is_empty());
        for Point { place, texture, .. } in triangles.into_iter().flatten() {
            assert!(place[0] <= 1.0 && place[1] <= 1.0);
            assert!((texture[0] - place[0] * 10.0).abs() < 1e-9);
            assert!((texture[1] - place[1] * 10.0).abs() < 1e-9);
        }
    }

    #[test]
    fn triangles_out_of_sight_disappear() {
        let point = |x: f64, y: f64| Point {
            place: [x, y, 0.0, 1.0],
            shade: [0.0; 3],
            texture: [0.0; 2],
        };
        assert!(visible(&[point(2.0, 0.0), point(3.0, 0.0), point(2.0, 1.0)]).is_empty());
    }
}
