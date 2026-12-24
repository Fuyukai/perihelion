use std::collections::BTreeMap;

use perihelion_game::{Area, Button, Face, Game, GameData, StarMap, Symbol, World};
use perihelion_graphics::{
    Backdrop, Backing, Camera, Command, Fade, Finish, Geometry, Lens, Picture, Plane, Pose,
    SpaceFrame, TextureMemory, draw,
};

use crate::{
    Moment, ViewError,
    effects::EffectView,
    props::{BACKDROP_SIZE, Prop, Shelf, aim, drift, lights, load_prop, look_through, reset},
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
const SUBJECT_LENS: Lens = Lens {
    angle: [0x800, 0xddb],
    range: [0x200, 0x12_c000],
    scale: 0x1000,
    aspect: 0x1400,
    shift: 0,
};
const CHART_LENS: Lens = Lens {
    angle: [0xfc2, 0x2c7],
    range: [0x200, 0x6_4000],
    scale: 0x1000,
    aspect: 0x1555,
    shift: 0,
};

/// The part of the upper screen that shows a place.
const SUBJECT_WINDOW: [u8; 4] = [7, 99, 97, 171];
const WHOLE_SCREEN: [u8; 4] = [0, 0, 255, 191];
const SUBJECT_DEPTH: i32 = -0xc_6500;
/// Direction from which gates are shown.
const GATE_ANGLE: u16 = 0x6000;
/// How much a place and what covers it turn with each step.
const SUBJECT_TURNS: [i32; 2] = [10, -5];

const UPPER_COLOUR: u16 = 0x2800;
const LOWER_COLOUR: u16 = 0x400;

/// Models of the signs, and whether they move.
const SIGNS: [(&str, bool); 9] = [
    ("G007", false),
    ("G008", true),
    ("G010", false),
    ("G011", true),
    ("G012", false),
    ("G013", false),
    ("G005", false),
    ("G006", false),
    ("G009", true),
];
/// Models of the lights, by the number of their set.
const LIGHTS: [(usize, &str); 2] = [(0, "E005"), (2, "E007")];

/// Number of the first model that shows a place.
const FIRST_LOOK: u32 = 400;

const FRAME_PRIORITY: u8 = 1;
const FRAME_BANK: u8 = 0;
const EMBLEM_BANK: u8 = 8;
const LOWER_ROW: i32 = 32;

/// The models of a map.
#[derive(Debug)]
struct Cast {
    area: Area,
    rows: [Vec<i32>; 2],
    backdrops: Vec<Prop>,
    signs: Vec<Prop>,
    lights: EffectView,
    /// The name of each place, the place itself, and what covers it.
    places: Vec<[Prop; 3]>,
    landmarks: Vec<Prop>,
    memory: TextureMemory,
    engine: Geometry,
}

impl Cast {
    fn load(data: &GameData, world: &World, map: &StarMap) -> Result<Self, ViewError> {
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

        let signs = SIGNS
            .iter()
            .map(|(name, moves)| get(name, *moves))
            .collect::<Result<_, _>>()?;

        let mut lights = EffectView {
            sets: Vec::new(),
            skin: perihelion_graphics::Skin::default(),
        };
        for (set, name) in LIGHTS {
            let prop = get(name, false)?;
            if set == 0 {
                lights.skin = prop.skin;
            }
            lights.sets.resize_with(set, || None);
            lights.sets.push(Some(prop.model));
        }

        let backdrops = world
            .area
            .backdrops
            .iter()
            .map(|id| get(&format!("P{id:03}"), false))
            .collect::<Result<_, _>>()?;

        let mut places = Vec::new();
        let mut last = [FIRST_LOOK; 2];
        for row in &map.places {
            // The original looks at the last place's file again if there is none.
            last = looks(data, *row).unwrap_or(last);
            let [subject, cover] = last;
            places.push([
                get(&format!("N{row:03}"), false)?,
                get(&format!("P{subject:03}"), false)?,
                get(&format!("P{cover:03}"), false)?,
            ]);
        }

        let landmarks = map
            .landmarks
            .iter()
            .map(|row| {
                let model = world.landmark(data, *row).model + 50;
                get(&format!("G{model:03}"), false)
            })
            .collect::<Result<_, _>>()?;

        let mut engine = Geometry::default();
        for command in lights_of(world) {
            engine.run(&command);
        }

        Ok(Self {
            area: world.area,
            rows: [map.places.clone(), map.landmarks.clone()],
            backdrops,
            signs,
            lights,
            places,
            landmarks,
            memory,
            engine,
        })
    }

    fn is_for(&self, world: &World, map: &StarMap) -> bool {
        self.area == world.area && self.rows == [&map.places, &map.landmarks].map(Vec::clone)
    }

    /// Finds the model of a sign, and the step of its motion.
    fn sign(&self, symbol: Symbol) -> Option<(&Prop, Option<u32>)> {
        let (index, age) = match symbol {
            Symbol::Landmark(index) => return Some((self.landmarks.get(index)?, None)),
            Symbol::Name(index) => return Some((&self.places.get(index)?[0], None)),
            Symbol::Near { is_gate: false } => (0, None),
            Symbol::End {
                is_gate: false,
                age,
            } => (1, Some(age)),
            Symbol::Near { is_gate: true } => (2, None),
            Symbol::End { is_gate: true, age } => (3, Some(age)),
            Symbol::Remote { is_gate: false } => (4, None),
            Symbol::Remote { is_gate: true } => (5, None),
            Symbol::Fleet(age) => (8, Some(age)),
        };

        Some((self.signs.get(index)?, age))
    }

    fn upper(&self, data: &GameData, world: &World, map: &StarMap) -> Vec<Command> {
        let camera = Camera::around([0; 3], [0; 2], 0x1000);
        let mut commands = reset().to_vec();
        commands.extend(aim(&camera));
        commands.extend(look_through(&FAR_LENS));

        // The original counts this picture after it has drawn it.
        let clock = world.clock.wrapping_sub(1);
        for (index, prop) in self.backdrops.iter().enumerate() {
            let mut poses = prop.model.rest.clone();
            if let Some(root) = poses.first_mut() {
                *root = Pose {
                    scale: [BACKDROP_SIZE; 3],
                    angles: drift(index, world.area.speeds[index], map.steps, clock),
                    position: camera.eye,
                };
            }
            prop.model
                .draw(&poses, &camera, prop.skin, None, &mut commands);
        }

        commands.push(Command::Viewport(SUBJECT_WINDOW));
        commands.extend(look_through(&SUBJECT_LENS));
        commands.extend(reset());
        commands.extend(aim(&camera));

        let is_gate = world.place(data, world.route.end()).is_gate;
        let views = map.views.get(map.subject).copied().unwrap_or_default();
        let subject = self
            .places
            .get(map.subject)
            .map_or(&[][..], |props| &props[1..]);
        for (prop, turn) in subject.iter().zip(SUBJECT_TURNS) {
            let angle = if is_gate {
                GATE_ANGLE
            } else {
                (views * turn) as u16
            };
            let poses = stand(prop, None, [0, 0, SUBJECT_DEPTH], angle);
            prop.model
                .draw(&poses, &camera, prop.skin, None, &mut commands);
        }

        commands
    }

    fn lower(&self, map: &StarMap) -> Vec<Command> {
        let camera = Camera::around([0, 0, 0x1000], [0; 2], 0x100);
        let mut commands = vec![Command::Viewport(WHOLE_SCREEN)];
        commands.extend(look_through(&CHART_LENS));
        commands.extend(reset());
        commands.extend(aim(&camera));

        for sheet in &map.sheets {
            for sign in &sheet.signs {
                let Some((prop, age)) = self.sign(sign.symbol) else {
                    continue;
                };

                let finish = Finish {
                    alpha: sign.alpha,
                    group: sign.group,
                };
                let poses = stand(prop, age, sign.position, 0);
                prop.model
                    .draw(&poses, &camera, prop.skin, Some(finish), &mut commands);
            }
            self.lights
                .draw(&sheet.lights, &camera, Moment::Now, &mut commands);
        }

        commands
    }
}

/// Draws the star map.
#[derive(Debug)]
pub struct MapView {
    frame: Backdrop,
    emblems: Backdrop,
    cast: Option<Cast>,
    /// The geometry engine with the polygons of each screen.
    prepared: [Geometry; 2],
}

impl MapView {
    /// Loads the pictures that every map needs.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            frame: load(data, "P000BG1")?,
            emblems: load(data, "P000BG2")?,
            cast: None,
            prepared: <[Geometry; 2]>::default(),
        })
    }

    /// Prepares a screen for drawing, and returns what is not in three dimensions.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        map: &StarMap,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        let commands = self.commands(data, game, map, layer)?;
        if let Some(cast) = &mut self.cast {
            for command in &commands {
                cast.engine.run(command);
            }
            self.prepared[layer].clone_from(&cast.engine);
        }

        Ok(self.picture(data, &game.world, map, layer))
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        let Some(cast) = &self.cast else {
            return SpaceFrame::default();
        };
        let backing = Backing {
            colour: if layer == UPPER {
                UPPER_COLOUR
            } else {
                LOWER_COLOUR
            },
            alpha: 31,
            highlights: cast.area.highlights,
        };

        draw(&self.prepared[layer], &cast.memory, &backing)
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        map: &StarMap,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let world = &game.world;
        let cast = match self.cast.take() {
            Some(cast) if cast.is_for(world, map) => cast,
            _ => Cast::load(data, world, map)?,
        };
        let cast = self.cast.insert(cast);

        let mut commands = if layer == UPPER {
            cast.upper(data, world, map)
        } else {
            cast.lower(map)
        };
        commands.push(Command::Swap);

        Ok(commands)
    }

    fn picture(&self, data: &GameData, world: &World, map: &StarMap, layer: usize) -> Picture {
        const BLACK: u16 = 0;

        let mut picture = Picture::default();
        let mut frame = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);
        self.label(&mut frame, data, world, map);
        if layer != UPPER {
            frame.scroll[1] = LOWER_ROW * 8;
        }
        picture.planes.push((frame, Fade::default()));

        if layer == UPPER {
            let mut emblem = self.emblems.plane(FRAME_PRIORITY, EMBLEM_BANK);
            paint(&self.emblems, &mut emblem, map.emblem, 0, [0, 0]);
            picture.planes.push((emblem, Fade::default()));
        }

        picture
            .plane_palette
            .load(EMBLEM_BANK, &self.emblems.palette);
        picture.plane_palette.load(FRAME_BANK, &self.frame.palette);
        picture.plane_palette.load(FRAME_BANK, &[BLACK]);
        picture
    }

    /// Writes what the player should know about the route and the last place on it.
    fn label(&self, plane: &mut Plane, data: &GameData, world: &World, map: &StarMap) {
        /// First of the three looks of each button.
        const BUTTONS: [i32; 4] = [0, 3, 6, 9];
        const SMALL_DIGITS: i32 = 0x16;
        const DIGITS: i32 = 0x21;
        const LARGE_DIGITS: i32 = 0x2c;
        const PEOPLE: i32 = 100;

        let end = world.route.end();
        let place = world.place(data, end);
        let mut show = |animation: i32, at: [i32; 2]| paint(&self.frame, plane, animation, 0, at);

        let population = place.population * PEOPLE;
        if population != 0 {
            number(&mut show, population, 7, DIGITS, [7, 0x10]);
        }
        number(&mut show, map.distance, 7, SMALL_DIGITS, [0x14, 0x15]);
        number(&mut show, map.layer + 1, 2, LARGE_DIGITS, [0x1b, LOWER_ROW]);

        // Two bits, and a third value for the first of these.
        let services = place.services;
        let has = |shift: i32, mask: i32| i32::from(services >> shift & mask == 2);
        let port = if has(12, 3) == 1 {
            2
        } else {
            i32::from(services >> 14 == 1)
        };
        for animation in [
            0x40 + port,
            0x43 + has(8, 15),
            0x45 + has(4, 15),
            0x47 + has(0, 3),
            0x4d + i32::from(place.has_event),
            if population == 0 { 0xd } else { 0xc },
        ] {
            show(animation, [0, 0]);
        }

        show(0x6c + place.nation, [7, 13]);
        show(0x8a + end, [0x13, 4]);
        show(
            0x280 + world.place(data, world.route.nodes[0]).area,
            [4, LOWER_ROW],
        );
        show(0x49 + place.plans, [0, 0]);

        for (Button { face, age }, first) in map.buttons.into_iter().zip(BUTTONS) {
            let look = match face {
                Face::Ready => 0,
                Face::Pressed => 1,
                Face::Off => 2,
            };
            paint(&self.frame, plane, first + look, age, [0, LOWER_ROW]);
        }
    }
}

