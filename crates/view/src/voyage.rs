use std::{collections::BTreeMap, ops::Range};

use perihelion_film::Film;
use perihelion_fixed::sine_cosine;
use perihelion_game::{Area, Face, Game, GameData, Light, Scenery, Unit, Voyage, World};
use perihelion_graphics::{
    Backdrop, Backing, Camera, Command, Fade, Frame, Geometry, Lens, Object, Picture, Plane, Pose,
    Skin, SpaceFrame, SpriteSheet, TextureMemory, draw,
};

use crate::{
    Moment, ViewError,
    effects::EffectView,
    glimmer::Glimmer,
    panel::{number, paint, pairs, play},
    props::{BACKDROP_SIZE, Prop, Shelf, aim, drift, load_prop, look_through, looks, reset, stand},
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
const FLAGSHIP_LENS: Lens = Lens {
    angle: [0x6c3, 0xe80],
    range: [0x200, 0x12_c000],
    scale: 0x1000,
    aspect: 0x1555,
    shift: 0,
};
const FLEET_LENS: Lens = Lens {
    angle: [0x800, 0xddb],
    ..FLAGSHIP_LENS
};
const COCKPIT_LENS: Lens = Lens {
    angle: [0x579, 0xf09],
    range: [0x10, 0x1000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 0,
};

const WHOLE_SCREEN: [u8; 4] = [0, 0, 255, 191];
const COLOUR: u16 = 0x2800;

/// Where the camera outside is, and how it is turned.
const CAMERA_TARGET: [i32; 3] = [0x30ca, 0x56b8, -0x4b42];
const CAMERA_ANGLES: [u16; 2] = [0, 0xc00];
const CAMERA_DISTANCE: i32 = 0x1000;

const COCKPIT_TARGET: [i32; 3] = [-150, -156, 1352];
const COCKPIT_ANGLES: [u16; 2] = [1650, 3090];
const COCKPIT_DISTANCE: i32 = 2048;

/// Direction in which ships face.
const COURSE: u16 = 0x8200;
/// Direction from which gates are shown.
const GATE_ANGLE: u16 = 0x7800;
/// How much the goal and what covers it turn with each picture.
const GOAL_TURNS: [i32; 2] = [10, -5];

const GAUGE_PRIORITY: u8 = 0;
const FRAME_PRIORITY: u8 = 1;
const FRAME_BANK: u8 = 0;
const GAUGE_BANK: u8 = 8;
const LOWER_ROW: i32 = 32;
/// How bright the frame and the cockpit behind it are.
const FRAME_GLOW: [i32; 2] = [16, 7];

/// The models of a voyage.
#[derive(Debug)]
struct Cast {
    area: Area,
    scenery: Scenery,
    backdrops: Vec<Prop>,
    /// The place at the end of the route, and what covers it.
    goal: Vec<Prop>,
    ships: Vec<Option<Prop>>,
    cockpit: Prop,
    monitor: Prop,
    effects: EffectView,
    memory: TextureMemory,
    glimmers: [Vec<Glimmer>; 2],
    engine: Geometry,
}

impl Cast {
    fn load(data: &GameData, area: Area, scenery: Scenery) -> Result<Self, ViewError> {
        const EFFECTS: [&str; 5] = ["E000", "E001", "E002", "E003", "E004"];
        const NO_MODEL: [u32; 2] = [200; 2];

        let mut memory = TextureMemory::default();
        let mut shelf = Shelf {
            texels: 0,
            palette: 0,
            is_reversed: false,
        };
        let mut skins = BTreeMap::new();
        let mut get = |name: &str, moves: bool| {
            // Ships of the same type do not share their colours, which glimmer.
            if name.starts_with('S') {
                skins.clear();
            }
            load_prop(data, name, moves, &mut memory, &mut shelf, &mut skins)
        };

        let cockpit = get(&format!("C{:03}", scenery.cockpit), false)?;
        let monitor = get(&format!("M{:03}", scenery.cockpit), false)?;
        let ships = scenery
            .ships
            .iter()
            .map(|ship| {
                ship.map(|ship| {
                    let name = format!("S{ship:03}");
                    let moves = data.file(&format!("/data/Cg/Motion/{name}.mot")).is_ok();
                    get(&name, moves)
                })
                .transpose()
            })
            .collect::<Result<Vec<_>, _>>()?;
        let backdrops = area
            .backdrops
            .iter()
            .map(|id| get(&format!("P{id:03}"), false))
            .collect::<Result<_, _>>()?;
        let goal = looks(data, scenery.goal, 200)
            .unwrap_or(NO_MODEL)
            .iter()
            .map(|id| get(&format!("P{id:03}"), false))
            .collect::<Result<_, _>>()?;
        let sets = EFFECTS
            .iter()
            .map(|name| get(name, false))
            .collect::<Result<Vec<_>, _>>()?;
        let effects = EffectView {
            skin: sets.first().map(|prop| prop.skin).unwrap_or_default(),
            sets: sets.into_iter().map(|prop| Some(prop.model)).collect(),
        };

        let ship_skins = ships.iter().flatten().map(|prop| prop.skin);
        let glimmers = [
            vec![Glimmer::cockpit(&memory, cockpit.skin)],
            ship_skins
                .map(|skin: Skin| Glimmer::ship(&memory, skin))
                .collect(),
        ];

        Ok(Self {
            area,
            scenery,
            backdrops,
            goal,
            ships,
            cockpit,
            monitor,
            effects,
            memory,
            glimmers,
            engine: Geometry::default(),
        })
    }

    /// Changes the colours that glimmer on a screen.
    fn glimmer(&mut self, world: &World, voyage: &Voyage, layer: usize) {
        // Those of the ships were already in place when the picture before was drawn.
        let clock = if layer == UPPER {
            (voyage.passes > 1).then(|| world.clock.wrapping_sub(2))
        } else {
            Some(world.clock)
        };

        for glimmer in &self.glimmers[layer] {
            glimmer.show(&mut self.memory, clock);
        }
    }

    fn backdrops(&self, camera: &Camera, voyage: &Voyage, clock: u32, commands: &mut Vec<Command>) {
        for (index, prop) in self.backdrops.iter().enumerate() {
            let mut poses = prop.model.rest.clone();
            if let Some(root) = poses.first_mut() {
                let steps = voyage.passes.cast_signed();
                *root = Pose {
                    scale: [BACKDROP_SIZE; 3],
                    angles: drift(index, self.area.speeds[index], steps, clock),
                    position: camera.eye,
                };
            }
            prop.model.draw(&poses, camera, prop.skin, None, commands);
        }
    }

    /// Draws the place at the end of the route, which gets nearer.
    fn goal(&self, camera: &Camera, voyage: &Voyage, is_gate: bool, commands: &mut Vec<Command>) {
        /// Distance from which the place starts to grow.
        const NEAR: i32 = 0x13e8;

        let distance = voyage.gauges.distance;
        let pictures = voyage.passes.div_ceil(2).cast_signed();

        for (prop, turn) in self.goal.iter().zip(GOAL_TURNS) {
            let mut poses = prop.model.rest.clone();
            if let Some(root) = poses.first_mut() {
                let angle = if is_gate {
                    GATE_ANGLE
                } else {
                    pictures.wrapping_mul(turn) as u16
                };
                *root = Pose {
                    scale: [NEAR.wrapping_sub(distance).clamp(1, NEAR); 3],
                    angles: [0, angle, 0],
                    position: [distance << 5, 100_000, -800_000],
                };
            }
            prop.model.draw(&poses, camera, prop.skin, None, commands);
        }
    }

    fn flagship(&self, camera: &Camera, clock: u32, commands: &mut Vec<Command>) {
        const POSITION: [i32; 3] = [-30_000, 10_000, -90_000];

        let Some(Some(prop)) = self.ships.first() else {
            return;
        };
        let mut poses = prop.model.rest.clone();
        if let Some(root) = poses.first_mut() {
            let sway = bob(clock);
            *root = Pose {
                scale: [flagship_size(self.scenery.flagship_length); 3],
                angles: [0, COURSE, 0],
                position: [0, 1, 2].map(|axis| POSITION[axis] + sway[axis]),
            };
        }
        prop.model.draw(&poses, camera, prop.skin, None, commands);
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "the original drops the fraction"
    )]
    fn fleet(&self, camera: &Camera, clock: u32, parade: u32, commands: &mut Vec<Command>) {
        const PLACES: [i32; 5] = [0, -10_000, 10_000, -20_000, 20_000];
        const MOTION: usize = 1;
        /// Steps between the movements of two ships.
        const DELAY: u32 = 0x20;

        for ((prop, place), delay) in self.ships.iter().zip(PLACES).zip(0..) {
            let Some(prop) = prop else {
                continue;
            };

            let across = (-50_000.0 - f64::from(place) * 0.7 * 4.0) as i32;
            let [x, y, z] = bob(clock.wrapping_add(delay * DELAY));
            let position = [across + x, y, z - 100_000];
            let motion = Some((MOTION, parade));
            let poses = stand(prop, motion, position, COURSE);
            prop.model.draw(&poses, camera, prop.skin, None, commands);
        }
    }

    fn upper(&self, world: &World, voyage: &Voyage, is_gate: bool) -> Vec<Command> {
        // The original counts this picture after it has drawn it.
        let clock = world.clock.wrapping_sub(1);
        let camera = Camera::around([0; 3], [0; 2], CAMERA_DISTANCE);
        let mut commands = shine(0, self.area.light).to_vec();
        commands.extend(reset());
        commands.extend(aim(&camera));
        commands.extend(look_through(&FAR_LENS));
        self.backdrops(&camera, voyage, clock, &mut commands);

        let camera = Camera::around(CAMERA_TARGET, CAMERA_ANGLES, CAMERA_DISTANCE);
        commands.extend(look_through(if world.shows_fleet {
            &FLEET_LENS
        } else {
            &FLAGSHIP_LENS
        }));
        commands.extend(aim(&camera));
        self.goal(&camera, voyage, is_gate, &mut commands);
        if world.shows_fleet {
            self.fleet(&camera, clock, voyage.parade, &mut commands);
        } else {
            self.flagship(&camera, clock, &mut commands);
        }
        self.effects
            .draw(&voyage.effects, &camera, Moment::Now, &mut commands);

        commands
    }

    fn lower(&self, world: &World, voyage: &Voyage, is_gate: bool) -> Vec<Command> {
        let camera = Camera::around([0; 3], [0; 2], CAMERA_DISTANCE);
        let mut commands = shine(0, self.area.light).to_vec();
        commands.push(Command::Viewport(WHOLE_SCREEN));
        commands.extend(reset());
        commands.extend(look_through(&FLEET_LENS));
        commands.extend(aim(&camera));
        self.goal(&camera, voyage, is_gate, &mut commands);
        commands.extend(aim(&camera));
        commands.extend(look_through(&FAR_LENS));
        self.backdrops(&camera, voyage, world.clock, &mut commands);

        let camera = Camera::around(COCKPIT_TARGET, COCKPIT_ANGLES, COCKPIT_DISTANCE);
        let [lamp, other] = self.area.cockpit_lights;
        commands.extend(look_through(&COCKPIT_LENS));
        commands.extend(aim(&camera));
        commands.extend(shine(0, circle(lamp, world.clock)));
        commands.extend(shine(1, other));
        for prop in [&self.cockpit, &self.monitor] {
            let mut poses = prop.model.rest.clone();
            if let Some(root) = poses.first_mut() {
                root.angles = [0; 3];
                root.position = tremble(world.clock);
            }
            prop.model
                .draw(&poses, &camera, prop.skin, None, &mut commands);
        }

        commands
    }
}

/// Draws a voyage.
#[derive(Debug)]
pub struct VoyageView {
    frame: Backdrop,
    gauges: Backdrop,
    signs: SpriteSheet,
    film: Film,
    /// The last pictures from outside, with the passes until then. The monitor shows the
    /// first of them.
    outside: Vec<(u32, Vec<u16>)>,
    cast: Option<Cast>,
    /// The geometry engine with the polygons of each screen.
    prepared: [Geometry; 2],
}

impl VoyageView {
    /// Loads the pictures that every voyage needs.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const SIGNS: &str = "/data/Cg/obd/E000OBJ.obd";
        const FILM: &str = "/data/Movie/MOB.mo";

        Ok(Self {
            frame: load(data, "E000BG1")?,
            gauges: load(data, "E000BG2")?,
            signs: SpriteSheet::parse(data.file(SIGNS)?)
                .ok_or_else(|| ViewError::Format(SIGNS.to_owned()))?,
            film: Film::parse(data.file(FILM)?)
                .ok_or_else(|| ViewError::Format(FILM.to_owned()))?,
            outside: Vec::new(),
            cast: None,
            prepared: <[Geometry; 2]>::default(),
        })
    }

    /// Prepares a screen for drawing, and returns what is not in three dimensions.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        voyage: &Voyage,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        let commands = self.commands(data, game, voyage, layer)?;
        if let Some(cast) = &mut self.cast {
            for command in &commands {
                cast.engine.run(command);
            }
            cast.glimmer(&game.world, voyage, layer);
            self.prepared[layer].clone_from(&cast.engine);
        }
        if layer != UPPER {
            self.show_monitor(&game.world, voyage);
        }

        Ok(if layer == UPPER {
            self.upper(voyage)
        } else {
            self.lower(voyage)
        })
    }

    /// Keeps the upper screen for the monitor.
    pub fn watch(&mut self, frame: &Frame, passes: u32) {
        /// How much smaller the monitor is.
        const STEP: usize = 4;

        self.outside
            .retain(|(earlier, _)| (1..=2).any(|age| earlier + 2 * age == passes));
        self.outside.push((passes, frame.reduced(STEP)));
    }

    /// Puts a picture on the monitor in the cockpit.
    fn show_monitor(&mut self, world: &World, voyage: &Voyage) {
        /// Bytes in a row of the texture, which is as wide as the picture.
        const ROW: usize = 128;

        let Some(cast) = &mut self.cast else {
            return;
        };
        let picture = if world.shows_outside {
            self.outside.first().map(|(_, picture)| &picture[..])
        } else {
            let number = voyage.film.saturating_sub(1) as usize;
            self.film.picture(number % self.film.length())
        };

        let rows = picture.unwrap_or_default().chunks(ROW / 2);
        let texels = &mut cast.memory.texels[cast.monitor.skin.texels()..];
        for (target, row) in texels.as_chunks_mut::<ROW>().0.iter_mut().zip(rows) {
            for (texel, colour) in target.as_chunks_mut().0.iter_mut().zip(row) {
                *texel = colour.to_le_bytes();
            }
        }
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        let Some(cast) = &self.cast else {
            return SpaceFrame::default();
        };
        let backing = Backing {
            colour: COLOUR,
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
        voyage: &Voyage,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let world = &game.world;
        let is_gate = world.route.length > 0 && world.place(data, world.route.end()).is_gate;
        let draw = |cast: &Cast, layer: usize| {
            let mut commands = if layer == UPPER {
                cast.upper(world, voyage, is_gate)
            } else {
                cast.lower(world, voyage, is_gate)
            };
            commands.push(Command::Swap);
            commands
        };

        let cast = match self.cast.take() {
            Some(cast) if cast.area == world.area && cast.scenery == voyage.scenery => cast,
            _ => {
                let mut cast = Cast::load(data, world.area, voyage.scenery)?;
                // The light at the start of a picture depends on the end of the one before.
                if voyage.passes > 1 {
                    for command in draw(&cast, 1 - layer) {
                        cast.engine.run(&command);
                    }
                }
                cast
            }
        };

        Ok(draw(self.cast.insert(cast), layer))
    }

    fn upper(&self, voyage: &Voyage) -> Picture {
        const SIGN_WINDOW: [Range<usize>; 2] = [4..240, 0..24];

        let mut picture = Picture {
            object_tiles: self.signs.tiles.clone(),
            objects: self.signs(voyage),
            object_window: Some(SIGN_WINDOW),
            planes: vec![(self.gauges(voyage), Fade::default())],
            ..Picture::default()
        };
        picture.object_palette.load(0, &self.signs.palette);
        self.colour(&mut picture);
        picture
    }

    fn lower(&self, voyage: &Voyage) -> Picture {
        let mut gauges = self.gauges(voyage);
        gauges.scroll[1] = LOWER_ROW * 8;

        let mut frame = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);
        frame.glow = Some(FRAME_GLOW);
        self.press(&mut frame, voyage);

        let mut picture = Picture {
            planes: vec![(gauges, Fade::default()), (frame, Fade::default())],
            ..Picture::default()
        };
        self.colour(&mut picture);
        picture
    }

    fn colour(&self, picture: &mut Picture) {
        const BLACK: u16 = 0;

        let palette = &mut picture.plane_palette;
        palette.load(GAUGE_BANK, &self.gauges.palette);
        palette.load(FRAME_BANK, &self.frame.palette);
        palette.load(FRAME_BANK, &[BLACK]);
    }

    /// Puts the buttons and the small moving displays on the frame of the cockpit.
    fn press(&self, plane: &mut Plane, voyage: &Voyage) {
        /// First of the looks of the buttons for the map, the monitor, and the fleet.
        const BUTTONS: [i32; 3] = [0, 3, 9];
        const HURRY: i32 = 6;
        const DISPLAYS: Range<usize> = 12..19;

        for (button, first) in voyage.buttons.iter().zip(BUTTONS) {
            let look = first + i32::from(button.face == Face::Pressed);
            paint(&self.frame, plane, look, button.age, [0, 0]);
        }
        let hurry = HURRY + i32::from(voyage.is_hurrying);
        paint(&self.frame, plane, hurry, 0, [0, 0]);

        let age = voyage.passes.saturating_sub(1);
        // The fighters of the last ship take the place of the first display in the original.
        let first = usize::from(voyage.gauges.units[4].is_some());
        for display in DISPLAYS.skip(first) {
            play(&self.frame, plane, display, age);
        }
    }

    /// Writes the numbers of both screens.
    fn gauges(&self, voyage: &Voyage) -> Plane {
        const AREAS: i32 = 0xd8;
        const FATIGUE: i32 = 0x94;
        const FATIGUE_STEPS: i32 = 0x31;
        const CREDITS: i32 = 0x75;
        const FAME: i32 = 0x80;
        const BLANK_PAIR: i32 = 0x6e;

        let gauges = &voyage.gauges;
        let mut plane = self.gauges.plane(GAUGE_PRIORITY, GAUGE_BANK);
        let mut show =
            |animation: i32, at: [i32; 2]| paint(&self.gauges, &mut plane, animation, 0, at);

        show((gauges.area + AREAS) & 0xff, [13, 3]);
        let [fatigue, limit] = gauges.fatigue;
        if limit != 0 {
            show(fatigue * FATIGUE_STEPS / limit + FATIGUE, [1, 4]);
        }
        number(&mut show, gauges.credits, 8, CREDITS, [7, 33]);
        number(&mut show, gauges.fame, 5, FAME, [6, 36]);
        for (row, unit) in (0..).zip(gauges.units) {
            write_unit(&mut show, row, unit);
        }
        pairs(&mut show, gauges.distance, 6, BLANK_PAIR, [4, 1]);

        plane
    }

    /// Returns the sprites on the line that shows how far the next place is.
    fn signs(&self, voyage: &Voyage) -> Vec<Object> {
        const LINE: usize = 0;
        const DASH: usize = 6;
        const PLACE: usize = 7;
        const START: i32 = 100;
        const TOP: i32 = 10;
        const LINE_LENGTH: i32 = 0x9c;
        const DASH_LENGTH: i32 = 32;
        const FIRST_DASH: i32 = 0x4f;

        let gauges = &voyage.gauges;
        let age = voyage.passes.div_ceil(2).saturating_sub(1);
        let mut signs: Vec<_> = self.signs.objects(LINE, age, [START, TOP]).collect();

        let way = gauges.remaining >> 4;
        if way < LINE_LENGTH {
            signs.extend(self.signs.objects(PLACE, 0, [START + way, TOP]));
        }
        let first = (gauges.distance >> 4) % DASH_LENGTH + FIRST_DASH;
        for dash in 0..8 {
            let x = first + dash * DASH_LENGTH;
            signs.extend(self.signs.objects(DASH, 0, [x, TOP]));
        }

        signs
    }
}

