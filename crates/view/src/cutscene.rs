use std::collections::BTreeMap;

use perihelion_fixed::halfway_angle;
use perihelion_game::{Actor, CameraPose, Cutscene, Dialogue, GameData, Light, World};
use perihelion_graphics::{
    Backing, Camera, Command, Geometry, Lens, MotionSet, Pose, SpaceFrame, TextureMemory, draw,
};

use crate::{
    Moment, ViewError,
    effects::EffectView,
    props::{BACKDROP_SIZE, Prop, Shelf, aim, drift, lights, load_prop, look_through, reset},
};

/// Distance between the camera and the point that its pose names.
const DISTANCE: i32 = 0x1000;

const WHOLE_SCREEN: [u8; 4] = [0, 0, 255, 191];

const LIGHT: Light = Light {
    direction: [0x133, -0x167, -0x34],
    colour: 0x7fff,
};

const FAR_LENS: Lens = Lens {
    angle: [0x92d, 0xd1b],
    range: [0x200, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 0,
};
const LENS: Lens = Lens {
    angle: [0x579, 0xf09],
    range: [0x800, 0x6_4000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 0,
};

/// Models of the effects, whose textures stay loaded.
const EFFECTS: [&str; 5] = ["E005", "E006", "E007", "E008", "E009"];

const TEXEL_END: usize = 0x4_0000;
const PALETTE_END: usize = 0x4000;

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

/// Draws the cutscenes of the dialogue scene.
#[derive(Debug)]
pub struct CutsceneView {
    memory: TextureMemory,
    /// The geometry engine, which keeps some of its state from one layer to the other.
    engine: Geometry,
    /// The engine with the polygons of each layer.
    prepared: [Geometry; 2],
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
            sets: props.into_iter().map(|prop| Some(prop.model)).collect(),
        };

        let mut engine = Geometry::default();
        for command in lights(LIGHT) {
            engine.run(&command);
        }

        Ok(Self {
            memory,
            engine,
            prepared: <[Geometry; 2]>::default(),
            shelves: [lower, upper],
            casts: <[Cast; 2]>::default(),
            effects,
        })
    }

    /// Prepares a layer of the scene for drawing, and returns whether there is anything new.
    pub fn arrange(
        &mut self,
        data: &GameData,
        world: &World,
        dialogue: &Dialogue,
        layer: usize,
        moment: Moment,
    ) -> Result<bool, ViewError> {
        let commands = self.commands(data, world, dialogue, layer, moment)?;
        if commands.is_empty() {
            return Ok(false);
        }

        let mut engine = self.engine.clone();
        for command in &commands {
            engine.run(command);
        }
        if moment == Moment::Now {
            self.engine.clone_from(&engine);
        }
        self.prepared[layer] = engine;

        Ok(true)
    }

    /// Draws a layer as it was prepared last.
    pub fn draw(&self, world: &World, layer: usize) -> SpaceFrame {
        let backing = Backing {
            colour: 0,
            alpha: 31,
            highlights: world.area.highlights,
            outlines: None,
            fog: None,
        };

        draw(&self.prepared[layer], &self.memory, &backing)
    }

    /// Returns the commands that draw a layer of the scene.
    ///
    /// There are none if nothing can be shown between two steps.
    pub fn commands(
        &mut self,
        data: &GameData,
        world: &World,
        dialogue: &Dialogue,
        layer: usize,
        moment: Moment,
    ) -> Result<Vec<Command>, ViewError> {
        let empty = Cutscene::default();
        let scene = dialogue.layers[layer].scene.as_ref().unwrap_or(&empty);
        let pose = match moment {
            Moment::Now => Some(dialogue.camera),
            Moment::Ahead => scene.camera_ahead(),
        };
        let Some(CameraPose { position, angles }) = pose else {
            return Ok(Vec::new());
        };
        let camera = Camera::around(position, angles, DISTANCE);
        let mut commands = Vec::new();
        for _ in 0..2 {
            commands.push(Command::Viewport(WHOLE_SCREEN));
            commands.extend(reset());
        }
        commands.extend(aim(&camera));
        self.gather(data, scene, layer)?;
        let (actors, backdrops) = self.casts[layer].props.split_at(scene.actors.len());

        if !backdrops.is_empty() {
            commands.extend(look_through(&FAR_LENS));
        }
        for (index, prop) in backdrops.iter().enumerate() {
            let mut poses = prop.model.rest.clone();
            if let Some(root) = poses.first_mut() {
                let speed = world.area.speeds[index];
                let drift = |time, clock| drift(index, speed, time, clock);
                let angles = match moment {
                    Moment::Now => drift(scene.time - 1, world.clock),
                    Moment::Ahead => {
                        // The clock moves on with the upper screen.
                        let before = world.clock.wrapping_sub(u32::from(layer == 0));
                        let now = drift(scene.time - 1, before);
                        let next = drift(scene.time, before.wrapping_add(1));
                        [0, 1, 2].map(|axis| halfway_angle(now[axis], next[axis]))
                    }
                };
                *root = Pose {
                    scale: [BACKDROP_SIZE; 3],
                    angles,
                    position: camera.eye,
                };
            }
            prop.model
                .draw(&poses, &camera, prop.skin, None, &mut commands);
        }

        commands.extend(look_through(&LENS));
        // The original also moves the models of the lower layer when it draws the upper one,
        // so these are halfway already. It takes the numbers from the upper layer.
        let upper = dialogue.layers[1].scene.as_ref();
        let has_moved = |index: usize| {
            upper.is_some_and(|scene| scene.actors.get(index).is_some_and(|actor| actor.moves))
        };
        for (index, (prop, actor)) in actors.iter().zip(&scene.actors).enumerate() {
            let mut poses = prop.model.rest.clone();
            if let Some(motions) = prop.motions.as_ref().filter(|_| layer == 0) {
                let is_ahead = moment == Moment::Ahead && !has_moved(index);
                perform(motions, actor, is_ahead, &mut poses);
            }
            prop.model
                .draw(&poses, &camera, prop.skin, None, &mut commands);
        }
        if layer == 0 {
            self.effects
                .draw(&dialogue.effects, &camera, moment, &mut commands);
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

/// Moves the parts of a model as an actor moves.
fn perform(motions: &MotionSet, actor: &Actor, is_ahead: bool, poses: &mut [Pose]) {
    if let Some(motion) = actor.motion {
        if is_ahead {
            motions.apply_ahead(motion, actor.age, poses);
        } else {
            motions.apply(motion, actor.age, poses);
        }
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
