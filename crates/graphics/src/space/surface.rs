//! Divides polygons into triangles that do not depend on where the edges of the screen are.

use super::geometry::{Polygon, Vertex};

/// Cells on each side of an uneven quadrilateral.
const CELLS: usize = 4;
/// Points on each side of it.
pub(super) const SIDE: usize = CELLS + 1;
/// The corners of the triangles in an uneven quadrilateral, as numbers of its points.
pub(super) const GRID: [[u32; 3]; CELLS * CELLS * 2] = {
    let mut triangles = [[0; 3]; CELLS * CELLS * 2];
    let mut cell = 0;
    while cell < CELLS * CELLS {
        let a = (cell / CELLS * SIDE + cell % CELLS) as u32;
        let [b, c, d] = [a + 1, a + 1 + SIDE as u32, a + SIDE as u32];
        triangles[cell * 2] = [a, b, c];
        triangles[cell * 2 + 1] = [a, c, d];
        cell += 1;
    }
    triangles
};

/// A point of a polygon. Everything in it changes evenly between two of them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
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
            shade: vertex.shade.map(f64::from),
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

/// Passes on the visible triangles of a polygon: some points, and the numbers of those at the corners of each triangle.
///
/// The hardware fills polygons line by line, so the texture of an uneven quadrilateral has no crease.
/// Two triangles would have one, and many small ones hide it.
pub(super) fn triangles(polygon: &Polygon, mut add: impl FnMut(&[Point], &[[u32; 3]])) {
    let is_cut = polygon.vertices.iter().any(|vertex| vertex.clipped);
    let mut add = |points: &[Point], triangles: &[[u32; 3]]| {
        if !is_cut || points.iter().all(is_visible) {
            add(points, triangles);
            return;
        }

        for corners in triangles {
            let triangle = corners.map(|at| points[at as usize]);
            if triangle.iter().all(is_visible) {
                add(&triangle, &[[0, 1, 2]]);
            } else {
                visible(&triangle)
                    .iter()
                    .for_each(|part| add(part, &[[0, 1, 2]]));
            }
        }
    };

    match polygon.whole() {
        [a, b, c, d] => {
            let corners = [a, b, c, d].map(Point::new);
            if is_uneven(
                corners.map(|corner| corner.place),
                corners.map(|corner| corner.texture),
            ) {
                add(grid(&corners).as_flattened(), &GRID);
            } else {
                add(&corners, &[[0, 1, 2], [0, 2, 3]]);
            }
        }
        [a, b, c] => add(&[a, b, c].map(Point::new), &[[0, 1, 2]]),
        _ => {}
    }
}

/// Tells whether a point is inside the visible space.
fn is_visible(point: &Point) -> bool {
    point.place[..3]
        .iter()
        .all(|part| part.abs() <= point.place[3])
}

/// Tells whether opposite sides of a quadrilateral are far from equal, on the screen or in its texture.
pub(super) fn is_uneven(places: [[f64; 4]; 4], textures: [[f64; 2]; 4]) -> bool {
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

    exceeds(places, LIMIT) || exceeds(textures, LIMIT)
}

/// Returns points all over a quadrilateral, from which [`GRID`] makes small triangles.
fn grid(corners: &[Point; 4]) -> [[Point; SIDE]; SIDE] {
    std::array::from_fn(|row| {
        let [left, right] = grid_row(corners, row);
        std::array::from_fn(|column| grid_point(&left, &right, column))
    })
}

/// Returns the ends of a row of points all over a quadrilateral.
pub(super) fn grid_row([a, b, c, d]: &[Point; 4], row: usize) -> [Point; 2] {
    let share = row as f64 / CELLS as f64;
    [a.toward(d, share), b.toward(c, share)]
}

/// Returns a point of a row between its ends.
pub(super) fn grid_point(left: &Point, right: &Point, column: usize) -> Point {
    left.toward(right, column as f64 / CELLS as f64)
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