/// Shows the state of a ship in its column.
fn write_unit(show: &mut impl FnMut(i32, [i32; 2]), row: i32, unit: Option<Unit>) {
    const WIDTH: i32 = 6;
    const TOP: i32 = 19;
    const NAMES: i32 = 0x8a;
    const EMPTY: i32 = 0x8f;
    const CREW: i32 = 0x110;
    const HEALTH: i32 = 199;
    const BLANK_PAIR: i32 = 0x6e;
    const BAR_STEPS: i32 = 16;

    let left = row * WIDTH;
    let Some(unit) = unit else {
        show(EMPTY + row, [left, TOP]);
        return;
    };

    let bar = |[value, limit]: [i32; 2]| {
        let steps = value * BAR_STEPS;
        steps.checked_div(limit).unwrap_or(steps)
    };
    show(NAMES + row, [left, TOP]);
    show(CREW + bar(unit.crew), [left + 2, TOP + 2]);
    show(HEALTH + bar(unit.health), [left + 2, TOP + 1]);
    pairs(show, unit.health[0], 6, BLANK_PAIR, [left + 3, TOP + 3]);
    pairs(show, unit.fighters, 2, BLANK_PAIR, [left + 5, TOP + 4]);
    show(0x6f, [left + 2, TOP + 3]);
    show(0x70, [left + 3, TOP + 4]);
}

