use std::collections::BTreeMap;

use perihelion_game::{Area, GameData, Light};
use perihelion_graphics::{
    Backing, Camera, Command, Geometry, Lens, Pose, SpaceFrame, TextureMemory, draw,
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

const LIGHT_DIRECTION: [i32; 3] = [0x999, -0xb33, 0x800 - 0x999];
const LIGHT_COLOUR: [i32; 3] = [31; 3];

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
    pub memory: TextureMemory,
    backdrops: Vec<Prop>,
    engine: Geometry,
    /// The geometry engine with the polygons of each screen.
    prepared: [Geometry; 2],
}

impl Sky {
    /// Loads the models. The named ones load before the others if they are `first`.
    pub fn load(
        data: &GameData,
        area: Area,
        names: &[&str],
        first: bool,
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

        let mut props = Vec::new();
        if first {
            props = names
                .iter()
                .map(|name| get(name))
                .collect::<Result<_, _>>()?;
        }
        let backdrops = area
            .backdrops
            .iter()
            .map(|id| get(&format!("P{id:03}")))
            .collect::<Result<_, _>>()?;
        if !first {
            props = names
                .iter()
                .map(|name| get(name))
                .collect::<Result<_, _>>()?;
        }

        // The scene is lit once, before the camera turns anything.
        let mut engine = Geometry::default();
        for command in shine(0, Light::new(LIGHT_DIRECTION, LIGHT_COLOUR)) {
            engine.run(&command);
        }

        Ok(Self {
            area,
            props,
            highlights: area.highlights,
            memory,
            backdrops,
            engine,
            prepared: <[Geometry; 2]>::default(),
        })
    }

    /// Returns the camera in front of it.
    pub fn camera() -> Camera {
        Camera::around(TARGET, ANGLES, DISTANCE)
    }

    /// Returns the commands that draw what is far away, after a number of passes.
    pub fn commands(&self, passes: u32, clock: u32, layer: usize) -> Vec<Command> {
        let camera = Self::camera();
        let shift = if layer == UPPER { 0 } else { LOWER_SHIFT };
        let lens = Lens {
            shift: LENS.shift + shift,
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

    /// Keeps what the commands of a screen draw.
    pub fn prepare(&mut self, commands: &[Command], layer: usize) {
        for command in commands {
            self.engine.run(command);
        }
        self.prepared[layer].clone_from(&self.engine);
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        const BLACK: u16 = 0;

        let backing = Backing {
            colour: BLACK,
            alpha: 31,
            highlights: self.highlights,
            outlines: None,
            fog: None,
        };
        draw(&self.prepared[layer], &self.memory, &backing)
    }
}
