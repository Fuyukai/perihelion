use std::collections::BTreeMap;

use perihelion_fixed::sine_cosine;
use perihelion_game::{Actor, CameraPose, Cutscene, Dialogue, GameData, World};
use perihelion_graphics::{
    Backing, Camera, Command, Geometry, Lens, Matrix, MatrixMode, Model, MotionSet, Pose, Skin,
    SpaceFrame, Texture, TextureMemory, draw,
};

use crate::{ViewError, effects::EffectView};

/// Distance between the camera and the point that its pose names.
const DISTANCE: i32 = 0x1000;

const FAR_LENS: Lens = Lens {
    angle: [0x92d, 0xd1b],
    range: [0x200, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1555,
};
const LENS: Lens = Lens {
    angle: [0x579, 0xf09],
    range: [0x800, 0x6_4000],
    scale: 0xa000,
    aspect: 0x1555,
};

/// Models of the effects, whose textures stay loaded.
const EFFECTS: [&str; 5] = ["E005", "E006", "E007", "E008", "E009"];

const TEXEL_END: usize = 0x4_0000;
const PALETTE_END: usize = 0x4000;
/// Size of a palette that takes up twice its room.
const SMALL_PALETTE: usize = 8;

/// Something that appears in a cutscene.
#[derive(Debug)]
struct Prop {
    model: Model,
    motions: Option<MotionSet>,
    skin: Skin,
}

/// The models of a layer.
#[derive(Debug, Default)]
struct Cast {
    backdrops: Option<[u32; 2]>,
    names: Vec<String>,
    /// The actors, and then the backdrops if there are any.
    props: Vec<Prop>,
}

impl Cast {
    fn is_for(&self, scene: &Cutscene) -> bool {
        self.backdrops == scene.backdrops
            && self
                .names
                .iter()
                .eq(scene.actors.iter().map(|actor| &actor.name))
    }
}

/// The free part of the memory for textures. It is used up from one end.
#[derive(Debug, Clone, Copy)]
struct Shelf {
    texels: usize,
    palette: usize,
    is_reversed: bool,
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

/// Draws the cutscenes of the dialogue scene.
#[derive(Debug)]
pub struct CutsceneView {
    memory: TextureMemory,
    geometry: Geometry,
    shelves: [Shelf; 2],
    casts: [Cast; 2],
    effects: EffectView,
}

impl CutsceneView {
    /// Loads what every cutscene can use.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        let mut memory = TextureMemory::default();
        let mut lower = Shelf {
            texels: 0,
            palette: 0,
            is_reversed: false,
        };
        let upper = Shelf {
            texels: TEXEL_END,
            palette: PALETTE_END,
            is_reversed: true,
        };

        let mut skins = BTreeMap::new();
        let props = EFFECTS
            .iter()
            .map(|name| load_prop(data, name, false, &mut memory, &mut lower, &mut skins))
            .collect::<Result<Vec<_>, _>>()?;
        let effects = EffectView {
            skin: props.first().map(|prop| prop.skin).unwrap_or_default(),
            sets: props.into_iter().map(|prop| prop.model).collect(),
        };

        let mut geometry = Geometry::default();
        for command in lights() {
            geometry.run(&command);
        }

        Ok(Self {
            memory,
            geometry,
            shelves: [lower, upper],
            casts: <[Cast; 2]>::default(),
            effects,
        })
    }

    /// Draws a layer of the scene.
    pub fn draw(
        &mut self,
        data: &GameData,
        world: &World,
        dialogue: &Dialogue,
        layer: usize,
    ) -> Result<SpaceFrame, ViewError> {
        let backing = Backing {
            colour: 0,
            alpha: 31,
            highlights: world.area.highlights,
        };

        for command in self.commands(data, world, dialogue, layer)? {
            self.geometry.run(&command);
        }

        Ok(draw(&self.geometry, &self.memory, &backing))
    }

    /// Returns the commands that draw a layer of the scene.
    pub fn commands(
        &mut self,
        data: &GameData,
        world: &World,
        dialogue: &Dialogue,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let CameraPose { position, angles } = dialogue.camera;
        let camera = Camera::around(position, angles, DISTANCE);
        let mut commands = opening(&camera);

        let empty = Cutscene::default();
        let scene = dialogue.layers[layer].scene.as_ref().unwrap_or(&empty);
        self.gather(data, scene, layer)?;
        let (actors, backdrops) = self.casts[layer].props.split_at(scene.actors.len());

        if !backdrops.is_empty() {
            commands.extend(look_through(&FAR_LENS));
        }
        for (index, prop) in backdrops.iter().enumerate() {
            let mut poses = prop.model.rest.clone();
            if let Some(root) = poses.first_mut() {
                let speed = world.area.speeds[index];
                *root = Pose {
                    scale: [BACKDROP_SIZE; 3],
                    angles: drift(index, speed, scene.time, dialogue.clock),
                    position: camera.eye,
                };
            }
            prop.model.draw(&poses, &camera, prop.skin, &mut commands);
        }

        commands.extend(look_through(&LENS));
        for (prop, actor) in actors.iter().zip(&scene.actors) {
            let mut poses = prop.model.rest.clone();
            if let Some(motions) = prop.motions.as_ref().filter(|_| layer == 0) {
                perform(motions, actor, &mut poses);
            }
            prop.model.draw(&poses, &camera, prop.skin, &mut commands);
        }
        if layer == 0 {
            self.effects.draw(&dialogue.effects, &camera, &mut commands);
        }
        commands.push(Command::Swap);

        Ok(commands)
    }

    /// Loads the models of a layer, unless they are loaded already.
    fn gather(&mut self, data: &GameData, scene: &Cutscene, layer: usize) -> Result<(), ViewError> {
        if self.casts[layer].is_for(scene) {
            return Ok(());
        }

        let mut shelf = self.shelves[layer];
        let mut skins = BTreeMap::new();
        let mut props = Vec::new();

        for actor in &scene.actors {
            let memory = &mut self.memory;
            props.push(load_prop(
                data,
                &actor.name,
                actor.moves,
                memory,
                &mut shelf,
                &mut skins,
            )?);
        }
        for id in scene.backdrops.into_iter().flatten() {
            // The original does not share the textures of the backdrops.
            let skins = &mut BTreeMap::new();
            let name = format!("P{id:03}");
            props.push(load_prop(
                data,
                &name,
                false,
                &mut self.memory,
                &mut shelf,
                skins,
            )?);
        }

        self.casts[layer] = Cast {
            backdrops: scene.backdrops,
            names: scene
                .actors
                .iter()
                .map(|actor| actor.name.clone())
                .collect(),
            props,
        };

        Ok(())
    }
}

const BACKDROP_SIZE: i32 = 0x2_b600;

/// Returns the angles of a backdrop, which turns and sways slowly.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the original calculates with small floating-point numbers"
)]
fn drift(index: usize, speed: usize, time: i32, clock: u32) -> [u16; 3] {
    const FACTORS: [f32; 8] = [0.0, 0.1, 0.3, 0.5, 1.0, 1.5, 2.0, 3.0];
    const TURNS: [f32; 2] = [30.0, -20.0];

    let factor = FACTORS[speed];
    let phase = match index {
        0 => (clock & 0xff) << 8,
        _ => (clock & 0x1fff) << 3,
    };
    let [sway, _] = sine_cosine(phase as u16);
    let turned = (time - 1).wrapping_mul((TURNS[index] * factor) as i32);

    [
        ((sway >> 1) as f32 * factor) as i32 as u16,
        turned as u16,
        0,
    ]
}

