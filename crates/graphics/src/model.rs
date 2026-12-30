use std::sync::Arc;

use crate::{
    Command, Matrix, MatrixMode, Shell, TextureMemory,
    bytes::{half, halves, word},
    rig::{Camera, Frame3},
    space::Texels,
};

const MATERIAL_SIZE: usize = 0x58;
const NODE_SIZE: usize = 0x68;
const MOTION_SIZE: usize = 0x20;
const CHANNEL_SIZE: usize = 6;

/// The polygon attribute that turns fog on.
const FOG: u32 = 0x8000;

/// The size, direction, and position of a part of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pose {
    /// Size along each axis, where 4096 stands for one.
    pub scale: [i32; 3],
    /// Angles around each axis, of which 65,536 make a turn.
    pub angles: [u16; 3],
    /// Position within the part that this one belongs to.
    pub position: [i32; 3],
}

/// How a part turns with the camera. In a whole model, this only matters for the first part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Facing {
    /// It does not.
    Fixed,
    /// It always faces the camera.
    Camera,
    /// It turns around its vertical axis.
    Upright,
}

/// A change to the look of a whole model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finish {
    /// Opacity, from 0 to 31, if it is another one.
    pub alpha: Option<u8>,
    /// Number that tells the polygons of its first part apart from others.
    pub group: u8,
    /// Whether fog covers it.
    pub has_fog: bool,
}

/// A part of a model.
#[derive(Debug, Clone)]
struct Node {
    child: Option<usize>,
    sibling: Option<usize>,
    facing: Facing,
    /// Numbers of a material and a list of commands for each of its surfaces.
    surfaces: Vec<[usize; 2]>,
}

/// How a surface looks.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Material {
    pub diffuse_ambient: u32,
    pub specular_emission: u32,
    pub attributes: u32,
    pub is_textured: bool,
    has_palette: bool,
    pub wrapping: u32,
}

impl Material {
    fn parse(record: &[u8; MATERIAL_SIZE]) -> Self {
        let colour = |at: usize| {
            u32::from(record[at]) | u32::from(record[at + 1]) << 5 | u32::from(record[at + 2]) << 10
        };
        let [lights, mode, faces, alpha] = [0x40, 0x41, 0x42, 0x43].map(|at| u32::from(record[at]));
        let bits = u32::from(u16::from_le_bytes([record[0x44], record[0x45]]));
        let is_mirrored = [0x49, 0x4a].map(|at| u32::from(record[at] == 2));
        let repeats = [0x49, 0x4a].map(|at| u32::from(record[at] != 0));

        Self {
            diffuse_ambient: colour(0x4e) << 16 | colour(0x4b) | 0x8000,
            specular_emission: colour(0x54) << 16 | colour(0x51),
            attributes: bits & !FOG | lights | mode << 4 | faces << 6 | alpha << 16,
            is_textured: record[0x48] == 0,
            has_palette: record[0x47] == 0,
            wrapping: repeats[0] << 16
                | repeats[1] << 17
                | is_mirrored[0] << 18
                | is_mirrored[1] << 19,
        }
    }

    /// Returns the material with another opacity, and with a number for its polygons.
    fn finished(self, finish: Finish) -> Self {
        const ALPHA: u32 = 31 << 16;

        let Finish {
            alpha,
            group,
            has_fog,
        } = finish;
        let fog = if has_fog { FOG } else { 0 };
        let attributes = alpha.map_or(self.attributes, |alpha| {
            self.attributes & !ALPHA | u32::from(alpha) << 16
        });
        Self {
            attributes: attributes | u32::from(group) << 24 | fog,
            ..self
        }
    }

    /// Returns the material with another colour in the light, if there is one.
    fn tinted(self, colour: Option<u16>) -> Self {
        const DIFFUSE: u32 = 0x7fff;

        Self {
            diffuse_ambient: colour.map_or(self.diffuse_ambient, |colour| {
                self.diffuse_ambient & !DIFFUSE | u32::from(colour)
            }),
            ..self
        }
    }

    const fn is_visible(&self) -> bool {
        self.attributes >> 16 & 31 != 0
    }

    /// Returns the commands that prepare for a surface.
    fn commands(&self, skin: Skin) -> impl Iterator<Item = Command> {
        self.colours()
            .into_iter()
            .chain([Command::Attributes(self.attributes)])
            .chain(self.textures(skin))
    }

