use std::{collections::BTreeMap, sync::Arc};

use perihelion_game::{Game, GameData};
use perihelion_graphics::{
    Backing, Camera, Command, Finish, Geometry, Lens, SpaceScene, TextureMemory,
};

use crate::{
    ViewError,
    glimmer::Glimmer,
    props::{Prop, Shelf, aim, load_prop, reset, stand},
};

/// The lens for the whole picture.
pub const LENS: Lens = Lens {
    angle: [0x2c7, 0xfc2],
    range: [0x800, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 0,
};
const WHOLE_SCREEN: [u8; 4] = [0, 0, 255, 191];

/// Distance of the camera from what is far away.
const FAR: i32 = 0xffff;
/// How far the model turns with the clock.
const TURN: u32 = 0x32;

/// Lines around models, of which only the first eight groups have a colour of their own.
const OUTLINES: [u16; 8] = {
    let mut colours = [0x7720; 8];
    colours[0] = 0;
    colours
};

/// How a model shows.
#[derive(Debug, Clone, Copy)]
pub struct Stance {
    /// Where it is, along the line of sight.
    pub distance: i32,
    /// How far it is turned, besides its usual motion.
    pub spin: i32,
    /// How large it is, where 4096 stands for its own size, unless its file says that.
    pub scale: Option<i32>,
    /// A change to its look.
    pub finish: Option<Finish>,
}

/// A model that is loaded.
#[derive(Debug)]
struct Exhibit {
    name: String,
    prop: Prop,
    lights: Option<Glimmer>,
}

/// Returns the commands that start a picture.
pub fn start() -> impl Iterator<Item = Command> {
    reset().into_iter().chain([Command::Viewport(WHOLE_SCREEN)])
}

/// Returns the camera that looks at a model.
pub fn near() -> Camera {
    const DISTANCE: i32 = 256;

    Camera::around([0; 3], [0; 2], DISTANCE)
}

/// Shows a model that turns in front of what is far away.
#[derive(Debug)]
pub struct Preview {
    /// What is far away.
    space: Prop,
    exhibit: Option<Exhibit>,
    memory: Arc<TextureMemory>,
    /// Where the texture of the model goes.
    place: Shelf,
    engine: Geometry,
}

impl Preview {
    /// Loads what is always there.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        /// Effects, which take up memory.
        const EFFECTS: [&str; 5] = ["E000", "E001", "E002", "E003", "E004"];

        let mut memory = TextureMemory::default();
        let mut place = Shelf {
            texels: 0,
            palette: 0,
            is_reversed: false,
        };
        let mut skins = BTreeMap::new();
        let space = load_prop(data, "A010", true, &mut memory, &mut place, &mut skins)?;
        for name in EFFECTS {
            load_prop(data, name, false, &mut memory, &mut place, &mut skins)?;
        }

        Ok(Self {
            space,
            exhibit: None,
            memory: Arc::new(memory),
            place,
            engine: Geometry::default(),
        })
    }

    /// Loads a model, unless it is there. The lights on ships blink.
    pub fn load(&mut self, data: &GameData, name: String, is_ship: bool) -> Result<(), ViewError> {
        if self.exhibit.as_ref().is_some_and(|old| old.name == name) {
            return Ok(());
        }

        let memory = Arc::make_mut(&mut self.memory);
        let skins = &mut BTreeMap::new();
        let prop = load_prop(data, &name, false, memory, &mut self.place.clone(), skins)?;
        self.exhibit = Some(Exhibit {
            lights: is_ship.then(|| Glimmer::ship(memory, prop.skin)),
            name,
            prop,
        });
        Ok(())
    }

    /// Returns what commands draw.
    pub fn record(&mut self, game: &Game, commands: Vec<Command>) -> SpaceScene {
        let exhibit = self.exhibit.as_ref();
        if let Some(lights) = exhibit.and_then(|exhibit| exhibit.lights.as_ref()) {
            let clock = game.world.clock.wrapping_sub(1);
            lights.show(Arc::make_mut(&mut self.memory), Some(clock));
        }

        let backing = Backing {
            colour: 0,
            alpha: 31,
            highlights: game.world.area.highlights,
            outlines: Some(OUTLINES),
            fog: None,
        };
        self.engine.record(commands, &self.memory, backing)
    }

    /// Adds the commands that draw what is far away, after a number of steps.
    pub fn show_space(&self, steps: u32, commands: &mut Vec<Command>) {
        let camera = Camera::around([0; 3], [0; 2], FAR);
        commands.extend(aim(&camera));

        let poses = stand(&self.space, Some((0, steps)), camera.eye, 0);
        self.space
            .model
            .draw(&poses, &camera, self.space.skin, None, commands);
    }

    /// Adds the commands that draw the model that is loaded.
    pub fn show_model(&self, game: &Game, stance: Stance, commands: &mut Vec<Command>) {
        let Some(Exhibit { prop, .. }) = &self.exhibit else {
            return;
        };

        // The original counts a picture of the upper screen after it has drawn it.
        let clock = game.world.clock.wrapping_sub(1);
        let angle = clock.wrapping_mul(TURN).wrapping_add_signed(stance.spin) as u16;
        let mut poses = stand(prop, None, [0, 0, stance.distance], angle);
        if let Some((scale, root)) = stance.scale.zip(poses.first_mut()) {
            root.scale = [scale; 3];
        }
        prop.model
            .draw(&poses, &near(), prop.skin, stance.finish, commands);
    }
}
