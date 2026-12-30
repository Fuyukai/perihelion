use std::sync::Arc;

use super::Shell;

/// A matrix of four rows, where 4096 stands for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Matrix(pub [[i32; 4]; 4]);

/// One, as a matrix holds it.
pub(super) const ONE: i32 = 0x1000;

impl Matrix {
    /// The matrix that changes nothing.
    pub const IDENTITY: Self = Self([
        [ONE, 0, 0, 0],
        [0, ONE, 0, 0],
        [0, 0, ONE, 0],
        [0, 0, 0, ONE],
    ]);

    /// Builds a matrix from rows of three. Rows that are left out change nothing.
    pub fn from_rows(rows: &[[i32; 3]]) -> Self {
        let mut matrix = Self::IDENTITY;
        for (row, new) in matrix.0.iter_mut().zip(rows) {
            row[..3].copy_from_slice(new);
        }

        matrix
    }

    /// Returns the matrix that applies this one first, and then `next`.
    pub fn then(&self, next: &Self) -> Self {
        Self(self.0.map(|row| next.apply(row.map(i64::from))))
    }

    /// Multiplies a row by the matrix.
    pub(super) fn apply(&self, row: [i64; 4]) -> [i32; 4] {
        std::array::from_fn(|column| {
            let sum: i64 = (0..4)
                .map(|at| row[at] * i64::from(self.0[at][column]))
                .sum();
            (sum >> 12) as i32
        })
    }
}

/// The matrices that a command changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixMode {
    /// How space maps to the screen.
    Projection,
    /// Where vertices are.
    Position,
    /// Where vertices are, and which way normals and lights point.
    PositionAndDirection,
    /// How textures lie on polygons.
    Texture,
}

/// How vertices form polygons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Primitive {
    /// Each polygon has three vertices of its own.
    Triangles,
    /// Each polygon has four vertices of its own.
    Quads,
    /// Each vertex after the second completes a triangle.
    TriangleStrip,
    /// Each pair of vertices after the first completes a quadrilateral.
    QuadStrip,
}

/// A command for the geometry engine.
///
/// The game's models use no others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Names what is drawn next, so that it can be found again in the next picture. It is not
    /// for the hardware.
    Name(u64),
    /// Has no effect: padding, or the table of highlights, which no material of the game uses.
    Nothing,
    /// Chooses the matrices that the next commands change.
    Mode(MatrixMode),
    /// Goes back a number of saved matrices.
    Pop(i8),
    /// Saves the matrices in a slot.
    Store(u8),
    /// Takes the matrices from a slot.
    Restore(u8),
    /// Replaces the matrix.
    Load(Arc<Matrix>),
    /// Applies a matrix before the current one.
    Multiply(Arc<Matrix>),
    /// Scales positions, but not directions.
    Scale([i32; 3]),
    /// Sets the colour of the next vertices.
    Colour(u16),
    /// Sets the normal, which lights the next vertices.
    Normal([i16; 3]),
    /// Sets the point of the texture for the next vertices.
    TexturePoint([i16; 2]),
    /// Adds a vertex. It keeps the coordinates of the last one where none are given.
    Vertex([Option<i16>; 3]),
    /// Adds a vertex at a distance from the last one.
    VertexBy([i16; 3]),
    /// Sets the attributes of the next polygons.
    Attributes(u32),
    /// Sets the place, the format, and the size of the texture.
    Texture(u32),
    /// Sets the place of the texture's palette.
    TexturePalette(u16),
    /// Sets how the material reflects diffuse and ambient light.
    DiffuseAmbient(u32),
    /// Sets how the material reflects highlights, and the light it emits.
    SpecularEmission(u32),
    /// Sets the direction of a light.
    LightDirection(u8, [i16; 3]),
    /// Sets the colour of a light.
    LightColour(u8, u16),
    /// Starts a group of polygons.
    Begin(Primitive),
    /// Ends a group of polygons.
    End,
    /// Draws a surface of a model. The hardware gets its commands one by one.
    Shell(Arc<Shell>),
    /// Hands the polygons to the renderer.
    Swap,
    /// Sets the part of the screen to draw on: left, bottom, right, and top.
    Viewport([u8; 4]),
}

impl Command {
    /// Lists commands as the hardware gets them.
    pub fn spread(commands: &[Self]) -> Vec<Self> {
        let parts = commands.iter().flat_map(|command| match command {
            Self::Shell(shell) => shell.commands(),
            _ => std::slice::from_ref(command),
        });
        parts.cloned().collect()
    }