/// Returns the commands that turn on one of the lights.
const fn shine(number: u8, light: Light) -> [Command; 2] {
    [
        Command::LightDirection(number, light.direction),
        Command::LightColour(number, light.colour),
    ]
}

/// Lets the lamp in the cockpit go round.
fn circle(lamp: Light, clock: u32) -> Light {
    const SPEED: u32 = 10;
    const REACH: [i32; 3] = [4096, 1096, 3000];

    let [sine, cosine] = sine_cosine((clock << SPEED) as u16);
    let turned = [cosine, sine, sine];
    let direction =
        [0, 1, 2].map(|axis| ((REACH[axis] * turned[axis]) >> 12).clamp(-0x1000, 0xfff));

    Light {
        colour: lamp.colour,
        ..Light::new(direction, [0; 3])
    }
}

/// Returns the clock of the slower movements.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the original calculates with small floating-point numbers"
)]
fn slow(clock: u32) -> u32 {
    (0.8 * clock.cast_signed() as f32) as i32 as u32
}

/// Returns how far a ship has drifted from its place.
fn bob(clock: u32) -> [i32; 3] {
    const REACH: i32 = 0x23;

    let [x, _] = sine_cosine(((clock & 0x3f) << 10) as u16);
    let [y, _] = sine_cosine(((clock.wrapping_add(3000) & 0x7f) << 9) as u16);
    let [_, z] = sine_cosine(((slow(clock) & 0x3f) << 10) as u16);
    [x, y, z].map(|part| (part >> 8) * REACH)
}

/// Returns where the cockpit is, which trembles a little.
fn tremble(clock: u32) -> [i32; 3] {
    let [x, _] = sine_cosine(((clock & 0x7f) << 9) as u16);
    let [y, _] = sine_cosine(((clock.wrapping_add(3000) & 0xff) << 8) as u16);
    let [_, z] = sine_cosine(((slow(clock) & 0x7f) << 9) as u16);
    [-(x >> 9), -(y >> 9), COCKPIT_DISTANCE - (z >> 9)]
}

/// Returns the size of the flagship, so that small and large ones fit on the screen.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the original calculates with small floating-point numbers"
)]
fn flagship_size(length: i32) -> i32 {
    let length = length as f32;
    let size = 345.0 * (4608.0 / length) + length * 0.05;
    (size as i32).wrapping_mul(15)
}