/// Moves the parts of a model as an actor moves.
fn perform(motions: &MotionSet, actor: &Actor, poses: &mut [Pose]) {
    if let Some(motion) = actor.motion {
        motions.apply(motion, actor.age, poses);
    } else if let Some(root) = poses.first_mut() {
        root.position = [0; 3];
        root.angles = [0; 3];
    }

    if let Some(root) = poses.first_mut() {
        for (value, start) in root.position.iter_mut().zip(actor.position) {
            *value = value.wrapping_add(start);
        }
        root.angles[1] = root.angles[1].wrapping_add(actor.angle);
    }
}

/// Returns the commands that light all cutscenes.
fn lights() -> [Command; 3] {
    [
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::LightDirection(0, [0x133, -0x167, -0x34]),
        Command::LightColour(0, 0x7fff),
    ]
}

/// Returns the commands that start a picture.
fn opening(camera: &Camera) -> Vec<Command> {
    let look = [
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Load(Matrix::from_rows(&camera.rows)),
    ];

    let mut commands = Vec::new();
    for _ in 0..2 {
        commands.extend([
            Command::Viewport([0, 0, 255, 191]),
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
        ]);
    }
    commands.extend(look);
    commands.extend(look);

    commands
}

/// Returns the commands that choose a lens.
fn look_through(lens: &Lens) -> [Command; 3] {
    [
        Command::Mode(MatrixMode::Projection),
        Command::Load(lens.matrix()),
        Command::Store(0),
    ]
}

fn load_prop(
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

fn parse<Content>(
    data: &GameData,
    path: String,
    parse: impl FnOnce(&[u8]) -> Option<Content>,
) -> Result<Content, ViewError> {
    parse(data.file(&path)?).ok_or(ViewError::Format(path))
}
