use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use perihelion_game::{Area, Button, Face, Game, GameData, GateMap, GateSign, GateSymbol, World};
use perihelion_graphics::{
    Backdrop, Backing, Camera, Command, Fade, Geometry, Lens, Picture, Plane, Pose, TextureMemory,
};

use crate::{
    Shot, ViewError,
    panel::paint,
    props::{
        BACKDROP_SIZE, Prop, Shelf, aim, drift, lights, load_prop, look_through, reset, stand,
    },
    stage::load,
};

const UPPER: usize = 1;

const FAR_LENS: Lens = Lens {
    angle: [0x92d, 0xf4d],
    range: [0x200, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 0xfa,
};
const GATE_LENS: Lens = Lens {
    angle: [0x2c7, 0xfc2],
    range: [0x200, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 0,
};
const GALAXY_LENS: Lens = Lens {
    angle: [0xc42, 0xa49],
    range: [0x80, 0x6_4000],
    scale: 0x1000,
    aspect: 0x1555,
    shift: 0,
};
const WHOLE_SCREEN: [u8; 4] = [0, 0, 255, 191];

/// Models of void gates: the usual one, and the ancient one.
const GATES: [&str; 2] = ["U050", "U051"];
/// Star systems whose gate is the ancient one.
const ANCIENT: [i32; 4] = [41, 42, 68, 69];
/// How the gate stands.
const GATE_POSE: Pose = Pose {
    scale: [0xf0; 3],
    angles: [0, 0x4800, 0],
    position: [0, 0, -100_000],
};

/// Models on the map: the galaxy, both rings, and the kinds of star systems, and whether they move.
const SIGNS: [(&str, bool); 7] = [
    ("F200", false),
    ("F202", false),
    ("F203", false),
    ("F201", false),
    ("F208", true),
    ("F209", true),
    ("F210", true),
];
const GALAXY: usize = 0;
const DESTINATION: usize = 2;
const ORIGIN: usize = 3;
const FIRST_KIND: usize = 4;

const FRAME_PRIORITY: u8 = 1;
const FRAME_BANK: u8 = 0;
const LOWER_ROW: i32 = 32;

/// The models of the scene.
#[derive(Debug)]
struct Cast {
    area: Area,
    backdrops: Vec<Prop>,
    gates: Vec<Prop>,
    signs: Vec<Prop>,
    memory: Arc<TextureMemory>,
    engine: Geometry,
}

impl Cast {
    fn load(data: &GameData, world: &World) -> Result<Self, ViewError> {
        let mut memory = TextureMemory::default();
        let mut shelf = Shelf {
            texels: 0,
            palette: 0,
            is_reversed: false,
        };
        let mut skins = BTreeMap::new();
        let mut get = |name: &str, moves: bool| {
            load_prop(data, name, moves, &mut memory, &mut shelf, &mut skins)
        };

        let backdrops = world
            .area
            .backdrops
            .iter()
            .map(|id| get(&format!("P{id:03}"), false))
            .collect::<Result<_, _>>()?;
        let gates = GATES
            .iter()
            .map(|name| get(name, false))
            .collect::<Result<_, _>>()?;
        let signs = SIGNS
            .iter()
            .map(|(name, moves)| get(name, *moves))
            .collect::<Result<_, _>>()?;

        let mut engine = Geometry::default();
        for command in lights(world.area.light) {
            engine.run(&command);
        }

        Ok(Self {
            area: world.area,
            backdrops,
            gates,
            signs,
            memory: Arc::new(memory),
            engine,
        })
    }

    /// Finds the model of a sign, and the step of its motion.
    fn sign(&self, symbol: GateSymbol) -> Option<(&Prop, Option<u32>)> {
        let (index, age) = match symbol {
            GateSymbol::Destination => (DESTINATION, None),
            GateSymbol::Origin => (ORIGIN, None),
            GateSymbol::StarSystem { kind, age } => (FIRST_KIND + kind, Some(age)),
            GateSymbol::Galaxy => (GALAXY, None),
        };

        Some((self.signs.get(index)?, age))
    }

    fn upper(&self, map: &GateMap) -> Vec<Command> {
        let mut commands = reset().to_vec();
        commands.extend(aim(&Camera::around([0; 3], [0; 2], 0x1000)));
        commands.extend(look_through(&GALAXY_LENS));

        let camera = Camera::around([0, 0, 0x1000], [0; 2], 0x100);
        commands.extend(reset());
        commands.extend(aim(&camera));

        for sign in &map.signs {
            let Some((prop, age)) = self.sign(sign.symbol) else {
                continue;
            };
            let poses = stand(prop, age.map(|age| (0, age)), sign.position, 0);
            commands.push(Command::Name(name(sign)));
            prop.model
                .draw(&poses, &camera, prop.skin, None, &mut commands);
        }

        commands
    }

    fn lower(&self, world: &World, map: &GateMap) -> Vec<Command> {
        let camera = Camera::around([0; 3], [0; 2], 0x1000);
        let mut commands = reset().to_vec();
        commands.extend(aim(&camera));
        commands.extend(look_through(&FAR_LENS));

        for (index, prop) in self.backdrops.iter().enumerate() {
            let pose = Pose {
                scale: [BACKDROP_SIZE; 3],
                angles: drift(index, world.area.speeds[index], map.steps, world.clock),
                position: camera.eye,
            };
            put(prop, pose, &camera, &mut commands);
        }

        let camera = Camera::around([-0x1_00d0, 0, 0x1000], [0, 0xe770], 0x100);
        commands.push(Command::Viewport(WHOLE_SCREEN));
        commands.extend(look_through(&GATE_LENS));
        commands.extend(aim(&camera));

        let gate = usize::from(ANCIENT.contains(&map.origin));
        put(&self.gates[gate], GATE_POSE, &camera, &mut commands);
        commands
    }
}

/// Draws the map of the galaxy, and the gate through which the player can go.
#[derive(Debug)]
pub struct GateMapView {
    frame: Backdrop,
    cast: Option<Cast>,
}

impl GateMapView {
    /// Loads the pictures that every map needs.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            frame: load(data, "D000BG1")?,
            cast: None,
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        map: &GateMap,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let commands = self.commands(data, game, map, layer)?;
        let scene = self.cast.as_mut().map(|cast| {
            let backing = Backing {
                colour: 0,
                alpha: 31,
                highlights: cast.area.highlights,
                outlines: None,
                fog: None,
            };
            cast.engine.record(commands, &cast.memory, backing)
        });

        Ok(Shot::new(scene, self.picture(map, layer)))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        map: &GateMap,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let world = &game.world;
        let cast = match self.cast.take() {
            Some(cast) if cast.area == world.area => cast,
            _ => Cast::load(data, world)?,
        };
        let cast = self.cast.insert(cast);

        let mut commands = if layer == UPPER {
            cast.upper(map)
        } else {
            cast.lower(world, map)
        };
        commands.push(Command::Swap);

        Ok(commands)
    }

    fn picture(&self, map: &GateMap, layer: usize) -> Picture {
        const BLACK: u16 = 0;

        let mut picture = Picture::default();
        let mut frame = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);
        self.label(&mut frame, map);
        if layer != UPPER {
            frame.scroll[1] = LOWER_ROW * 8;
        }
        picture.planes.push((frame, Fade::default()));

        picture.plane_palette.load(FRAME_BANK, &self.frame.palette);
        picture.plane_palette.load(FRAME_BANK, &[BLACK]);
        picture
    }

    /// Writes where the player is, where the gate can lead, and the buttons.
    fn label(&self, plane: &mut Plane, map: &GateMap) {
        /// First of the three looks of each button.
        const BUTTONS: [i32; 2] = [0x7a, 0x7d];
        const FIRST_DESTINATION: i32 = 0x84;
        const FIRST_ORIGIN: i32 = 0x14c;
        const LIST: [i32; 2] = [14, 37];

        for (Button { face, age }, first) in map.buttons.into_iter().zip(BUTTONS) {
            let look = match face {
                Face::Ready => 0,
                Face::Pressed => 1,
                Face::Off => 2,
            };
            paint(&self.frame, plane, first + look, age, [0, LOWER_ROW]);
        }

        for (row, y) in map.destinations.iter().zip((LIST[1]..).step_by(2)) {
            let is_chosen = map.shown == Some(*row);
            let look = FIRST_DESTINATION + row * 2 + i32::from(is_chosen);
            paint(&self.frame, plane, look, 0, [LIST[0], y]);
        }
        paint(
            &self.frame,
            plane,
            FIRST_ORIGIN + map.origin,
            0,
            [0, LOWER_ROW],
        );
    }
}

/// Returns a name for a sign, as many look the same.
///
/// A choice adds signs in the middle of the list, so their order does not tell them apart.
fn name(sign: &GateSign) -> u64 {
    let mut name = DefaultHasher::new();
    std::mem::discriminant(&sign.symbol).hash(&mut name);
    sign.place.hash(&mut name);
    name.finish()
}

/// Draws a model with its root in a pose.
fn put(prop: &Prop, pose: Pose, camera: &Camera, commands: &mut Vec<Command>) {
    let mut poses = prop.model.rest.clone();
    if let Some(root) = poses.first_mut() {
        *root = pose;
    }
    prop.model.draw(&poses, camera, prop.skin, None, commands);
}
