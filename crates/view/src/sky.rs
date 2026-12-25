use std::{collections::BTreeMap, sync::Arc};

use perihelion_game::{Area, GameData, Light};
use perihelion_graphics::{
    Backing, Camera, Command, Geometry, Lens, Pose, SpaceScene, TextureMemory,
};

use crate::{
    ViewError,
    props::{BACKDROP_SIZE, Prop, Shelf, aim, drift, load_prop, look_through, reset, shine},
};

pub const UPPER: usize = 1;

/// Lens for what is far away.
pub const LENS: Lens = Lens {
    angle: [0x92d, 0xd1b],
    range: [0x200, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: -75,
};
/// How far the picture of the lower screen is below that of the upper one.
const LOWER_SHIFT: i32 = -784;

/// Where the camera looks, how it is turned, and how far away it is.
const TARGET: [i32; 3] = [-8370, 43_200, -17_912];
const ANGLES: [u16; 2] = [0x1e78, 0x9430];
const DISTANCE: i32 = 0xffff;

/// Returns the light in most rooms, and in front of what is far away.
pub fn light() -> Light {
    Light::new([0x999, -0xb33, 0x800 - 0x999], [31; 3])
}

/// The whole screen as a viewport.
pub const WHOLE_SCREEN: [u8; 4] = [0, 0, 255, 191];

/// Space behind a menu, over both screens, with models in it.
#[derive(Debug)]
pub struct Sky {
    /// The region of space that it shows.
    pub area: Area,
    /// The models in it.
    pub props: Vec<Prop>,
    /// Colours of highlights, which are those of the region at first.
    pub highlights: [u16; 32],
    /// The textures of everything.
    pub memory: Arc<TextureMemory>,
    /// The memory that they leave free.
    pub shelf: Shelf,
    /// How far the pictures on the lower and the upper screen are moved.
    pub shifts: [i32; 2],
    backdrops: Vec<Prop>,
    engine: Geometry,
}

impl Sky {
    /// Loads the models. Some of the named ones load before what is far away, and the rest after it.
    pub fn load(
        data: &GameData,
        area: Area,
        before: &[&str],
        after: &[&str],
    ) -> Result<Self, ViewError> {
        let mut memory = TextureMemory::default();
        let mut shelf = Shelf {
            texels: 0,
            palette: 0,
            is_reversed: false,
        };
        let mut skins = BTreeMap::new();

        let mut get = |name: &str| {
            // Ships of the same type do not share their colours, which glimmer.
            if name.starts_with('S') {
                skins.clear();
            }
            let moves = data.file(&format!("/data/Cg/Motion/{name}.mot")).is_ok();
            load_prop(data, name, moves, &mut memory, &mut shelf, &mut skins)
        };

        let mut props = before
            .iter()
            .map(|name| get(name))
            .collect::<Result<Vec<_>, _>>()?;
        let backdrops = area
            .backdrops
            .iter()
            .map(|id| get(&format!("P{id:03}")))
            .collect::<Result<_, _>>()?;
        for name in after {
            props.push(get(name)?);
        }

        // The scene is lit once, before the camera turns anything.
        let mut engine = Geometry::default();
        for command in shine(0, light()) {
            engine.run(&command);
        }

        Ok(Self {
            area,
            props,
            highlights: area.highlights,
            memory: Arc::new(memory),
            shelf,
            shifts: [LENS.shift + LOWER_SHIFT, LENS.shift],
            backdrops,
            engine,
        })
    }

    /// Lights the models, instead of with the usual light.
    pub fn light(&mut self, light: Light) {
        for command in shine(0, light) {
            self.engine.run(&command);
        }
    }

    /// Returns the camera in front of it.
    pub fn camera() -> Camera {
        Camera::around(TARGET, ANGLES, DISTANCE)
    }

    /// Returns the commands that draw what is far away, after a number of passes.
    pub fn commands(&self, passes: u32, clock: u32, layer: usize) -> Vec<Command> {
        let camera = Self::camera();
        let lens = Lens {
            shift: self.shifts[layer],
            ..LENS
        };

        let mut commands = vec![Command::Viewport(WHOLE_SCREEN)];
        commands.extend(look_through(&lens));
        commands.extend(reset());
        commands.extend(aim(&camera));

        self.surround(&camera, passes, clock, &mut commands);
        commands
    }

    /// Adds the commands that draw what is far away around a camera.
    pub fn surround(&self, camera: &Camera, passes: u32, clock: u32, commands: &mut Vec<Command>) {
        for (index, prop) in self.backdrops.iter().enumerate() {
            let mut poses = prop.model.rest.clone();
            if let Some(root) = poses.first_mut() {
                *root = Pose {
                    scale: [BACKDROP_SIZE; 3],
                    angles: drift(index, self.area.speeds[index], passes.cast_signed(), clock),
                    position: camera.eye,
                };
            }
            prop.model.draw(&poses, camera, prop.skin, None, commands);
        }
    }

    /// Returns the picture that commands make.
    pub fn record(&mut self, commands: Vec<Command>) -> SpaceScene {
        const BLACK: u16 = 0;

        let backing = Backing {
            colour: BLACK,
            alpha: 31,
            highlights: self.highlights,
            outlines: None,
            fog: None,
        };
        self.engine.record(commands, &self.memory, backing)
    }
}