    const fn colours(&self) -> [Command; 2] {
        [
            Command::DiffuseAmbient(self.diffuse_ambient),
            Command::SpecularEmission(self.specular_emission),
        ]
    }

    fn textures(&self, skin: Skin) -> impl Iterator<Item = Command> {
        let texture = if self.is_textured {
            skin.texture | self.wrapping
        } else {
            0
        };
        let palette = self
            .has_palette
            .then_some(Command::TexturePalette(skin.palette));

        [Command::Texture(texture)].into_iter().chain(palette)
    }
}

/// One of the shapes in a model that is a collection of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    /// A name by which the next picture shows it again, if its attributes do not tell.
    pub name: Option<u64>,
    /// Number of the shape.
    pub index: usize,
    /// Position in space.
    pub position: [i32; 3],
    /// Pitch and yaw, for a shape that does not turn with the camera.
    pub angles: [u16; 2],
    /// Attributes of its polygons.
    pub attributes: u32,
    /// Its colour, if it is another one.
    pub colour: Option<u16>,
}

/// A model (`.mdl`).
#[derive(Debug, Clone)]
pub struct Model {
    /// Number of the file that has its texture.
    pub skin: usize,
    /// How its parts are placed before any motion.
    pub rest: Vec<Pose>,
    nodes: Vec<Node>,
    materials: Vec<Material>,
    lists: Vec<Arc<Shell>>,
    /// The parts whose matrices are kept in each slot.
    slots: Vec<usize>,
    /// Number of times that the size of the vertices doubles.
    doublings: usize,
}

impl Model {
    /// Reads a file.
    pub fn parse(file: &[u8]) -> Option<Self> {
        let signed = |at: usize| Some(word(file, at)? as i32);
        let mut nodes = Vec::new();
        let mut rest = Vec::new();

        for index in 0..word(file, 4)? {
            let at = word(file, 0x58)? + index * NODE_SIZE;
            let record = file.get(at..at + NODE_SIZE)?;
            let link = |at: usize| (record[at] != 0xff).then_some(usize::from(record[at]));
            let count = if record[0x44] == 1 { record[0x45] } else { 0 };
            let surfaces = word(file, 0x5c)? + usize::from(record[0x46]) * 4;

            nodes.push(Node {
                child: link(0x41),
                sibling: link(0x42),
                facing: match record[0x43] {
                    1 => Facing::Camera,
                    2 => Facing::Upright,
                    _ => Facing::Fixed,
                },
                surfaces: (0..usize::from(count))
                    .map(|surface| {
                        let at = surfaces + surface * 8;
                        Some([word(file, at)?, word(file, at + 4)?])
                    })
                    .collect::<Option<_>>()?,
            });
            rest.push(Pose {
                scale: [signed(at + 0x48)?, signed(at + 0x4c)?, signed(at + 0x50)?],
                angles: [
                    half(file, at + 0x54)?,
                    half(file, at + 0x56)?,
                    half(file, at + 0x58)?,
                ],
                position: [signed(at + 0x5c)?, signed(at + 0x60)?, signed(at + 0x64)?],
            });
        }

        let materials = word(file, 0x54)?;
        let materials = file.get(materials..materials + word(file, 0)? * MATERIAL_SIZE)?;
        let mut start = word(file, 0x10)?;
        let lists = (0..word(file, 8)?)
            .map(|index| {
                let length = word(file, word(file, 0x4c)? + index * 8 + 4)?;
                let list = file.get(start..start + length)?;
                start += length;
                Some(Arc::new(Shell::new(Command::parse_list(list)?)))
            })
            .collect::<Option<_>>()?;

        Some(Self {
            skin: Self::skin_of(file)?,
            rest,
            nodes,
            materials: materials
                .as_chunks()
                .0
                .iter()
                .map(Material::parse)
                .collect(),
            lists,
            slots: (0..word(file, 0x34)?)
                .map(|slot| word(file, word(file, 0x40)? + slot * 4))
                .collect::<Option<_>>()?,
            doublings: word(file, 0x1c)?,
        })
    }

    /// Returns the number of the texture of a model, without reading the rest of the file.
    pub fn skin_of(file: &[u8]) -> Option<usize> {
        word(file, 0x18)
    }

