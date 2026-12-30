//! Models, textures, and commands that scenes have in common.

use std::collections::BTreeMap;

use perihelion_fixed::sine_cosine;
use perihelion_game::{GameData, Light, Viewpoint};
use perihelion_graphics::{
    Camera, Command, Lens, Matrix, MatrixMode, Model, MotionSet, Pose, Skin, Texture, TextureMemory,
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

/// Returns the commands that turn on one of the lights.
pub const fn shine(number: u8, light: Light) -> [Command; 2] {
    [
        Command::LightDirection(number, light.direction),
        Command::LightColour(number, light.colour),
    ]
}

/// Lets the lamp in a cockpit go round.
pub fn sweep(lamp: Light, clock: u32) -> Light {
    const SPEED: u32 = 10;
    const REACH: [i32; 3] = [4096, 1096, 3000];

    let [sine, cosine] = sine_cosine((clock << SPEED) as u16);
    swing(lamp, REACH, [cosine, sine, sine])
}

/// Lets the lamp in a cockpit go round that warns of hits.
pub fn sweep_alarm(lamp: Light, clock: u32) -> Light {
    const SPEED: u32 = 13;
    const REACH: [i32; 3] = [0, 2048, 2048];

    let [sine, cosine] = sine_cosine((clock << SPEED) as u16);
    swing(lamp, REACH, [0, cosine, sine])
}

fn swing(lamp: Light, reach: [i32; 3], turned: [i32; 3]) -> Light {
    let direction =
        [0, 1, 2].map(|axis| ((reach[axis] * turned[axis]) >> 12).clamp(-0x1000, 0xfff));

    Light {
        colour: lamp.colour,
        ..Light::new(direction, [0; 3])
    }
}

/// Returns a size with which ships of all lengths fit on a screen.
#[expect(
    clippy::cast_precision_loss,
    reason = "the original calculates with small floating-point numbers"
)]
pub fn fitting_size(length: i32) -> f32 {
    let length = length as f32;
    345.0 * (4608.0 / length) + length * 0.05
}

/// Returns where the specks of dust are that are the nearest to a point.
pub fn near_dust(dust: &[[u16; 3]], point: [i32; 3]) -> impl Iterator<Item = [i32; 3]> {
    dust.iter()
        .map(move |speck| [0, 1, 2].map(|axis| near_to(speck[axis], point[axis])))
}

/// Returns the copy of a repeated coordinate that is the nearest to a point.
fn near_to(speck: u16, point: i32) -> i32 {
    const REACH: i32 = 0x7fff;
    const PERIOD: i32 = 0xffff;

    let place = i32::from(speck) + (point & !0xffff);
    if place < point - REACH {
        place + PERIOD
    } else if place > point + REACH {
        place - PERIOD
    } else {
        place
    }
}

/// Returns the commands that make the geometry engine forget what came before.
pub fn reset() -> [Command; 16] {
    [
        Command::Mode(MatrixMode::Texture),
        Command::Load(Matrix::IDENTITY.into()),
        Command::Mode(MatrixMode::Projection),
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Pop(0),
        Command::Load(Matrix::IDENTITY.into()),
        Command::Attributes(0x1f_0080),
        Command::Texture(0),
        Command::TexturePalette(0),
        Command::Mode(MatrixMode::Texture),
        Command::Load(Matrix::IDENTITY.into()),
        Command::Mode(MatrixMode::Projection),
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Pop(0),
        Command::Load(Matrix::IDENTITY.into()),
        Command::Mode(MatrixMode::PositionAndDirection),
    ]
}

/// Returns the camera for a view.
pub fn around(view: Viewpoint) -> Camera {
    Camera::around(view.target, view.angles, view.distance)
}

/// Returns the commands that point a camera, which the original sends twice.
pub fn aim(camera: &Camera) -> [Command; 4] {
    let look = Matrix::from_rows(&camera.rows);

    [
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Load(look.into()),
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Load(look.into()),
    ]
}

/// Returns the commands that choose a lens.
pub fn look_through(lens: &Lens) -> [Command; 3] {
    [
        Command::Mode(MatrixMode::Projection),
        Command::Load(lens.matrix().into()),
        Command::Store(0),
    ]
}

/// Loads a model, and its texture unless one of the `skins` is the same.
///
/// The name can end with a colon and the name of a texture, for a model that has several.
pub fn load_prop(
    data: &GameData,
    name: &str,
    moves: bool,
    memory: &mut TextureMemory,
    shelf: &mut Shelf,
    skins: &mut BTreeMap<usize, Skin>,
) -> Result<Prop, ViewError> {
    let (name, texture) = match name.split_once(':') {
        Some((name, texture)) => (name, Some(texture)),
        None => (name, None),
    };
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

    let mut load = |texture: String| {
        let path = format!("/data/Cg/Texture/{texture}.tex");
        Ok::<_, ViewError>(shelf.put(memory, &parse(data, path, Texture::parse)?))
    };
    let skin = match (texture, skins.get(&model.skin)) {
        (Some(texture), _) => load(texture.to_owned())?,
        (None, Some(skin)) => *skin,
        (None, None) => {
            let skin = load(format!("{:04}", model.skin))?;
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

/// Reads which models show a place, and what covers it.
///
/// There are several series of these. `first` is the number of the first model in one.
pub fn looks(data: &GameData, row: i32, first: u32) -> Option<[u32; 2]> {
    let file = data.file(&format!("/data/Config/SP{row:03}.dat")).ok()?;
    let word = |at: usize| {
        let bytes = file.get(at..)?.first_chunk()?;
        Some(u32::from_le_bytes(*bytes) + first)
    };

    Some([word(4)?, word(8)?])
}

/// Returns the poses of a model that stands somewhere, and moves if it can.
pub fn stand(
    prop: &Prop,
    motion: Option<(usize, u32)>,
    position: [i32; 3],
    angle: u16,
) -> Vec<Pose> {
    let mut poses = prop.model.rest.clone();
    let motion = prop.motions.as_ref().zip(motion);
    if let Some((motions, (number, age))) = motion {
        motions.apply(number, age, &mut poses);
    } else if let Some(root) = poses.first_mut() {
        root.position = [0; 3];
        root.angles = [0; 3];
    }

    if let Some(root) = poses.first_mut() {
        for (value, start) in root.position.iter_mut().zip(position) {
            *value = value.wrapping_add(start);
        }
        root.angles[1] = root.angles[1].wrapping_add(angle);
    }

    poses
}

/// Reads a file.
pub fn parse<Content>(
    data: &GameData,
    path: String,
    parse: impl FnOnce(&[u8]) -> Option<Content>,
) -> Result<Content, ViewError> {
    parse(data.file(&path)?).ok_or(ViewError::Format(path))
}
