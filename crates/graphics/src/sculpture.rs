//! Models taken apart, so that something else can draw them.

use crate::{
    Camera, Command, Matrix, Model, Pose, Primitive,
    model::Material,
    rig::{Rows, UNIT},
};

/// Where the colour of a corner comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    /// Light, which falls on a surface that faces this way. 512 stands for one.
    Light([i16; 3]),
    /// A colour of its own.
    Own(u16),
}

/// A corner of a triangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vertex {
    /// Position within the part that it belongs to, where 4096 stands for one.
    pub place: [i16; 3],
    /// Its colour.
    pub tint: Tint,
    /// Point of the texture, in sixteenths of a texel.
    pub texture: [i16; 2],
    /// Number of the matrix that places it.
    pub slot: u8,
}

/// Triangles that look the same.
#[derive(Debug, Clone)]
pub struct Surface {
    /// How it reflects diffuse and ambient light, as the hardware packs it.
    pub diffuse_ambient: u32,
    /// How it reflects highlights, and the light it emits, as the hardware packs it.
    pub specular_emission: u32,
    /// Attributes of its polygons, as the hardware packs them.
    pub attributes: u32,
    /// How the texture goes on beyond its edges, as the hardware packs it, if there is one.
    pub wrapping: Option<u32>,
    /// Corners of the triangles, three for each.
    pub corners: Vec<Vertex>,
}

impl Surface {
    /// Collects the triangles that a list of commands draws.
    fn new(material: &Material, list: &[Command]) -> Self {
        let mut pen = Vertex {
            place: [0; 3],
            tint: Tint::Own((material.diffuse_ambient & 0x7fff) as u16),
            texture: [0; 2],
            slot: 0,
        };
        let mut corners = Vec::new();
        let mut primitive = Primitive::Triangles;
        let mut group = Vec::new();

        for command in list {
            match *command {
                Command::Restore(slot) => pen.slot = slot,
                Command::Colour(colour) => pen.tint = Tint::Own(colour),
                Command::Normal(normal) => pen.tint = Tint::Light(normal),
                Command::TexturePoint(point) => pen.texture = point,
                Command::Vertex(place) => {
                    for (old, new) in pen.place.iter_mut().zip(place) {
                        *old = new.unwrap_or(*old);
                    }
                    group.push(pen);
                }
                Command::VertexBy(distance) => {
                    for (old, change) in pen.place.iter_mut().zip(distance) {
                        *old = old.wrapping_add(change);
                    }
                    group.push(pen);
                }
                Command::Begin(next) => {
                    add_triangles(primitive, &group, &mut corners);
                    group.clear();
                    primitive = next;
                }
                _ => {}
            }
        }
        add_triangles(primitive, &group, &mut corners);

        Self {
            diffuse_ambient: material.diffuse_ambient,
            specular_emission: material.specular_emission,
            attributes: material.attributes,
            wrapping: material.is_textured.then_some(material.wrapping),
            corners,
        }
    }
}

/// Divides a group of polygons into triangles that all go around in the same direction.
fn add_triangles(primitive: Primitive, group: &[Vertex], corners: &mut Vec<Vertex>) {
    match primitive {
        Primitive::Triangles => corners.extend(group.as_chunks::<3>().0.iter().flatten()),
        Primitive::Quads => {
            for [a, b, c, d] in group.as_chunks().0 {
                corners.extend([a, b, c, a, c, d]);
            }
        }
        Primitive::TriangleStrip => {
            for (at, triangle) in group.windows(3).enumerate() {
                let [a, b, c] = [triangle[0], triangle[1], triangle[2]];
                corners.extend(if at % 2 == 0 { [a, b, c] } else { [b, a, c] });
            }
        }
        Primitive::QuadStrip => {
            for four in group.windows(4).step_by(2) {
                let [a, b, d, c] = [four[0], four[1], four[2], four[3]];
                corners.extend([a, b, c, a, c, d]);
            }
        }
    }
}

impl Model {
    /// Returns what the model consists of, in the order in which it is drawn.
    pub fn surfaces(&self) -> Vec<Surface> {
        let mut surfaces = Vec::new();
        self.each_surface(0, &mut |material, list| {
            surfaces.push(Surface::new(material, list));
        });
        surfaces
    }

    /// Returns the matrix in each slot for parts that are placed in a certain way.
    pub fn matrices(&self, poses: &[Pose]) -> Vec<Rows> {
        let camera = Camera {
            eye: [0; 3],
            angles: [0; 2],
            rows: UNIT,
        };
        let mut commands = Vec::new();
        self.place(0, poses, &camera, camera.frame(), &mut commands);

        let mut matrices = Vec::new();
        let mut last = Matrix::IDENTITY;
        for command in commands {
            match command {
                Command::Load(matrix) => last = *matrix,
                Command::Store(slot) => {
                    let slot = usize::from(slot);
                    matrices.resize(matrices.len().max(slot + 1), UNIT);
                    matrices[slot] = last.0.map(|[x, y, z, _]| [x, y, z]);
                }
                _ => {}
            }
        }

        matrices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns which corners the triangles of a group have, by their order in it.
    fn divided(primitive: Primitive, count: i16) -> Vec<[i16; 3]> {
        let group: Vec<_> = (0..count)
            .map(|at| Vertex {
                place: [at, 0, 0],
                tint: Tint::Own(0),
                texture: [0; 2],
                slot: 0,
            })
            .collect();
        let mut corners = Vec::new();
        add_triangles(primitive, &group, &mut corners);

        let places: Vec<_> = corners.iter().map(|corner| corner.place[0]).collect();
        places.as_chunks().0.to_vec()
    }

    #[test]
    fn strips_keep_their_direction() {
        assert_eq!(
            divided(Primitive::TriangleStrip, 5),
            [[0, 1, 2], [2, 1, 3], [2, 3, 4]]
        );
        assert_eq!(
            divided(Primitive::QuadStrip, 6),
            [[0, 1, 3], [0, 3, 2], [2, 3, 5], [2, 5, 4]]
        );
    }
}