    /// Adds the commands that draw the model.
    ///
    /// Without a finish, it looks as its file says.
    pub fn draw(
        &self,
        poses: &[Pose],
        camera: &Camera,
        skin: Skin,
        finish: Option<Finish>,
        commands: &mut Vec<Command>,
    ) {
        self.place(0, poses, camera, camera.frame(), commands);
        self.cover(0, skin, finish, commands);
    }

    /// Adds the commands that draw one shape of a model that is a collection of them.
    ///
    /// The surface has the look of the same number in `looks`, which `skin` belongs to.
    pub fn draw_shape(
        &self,
        shape: &Shape,
        looks: &Self,
        skin: Skin,
        camera: &Camera,
        commands: &mut Vec<Command>,
    ) {
        // The first part only holds the others together.
        let index = shape.index;
        let (Some(node), Some(look), Some(list)) = (
            self.nodes.get(index + 1),
            looks.materials.get(index),
            self.lists.get(index),
        ) else {
            return;
        };

        let mut frame = camera.frame();
        frame.shift(shape.position);
        let [pitch, yaw] = match node.facing {
            Facing::Fixed => shape.angles,
            Facing::Camera => camera.angles,
            Facing::Upright => [0, camera.angles[1]],
        };
        frame.turn(1, yaw);
        frame.turn(0, pitch.wrapping_neg());

        commands.extend(shape.name.map(Command::Name));
        commands.extend(look.tinted(shape.colour).colours());
        commands.extend(look.textures(skin));
        commands.extend([
            Command::Attributes(shape.attributes),
            Command::Mode(MatrixMode::PositionAndDirection),
            Command::Mode(MatrixMode::Position),
            Command::Load(Matrix::from_rows(&frame.position).into()),
            Command::Store(index as u8),
        ]);
        commands.push(Command::Shell(Arc::clone(list)));
    }

    /// Adds the commands that draw the first shape of a model at each position, facing the camera.
    pub fn strew(
        &self,
        positions: impl IntoIterator<Item = [i32; 3]>,
        camera: &Camera,
        skin: Skin,
        commands: &mut Vec<Command>,
    ) {
        /// How the surface takes the texture, and which of its sides are visible.
        const KEPT: u32 = 0xf0;
        /// Opaque and unlit, and drawn even if it is as small as a dot.
        const COMMON: u32 = 0x1f_0800;

        let (Some(material), Some(list)) = (self.materials.first(), self.lists.first()) else {
            return;
        };

        let material = Material {
            attributes: material.attributes & KEPT | COMMON,
            ..*material
        };
        commands.extend(material.commands(skin));

        for position in positions {
            let mut frame = camera.frame();
            frame.shift(position);
            frame.turn(1, camera.angles[1]);
            frame.turn(0, camera.angles[0].wrapping_neg());

            commands.extend([
                Command::Mode(MatrixMode::PositionAndDirection),
                Command::Mode(MatrixMode::Position),
                Command::Load(Matrix::from_rows(&frame.position).into()),
                Command::Store(0),
            ]);
            commands.push(Command::Shell(Arc::clone(list)));
        }
    }

    /// Prepares the matrices of a part, and of those that belong to it or follow it.
    pub(crate) fn place(
        &self,
        index: usize,
        poses: &[Pose],
        camera: &Camera,
        outer: Frame3,
        commands: &mut Vec<Command>,
    ) {
        let (Some(node), Some(pose)) = (self.nodes.get(index), poses.get(index)) else {
            return;
        };

        let faces_camera = index == 0 && node.facing == Facing::Camera;
        let [mut pitch, mut yaw, roll] = pose.angles;
        if faces_camera {
            pitch = pitch.wrapping_sub(camera.angles[0]);
            yaw = yaw.wrapping_add(camera.angles[1]);
        }

        let mut frame = outer;
        frame.shift(pose.position);
        frame.turn(2, roll);
        frame.turn(1, yaw);
        frame.turn(0, pitch);
        frame.scale(pose.scale);

        if let Some(child) = node.child {
            self.place(child, poses, camera, frame, commands);
        }

        if let Some(slot) = self.slots.iter().position(|node| *node == index) {
            let slot = slot as u8;
            let mut position = frame.position;
            for value in position[..3].iter_mut().flatten() {
                *value <<= self.doublings;
            }

            commands.extend([
                Command::Mode(MatrixMode::PositionAndDirection),
                Command::Load(Matrix::from_rows(&frame.direction).into()),
            ]);
            commands.extend(faces_camera.then_some(Command::Store(slot)));
            commands.extend([
                Command::Mode(MatrixMode::Position),
                Command::Load(Matrix::from_rows(&position).into()),
                Command::Store(slot),
            ]);
        }

        if let Some(sibling) = node.sibling {
            self.place(sibling, poses, camera, outer, commands);
        }
    }