    /// Returns how many words follow the number of a command, or `None` if it is not known.
    pub fn parameter_count(number: u8) -> Option<usize> {
        Some(match number {
            0x00 | 0x15 | 0x41 => 0,
            0x10 | 0x12..=0x14 | 0x20..=0x22 | 0x24..=0x2b | 0x30..=0x33 => 1,
            0x40 | 0x50 | 0x60 => 1,
            0x23 => 2,
            0x1b | 0x1c => 3,
            0x1a => 9,
            0x17 | 0x19 => 12,
            0x16 | 0x18 => 16,
            0x34 => 32,
            _ => return None,
        })
    }

    /// Decodes a command from its number and the words that follow.
    pub fn decode(number: u8, words: &[u32]) -> Option<Self> {
        if words.len() != Self::parameter_count(number)? {
            return None;
        }

        let first = words.first().copied().unwrap_or_default();
        let [low, high] = [first as i16, (first >> 16) as i16];

        Some(match number {
            0x00 | 0x34 => Self::Nothing,
            0x10 => Self::Mode(match first & 3 {
                0 => MatrixMode::Projection,
                1 => MatrixMode::Position,
                2 => MatrixMode::PositionAndDirection,
                _ => MatrixMode::Texture,
            }),
            0x12 => Self::Pop(((first << 2) as u8 as i8) >> 2),
            0x13 => Self::Store((first & 31) as u8),
            0x14 => Self::Restore((first & 31) as u8),
            0x15 => Self::Load(Matrix::IDENTITY.into()),
            0x16 => Self::Load(square(words).into()),
            0x17 => Self::Load(Matrix::from_rows(&triples(words)).into()),
            0x18 => Self::Multiply(square(words).into()),
            0x19 | 0x1a => Self::Multiply(Matrix::from_rows(&triples(words)).into()),
            0x1b => Self::Scale(triples(words)[0]),
            0x1c => {
                let mut matrix = Matrix::IDENTITY;
                matrix.0[3][..3].copy_from_slice(&triples(words)[0]);
                Self::Multiply(matrix.into())
            }
            0x20 => Self::Colour(low as u16),
            0x21 => Self::Normal(tens(first)),
            0x22 => Self::TexturePoint([low, high]),
            0x23 => Self::Vertex([Some(low), Some(high), Some(words[1] as i16)]),
            0x24 => Self::Vertex(tens(first).map(|part| Some(part << 6))),
            0x25 => Self::Vertex([Some(low), Some(high), None]),
            0x26 => Self::Vertex([Some(low), None, Some(high)]),
            0x27 => Self::Vertex([None, Some(low), Some(high)]),
            0x28 => Self::VertexBy(tens(first)),
            0x29 => Self::Attributes(first),
            0x2a => Self::Texture(first),
            0x2b => Self::TexturePalette((first & 0x1fff) as u16),
            0x30 => Self::DiffuseAmbient(first),
            0x31 => Self::SpecularEmission(first),
            0x32 => Self::LightDirection((first >> 30) as u8, tens(first)),
            0x33 => Self::LightColour((first >> 30) as u8, low as u16),
            0x40 => Self::Begin(match first & 3 {
                0 => Primitive::Triangles,
                1 => Primitive::Quads,
                2 => Primitive::TriangleStrip,
                _ => Primitive::QuadStrip,
            }),
            0x41 => Self::End,
            0x50 => Self::Swap,
            0x60 => Self::Viewport(first.to_le_bytes()),
            _ => return None,
        })
    }

    /// Decodes a packed list, in which a word with the numbers of four commands comes first.
    pub fn parse_list(list: &[u8]) -> Option<Vec<Self>> {
        let words: Vec<_> = list
            .as_chunks()
            .0
            .iter()
            .map(|word| u32::from_le_bytes(*word))
            .collect();
        let mut rest = words.as_slice();
        let mut commands = Vec::new();

        while let Some((numbers, following)) = rest.split_first() {
            rest = following;

            for number in numbers
                .to_le_bytes()
                .into_iter()
                .filter(|number| *number != 0)
            {
                let (parameters, following) =
                    rest.split_at_checked(Self::parameter_count(number)?)?;
                commands.push(Self::decode(number, parameters)?);
                rest = following;
            }
        }

        Some(commands)
    }
}

fn square(words: &[u32]) -> Matrix {
    Matrix(std::array::from_fn(|row| {
        std::array::from_fn(|column| words[row * 4 + column] as i32)
    }))
}

fn triples(words: &[u32]) -> Vec<[i32; 3]> {
    words
        .as_chunks()
        .0
        .iter()
        .map(|row: &[u32; 3]| row.map(|word| word as i32))
        .collect()
}

/// Splits a word into three signed numbers of ten bits.
fn tens(word: u32) -> [i16; 3] {
    [0, 10, 20].map(|shift| (((word >> shift) as i16) << 6) >> 6)
}
