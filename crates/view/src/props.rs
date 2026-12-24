//! Models, textures, and commands that scenes have in common.

use std::collections::BTreeMap;

use perihelion_fixed::sine_cosine;
use perihelion_game::{GameData, Light};
use perihelion_graphics::{
    Camera, Command, Lens, Matrix, MatrixMode, Model, MotionSet, Skin, Texture, TextureMemory,
};

use crate::ViewError;

/// Size of a palette that takes up twice its room.
const SMALL_PALETTE: usize = 8;

/// Something that stands in a scene.
#[derive(Debug)]
pub struct Prop {
    /// Its shape.
    pub model: Model,
    /// Its motions, if they are needed.
    pub motions: Option<MotionSet>,
    /// Its texture.
    pub skin: Skin,
}

/// The free part of the memory for textures. It is used up from one end.
#[derive(Debug, Clone, Copy)]
pub struct Shelf {
    /// Start of the free texels, or their end if it is reversed.
    pub texels: usize,
    /// Start of the free palettes, or their end if it is reversed.
    pub palette: usize,
    /// Whether it is used up from its end.
    pub is_reversed: bool,
}

impl Shelf {
    /// Loads a texture.
    fn put(&mut self, memory: &mut TextureMemory, texture: &Texture) -> Skin {
        let [texels, palette] = [texture.texels.len(), texture.palette.len()];
        let room = if palette == SMALL_PALETTE {
            palette * 2
        } else {
            palette
        };

        if self.is_reversed {
            self.texels = self.texels.saturating_sub(texels);
            self.palette = self.palette.saturating_sub(room);
        }
        let skin = texture.load(memory, self.texels, self.palette);
        if !self.is_reversed {
            self.texels += texels;
            self.palette += room;
        }

        skin
    }
}

/// Size of the models that surround the camera.
pub const BACKDROP_SIZE: i32 = 0x2_b600;

/// Returns the angles of a backdrop, which turns with every step and sways with the clock.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the original calculates with small floating-point numbers"
)]
pub fn drift(index: usize, speed: usize, steps: i32, clock: u32) -> [u16; 3] {
    const FACTORS: [f32; 8] = [0.0, 0.1, 0.3, 0.5, 1.0, 1.5, 2.0, 3.0];
    const TURNS: [f32; 2] = [30.0, -20.0];

    let factor = FACTORS[speed];
    let phase = match index {
        0 => (clock & 0xff) << 8,
        _ => (clock & 0x1fff) << 3,
    };
    let [sway, _] = sine_cosine(phase as u16);
    let turned = steps.wrapping_mul((TURNS[index] * factor) as i32);

    [
        ((sway >> 1) as f32 * factor) as i32 as u16,
        turned as u16,
        0,
    ]
}

/// Returns the commands that light a scene from one direction.
pub const fn lights(light: Light) -> [Command; 3] {
    [
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::LightDirection(0, light.direction),
        Command::LightColour(0, light.colour),
    ]
}

/// Returns the commands that make the geometry engine forget what came before.
pub const fn reset() -> [Command; 16] {
    [
        Command::Mode(MatrixMode::Texture),
        Command::Load(Matrix::IDENTITY),
        Command::Mode(MatrixMode::Projection),
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Pop(0),
        Command::Load(Matrix::IDENTITY),
        Command::Attributes(0x1f_0080),
        Command::Texture(0),
        Command::TexturePalette(0),
        Command::Mode(MatrixMode::Texture),
        Command::Load(Matrix::IDENTITY),
        Command::Mode(MatrixMode::Projection),
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Pop(0),
        Command::Load(Matrix::IDENTITY),
        Command::Mode(MatrixMode::PositionAndDirection),
    ]
}

/// Returns the commands that point a camera, which the original sends twice.
pub fn aim(camera: &Camera) -> [Command; 4] {
    let look = Matrix::from_rows(&camera.rows);

    [
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Load(look),
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Load(look),
    ]
}

/// Returns the commands that choose a lens.
pub fn look_through(lens: &Lens) -> [Command; 3] {
    [
        Command::Mode(MatrixMode::Projection),
        Command::Load(lens.matrix()),
        Command::Store(0),
    ]
}

/// Loads a model, and its texture unless one of the `skins` is the same.
pub fn load_prop(
    data: &GameData,
    name: &str,
    moves: bool,
    memory: &mut TextureMemory,
    shelf: &mut Shelf,
    skins: &mut BTreeMap<usize, Skin>,
) -> Result<Prop, ViewError> {
    let model = parse(data, format!("/data/Cg/Model/{name}.mdl"), Model::parse)?;
    let motions = moves
        .then(|| {
            parse(
                data,
                format!("/data/Cg/Motion/{name}.mot"),
                MotionSet::parse,
            )
        })
        .transpose()?;

    let skin = match skins.get(&model.skin) {
        Some(skin) => *skin,
        None => {
            let path = format!("/data/Cg/Texture/{:04}.tex", model.skin);
            let skin = shelf.put(memory, &parse(data, path, Texture::parse)?);
            skins.insert(model.skin, skin);
            skin
        }
    };

    Ok(Prop {
        model,
        motions,
        skin,
    })
}

/// Reads a file.
pub fn parse<Content>(
    data: &GameData,
    path: String,
    parse: impl FnOnce(&[u8]) -> Option<Content>,
) -> Result<Content, ViewError> {
    parse(data.file(&path)?).ok_or(ViewError::Format(path))
}