    /// Passes on the visible surfaces of a part, and of those that belong to it or follow it.
    pub(crate) fn each_surface(&self, index: usize, visit: &mut impl FnMut(&Material, &[Command])) {
        let Some(node) = self.nodes.get(index) else {
            return;
        };

        for [material, list] in &node.surfaces {
            let surface = self.materials.get(*material).zip(self.lists.get(*list));
            if let Some((material, list)) = surface.filter(|(look, _)| look.is_visible()) {
                visit(material, list.commands());
            }
        }

        for next in [node.child, node.sibling].into_iter().flatten() {
            self.each_surface(next, visit);
        }
    }

    /// Draws the surfaces of a part, and of those that belong to it or follow it.
    fn cover(&self, index: usize, skin: Skin, finish: Option<Finish>, commands: &mut Vec<Command>) {
        let Some(node) = self.nodes.get(index) else {
            return;
        };

        for [material, list] in &node.surfaces {
            let (Some(material), Some(list)) =
                (self.materials.get(*material), self.lists.get(*list))
            else {
                continue;
            };

            let material = finish.map_or(*material, |finish| material.finished(finish));
            if material.is_visible() {
                commands.extend(material.commands(skin));
                commands.push(Command::Shell(Arc::clone(list)));
            }
        }

        for next in [node.child, node.sibling].into_iter().flatten() {
            let finish = finish.map(|finish| Finish { group: 0, ..finish });
            self.cover(next, skin, finish, commands);
        }
    }
}

/// A value that can change with every step of a motion.
#[derive(Debug, Clone, Copy)]
struct Channel {
    is_constant: bool,
    first: usize,
}

/// A movement of a whole model.
#[derive(Debug, Clone)]
struct Motion {
    repeats: bool,
    last: usize,
    scales: usize,
    angles: usize,
    positions: usize,
    /// Channels for the size, the angles, and the position of each part.
    channels: Vec<[[Channel; 3]; 3]>,
}

/// The motions of a model (`.mot`).
#[derive(Debug, Clone)]
pub struct MotionSet {
    file: Vec<u8>,
    motions: Vec<Motion>,
}

impl MotionSet {
    /// Reads a file.
    pub fn parse(file: &[u8]) -> Option<Self> {
        const HEADER: usize = 8;

        let motions = (0..usize::from(half(file, 0)?))
            .map(|index| {
                let at = HEADER + index * MOTION_SIZE;
                let channels = word(file, at + 0x1c)?;
                let channel = |index: usize| {
                    let at = channels + index * CHANNEL_SIZE;
                    Some(Channel {
                        is_constant: half(file, at + 2)? == 1,
                        first: usize::from(half(file, at + 4)?),
                    })
                };
                let group = |index: usize| {
                    Some([channel(index)?, channel(index + 1)?, channel(index + 2)?])
                };

                Some(Motion {
                    repeats: half(file, at + 2)? != 0,
                    last: usize::from(half(file, at + 4)?),
                    scales: word(file, at + 0x10)?,
                    angles: word(file, at + 0x14)?,
                    positions: word(file, at + 0x18)?,
                    channels: (0..usize::from(half(file, at)?))
                        .map(|node| {
                            Some([group(node * 9)?, group(node * 9 + 3)?, group(node * 9 + 6)?])
                        })
                        .collect::<Option<_>>()?,
                })
            })
            .collect::<Option<_>>()?;

        Some(Self {
            file: file.to_vec(),
            motions,
        })
    }

    /// Returns the number of steps of each motion, and whether it starts again after them.
    pub fn lengths(&self) -> impl Iterator<Item = (usize, bool)> {
        let motions = self.motions.iter();
        motions.map(|motion| (motion.last + 1, motion.repeats))
    }

