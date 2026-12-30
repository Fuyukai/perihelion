use super::geometry::Vertex;

/// Cuts off the parts of a polygon outside the visible space.
///
/// The first `kept` vertices come from the last polygon of a strip, and stay as they are.
/// If `far` is not set, polygons that reach behind the far end disappear as a whole.
pub(super) fn clip(corners: &[Vertex], kept: usize, far: bool) -> Vec<Vertex> {
    if kept == 0 && is_outside(corners) {
        return Vec::new();
    }

    let mut vertices = corners.to_vec();
    // Most polygons are visible as a whole.
    let is_whole = vertices
        .iter()
        .all(|vertex| (0..3).all(|axis| [1, -1].iter().all(|side| is_inside(vertex, axis, *side))));
    if is_whole {
        vertices.iter_mut().for_each(fill_colour);
        return vertices;
    }

    for axis in [2, 1, 0] {
        if axis == 2 && !far && vertices[kept..].iter().any(|v| v.place[2] > v.place[3]) {
            return Vec::new();
        }

        for side in [1, -1] {
            if !vertices.iter().all(|vertex| is_inside(vertex, axis, side)) {
                vertices = cut(&vertices, kept, axis, side);
            }
        }

        vertices.iter_mut().for_each(fill_colour);
    }

    vertices
}

/// Tells whether all vertices are so far behind the same plane that nothing can be visible.
fn is_outside(vertices: &[Vertex]) -> bool {
    /// More than what the points at which lines cross planes can be off.
    const MARGIN: i32 = 16;
    /// Farther away, the numbers of the hardware do not suffice.
    const LIMIT: i32 = 1 << 28;

    let is_exact = |vertex: &Vertex| {
        vertex
            .place
            .iter()
            .all(|part| (-LIMIT..LIMIT).contains(part))
    };
    let is_behind = |axis: usize, side: i32| {
        let mut vertices = vertices.iter();
        vertices.all(|vertex| side * vertex.place[axis] > vertex.place[3] + MARGIN)
    };

    vertices.iter().all(is_exact)
        && (0..3).any(|axis| [1, -1].into_iter().any(|side| is_behind(axis, side)))
}

/// Tells whether a vertex is on the near side of a plane.
fn is_inside(vertex: &Vertex, axis: usize, side: i32) -> bool {
    side.wrapping_mul(vertex.place[axis]) <= vertex.place[3]
}

/// Sets the bits of a colour that are not drawn.
fn fill_colour(vertex: &mut Vertex) {
    vertex.colour = vertex.colour.map(|part| part | 0xfff);
}

/// Cuts off everything on the far side of one plane.
fn cut(vertices: &[Vertex], kept: usize, axis: usize, side: i32) -> Vec<Vertex> {
    let inside = |vertex: &Vertex| is_inside(vertex, axis, side);
    let count = vertices.len();
    let mut result = vertices[..kept.min(count)].to_vec();

    for (at, vertex) in vertices.iter().enumerate().skip(kept) {
        if inside(vertex) {
            result.push(*vertex);
            continue;
        }

        let neighbours = [
            &vertices[(at + count - 1) % count],
            &vertices[(at + 1) % count],
        ];
        for neighbour in neighbours.into_iter().filter(|vertex| inside(vertex)) {
            result.push(cross(vertex, neighbour, axis, side));
        }
    }

    result
}

/// Returns the point at which the line between two vertices crosses a plane.
fn cross(outside: &Vertex, inside: &Vertex, axis: usize, side: i32) -> Vertex {
    let distance = |vertex: &Vertex| {
        i64::from(vertex.place[3]) - i64::from(side) * i64::from(vertex.place[axis])
    };
    let part = distance(outside);
    let whole = i64::from((part - distance(inside)) as i32);
    // Places too far away for the numbers of the hardware give a wrong point, but no error.
    let between = |from: i32, to: i32| {
        let way = i64::from(to.wrapping_sub(from)).wrapping_mul(part);
        let share = way.checked_div(whole).unwrap_or_default();
        i64::from(from).wrapping_add(share) as i32
    };

    let mut place = std::array::from_fn(|at| between(outside.place[at], inside.place[at]));
    place[axis] = side.wrapping_mul(place[3]);

    Vertex {
        place,
        colour: std::array::from_fn(|at| between(outside.colour[at], inside.colour[at])),
        texture: std::array::from_fn(|at| {
            i32::from(between(outside.texture[at], inside.texture[at]) as i16)
        }),
        clipped: true,
        ..Vertex::default()
    }
}