/// Returns the commands that light a map.
fn lights_of(world: &World) -> [Command; 3] {
    lights(world.area.light)
}

/// Reads which models show a place, and what covers it.
fn looks(data: &GameData, row: i32) -> Option<[u32; 2]> {
    let file = data.file(&format!("/data/Config/SP{row:03}.dat")).ok()?;
    let word = |at: usize| {
        let bytes = file.get(at..)?.first_chunk()?;
        Some(u32::from_le_bytes(*bytes) + FIRST_LOOK)
    };

    Some([word(4)?, word(8)?])
}

/// Returns the poses of a model that stands somewhere, and moves if it can.
fn stand(prop: &Prop, age: Option<u32>, position: [i32; 3], angle: u16) -> Vec<Pose> {
    let mut poses = prop.model.rest.clone();
    let motion = prop.motions.as_ref().zip(age);
    if let Some((motions, age)) = motion {
        motions.apply(0, age, &mut poses);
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

/// Puts a step of an animation on a plane.
fn paint(backdrop: &Backdrop, plane: &mut Plane, animation: i32, age: u32, at: [i32; 2]) {
    let picture = usize::try_from(animation)
        .ok()
        .and_then(|animation| backdrop.animations.get(animation))
        .and_then(|animation| animation.picture(age));

    if let Some(picture) = picture {
        backdrop.paint(plane, picture, at);
    }
}

/// Writes a number, whose digits follow the animation `zero`. A blank comes before that.
fn number(
    show: &mut impl FnMut(i32, [i32; 2]),
    value: i32,
    width: usize,
    zero: i32,
    [x, y]: [i32; 2],
) {
    let text = format!("{:>width$}", value.unsigned_abs());

    for (digit, x) in text.chars().zip(x..) {
        let animation = digit
            .to_digit(10)
            .map_or(zero - 1, |digit| zero + digit.cast_signed());
        show(animation, [x, y]);
    }
}