    /// Moves the parts of a model to where a motion has them after a number of steps.
    pub fn apply(&self, motion: usize, age: u32, poses: &mut [Pose]) {
        let Some(motion) = self.motions.get(motion) else {
            return;
        };

        let age = age as usize;
        let step = if motion.repeats {
            age % (motion.last + 1)
        } else {
            age.min(motion.last)
        };
        let at = |channel: Channel| channel.first + if channel.is_constant { 0 } else { step };

        for (pose, [scale, angles, position]) in poses.iter_mut().zip(&motion.channels) {
            let small = |table: usize, channel: Channel| {
                half(&self.file, table + at(channel) * 2).unwrap_or_default()
            };

            *pose = Pose {
                scale: scale.map(|channel| i32::from(small(motion.scales, channel)) << 4),
                angles: angles.map(|channel| small(motion.angles, channel)),
                position: position.map(|channel| {
                    let value = word(&self.file, motion.positions + at(channel) * 4);
                    value.unwrap_or_default() as i32
                }),
            };
        }
    }
}

/// Where a texture and its palette are, as commands name them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Skin {
    texture: u32,
    palette: u16,
}

impl Skin {
    /// Returns where the pixels start in memory.
    pub const fn texels(self) -> usize {
        (self.texture as usize & 0xffff) << 3
    }

    /// Returns where the colours start in memory.
    pub const fn colours(self) -> usize {
        let unit = if self.texture >> 26 & 7 == 2 { 8 } else { 16 };
        self.palette as usize * unit
    }
}

/// A texture with its palette (`.tex`).
#[derive(Debug, Clone)]
pub struct Texture {
    /// Its pixels.
    pub texels: Vec<u8>,
    /// Its colours. It can have none.
    pub palette: Vec<u8>,
    format: u32,
    size: [u32; 2],
    is_opaque: bool,
}

impl Texture {
    /// Reads a file.
    pub fn parse(file: &[u8]) -> Option<Self> {
        let block = |start: usize, length: usize| {
            let start = word(file, start)?;
            Some(file.get(start..start + word(file, length)?)?.to_vec())
        };
        let size = halves(file, 4, 2)?;
        let format = match word(file, 0)? {
            0 => 2,
            1 => 3,
            2 => 4,
            3 => 5,
            4 => 1,
            5 => 6,
            6 => 7,
            _ => 0,
        };

        Some(Self {
            texels: block(0x08, 0x0c)?,
            palette: block(0x20, 0x24)?,
            format,
            size: [0, 1].map(|axis| (size[axis] >> 3).checked_ilog2().unwrap_or(7).min(7)),
            is_opaque: word(file, 0x1c)? != 0,
        })
    }

    /// Returns its width and height.
    pub fn size(&self) -> [usize; 2] {
        self.size.map(|power| 8 << power)
    }

    /// Returns the colour of every texel, with its alpha from 0 to 31.
    pub fn colours(&self) -> Vec<(u16, u8)> {
        let mut memory = TextureMemory::default();
        let skin = self.load(&mut memory, 0, 0);
        let [width, height] = self.size();
        let Some(texture) = Texels::new(&memory, skin.texture, skin.palette) else {
            return vec![(0, 0); width * height];
        };

        let points = (0..height).flat_map(|y| (0..width).map(move |x| [x, y]));
        points
            .map(|point| texture.texel(point.map(|at| (at as i32) << 4)))
            .collect()
    }

    /// Copies the texture and its palette to places in memory.
    pub fn load(&self, memory: &mut TextureMemory, texels: usize, palette: usize) -> Skin {
        let copies = [
            (&mut memory.texels, texels, &self.texels),
            (&mut memory.palettes, palette, &self.palette),
        ];
        for (memory, at, data) in copies {
            if let Some(room) = memory.get_mut(at..at + data.len()) {
                room.copy_from_slice(data);
            }
        }

        let unit = if self.format == 2 { 8 } else { 16 };
        Skin {
            texture: self.format << 26
                | (texels >> 3) as u32
                | self.size[0] << 20
                | self.size[1] << 23
                | u32::from(!self.is_opaque) << 29,
            palette: (palette / unit) as u16,
        }
    }
}
