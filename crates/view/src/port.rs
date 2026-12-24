use std::collections::BTreeMap;

use perihelion_game::{Area, Button, Face, Game, GameData, Offer, Panel, Port, Site, World};
use perihelion_graphics::{
    Backdrop, Backing, Camera, Command, Fade, Geometry, Lens, Object, Picture, Plane, Pose,
    SpaceFrame, SpriteSheet, TextureMemory, draw,
};

use crate::{
    ViewError,
    glimmer::Glimmer,
    panel::{number, paint},
    props::{BACKDROP_SIZE, Prop, Shelf, aim, drift, load_prop, look_through, reset, shine, stand},
    stage::load,
};

const UPPER: usize = 1;

/// How far the picture of the lower screen is below that of the upper one.
const LOWER_SHIFT: i32 = -1060;

const ORBIT_LENS: Lens = Lens {
    angle: [0x92d, 0xf4d],
    range: [0x200, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 250,
};
const SKY_LENS: Lens = Lens {
    angle: [0x92d, 0xd1b],
    aspect: 0xaaa,
    shift: 1450,
    ..ORBIT_LENS
};
const TOWN_LENS: Lens = Lens {
    shift: -250,
    ..SKY_LENS
};

/// Where the cameras look, how they are turned, and how far away they are.
const ORBIT_TARGET: [i32; 3] = [-8370, 43_200, -17_912];
const ORBIT_ANGLES: [u16; 2] = [0x1e78, 0x9430];
const GROUND_TARGET: [i32; 3] = [0, 0, -100];
const CAMERA_DISTANCE: i32 = 0xffff;

/// Height of the sky's centre above the ground, and how the ground is tilted.
const SKY_HEIGHT: i32 = 0x27_6dc0;
const GROUND_TILT: u16 = 0xcd9c;

const WHOLE_SCREEN: [u8; 4] = [0, 0, 255, 191];
const PANEL_PRIORITY: u8 = 2;
const PANEL_BANK: u8 = 0;
const GAUGE_PRIORITY: u8 = 1;
const GAUGE_BANK: u8 = 7;
const LOWER_ROW: i32 = 32;

/// The models of one of the views.
#[derive(Debug)]
struct Set {
    station: Prop,
    planet: Vec<Prop>,
}

/// The models of a space port.
#[derive(Debug)]
struct Cast {
    area: Area,
    site: Site,
    backdrops: Vec<Prop>,
    orbit: Set,
    ground: Set,
    /// What is on the ground everywhere.
    base: Prop,
    glimmer: Glimmer,
    /// Textures of the view from orbit, and of the one from the ground.
    memories: [TextureMemory; 2],
    engine: Geometry,
}

impl Cast {
    fn load(data: &GameData, area: Area, site: Site) -> Result<Self, ViewError> {
        let mut memory = TextureMemory::default();
        let mut shelf = Shelf {
            texels: 0,
            palette: 0,
            is_reversed: false,
        };
        let mut skins = BTreeMap::new();
        let mut get = |series: char, id: u32| {
            let name = format!("{series}{id:03}");
            load_prop(data, &name, false, &mut memory, &mut shelf, &mut skins)
        };

        let station = get('U', site.orbit.station)?;
        let backdrops = area
            .backdrops
            .iter()
            .map(|id| get('P', *id))
            .collect::<Result<_, _>>()?;
        let planet = site
            .orbit
            .planet
            .iter()
            .map(|id| get('P', *id))
            .collect::<Result<_, _>>()?;
        let orbit = Set { station, planet };
        let base = get('B', site.base)?;

        // What is on the ground takes the place of what is in orbit.
        let mut ground_memory = memory.clone();
        let mut replace = |old: &Prop, id: u32| {
            let mut shelf = Shelf {
                texels: old.skin.texels(),
                palette: old.skin.colours(),
                is_reversed: false,
            };
            let name = format!("B{id:03}");
            let skins = &mut BTreeMap::new();
            load_prop(data, &name, false, &mut ground_memory, &mut shelf, skins)
        };
        let ground = Set {
            station: replace(&orbit.station, site.ground.station)?,
            planet: orbit
                .planet
                .iter()
                .zip(site.ground.planet)
                .map(|(old, id)| replace(old, id))
                .collect::<Result<_, _>>()?,
        };

        Ok(Self {
            area,
            site,
            backdrops,
            glimmer: Glimmer::ship(&memory, orbit.station.skin),
            orbit,
            ground,
            base,
            memories: [memory, ground_memory],
            engine: Geometry::default(),
        })
    }

    fn commands(&self, world: &World, port: &Port, layer: usize) -> Vec<Command> {
        let mut commands = vec![Command::Viewport(WHOLE_SCREEN)];
        commands.extend(shine(1, self.area.port_light));
        commands.extend(shine(0, port.vista().light));

        if port.is_ground {
            self.ground(port, layer, &mut commands);
        } else {
            self.orbit(world, port, layer, &mut commands);
        }
        commands.push(Command::Swap);
        commands
    }

    fn orbit(&self, world: &World, port: &Port, layer: usize, commands: &mut Vec<Command>) {
        let camera = Camera::around(ORBIT_TARGET, ORBIT_ANGLES, CAMERA_DISTANCE);
        commands.extend(look_through(&lens(&ORBIT_LENS, layer)));
        commands.extend(reset());
        commands.extend(aim(&camera));

        // The original counts a picture of the upper screen after it has drawn it.
        let clock = world.clock.wrapping_sub(u32::from(layer == UPPER));
        for (index, prop) in self.backdrops.iter().enumerate() {
            let steps = port.space_passes.cast_signed();
            let pose = Pose {
                scale: [BACKDROP_SIZE; 3],
                angles: drift(index, self.area.speeds[index], steps, clock),
                position: camera.eye,
            };
            place(prop, pose, &camera, commands);
        }

        let Set { station, planet } = &self.orbit;
        let poses = stand(station, None, port.outlook.station, 0);
        station
            .model
            .draw(&poses, &camera, station.skin, None, commands);
        for (prop, turn) in planet.iter().zip(port.turns) {
            let poses = stand(prop, None, port.outlook.planet, turn);
            prop.model.draw(&poses, &camera, prop.skin, None, commands);
        }
    }

    fn ground(&self, port: &Port, layer: usize, commands: &mut Vec<Command>) {
        let camera = Camera::around(GROUND_TARGET, [0; 2], CAMERA_DISTANCE);
        let Set { station, planet } = &self.ground;
        commands.extend(reset());
        commands.extend(aim(&camera));
        commands.extend(look_through(&lens(&SKY_LENS, layer)));

        for (prop, turn) in planet.iter().zip(port.turns) {
            let mut position = port.outlook.planet;
            position[1] += SKY_HEIGHT;
            let pose = Pose {
                scale: [BACKDROP_SIZE; 3],
                angles: [0, turn, 0],
                position: [0, 1, 2].map(|axis| camera.eye[axis] + position[axis]),
            };
            place(prop, pose, &camera, commands);
        }

        commands.extend(look_through(&lens(&TOWN_LENS, layer)));
        for prop in [station, &self.base] {
            let mut poses = stand(prop, None, port.outlook.station, 0);
            if let Some(root) = poses.first_mut() {
                root.angles[0] = GROUND_TILT;
            }
            prop.model.draw(&poses, &camera, prop.skin, None, commands);
        }
    }
}

/// Draws a space port.
#[derive(Debug)]
pub struct PortView {
    panel: Backdrop,
    gauges: Backdrop,
    signs: SpriteSheet,
    cast: Option<Cast>,
    /// The geometry engine with the polygons of each screen.
    prepared: [Geometry; 2],
    /// Whether each screen shows the ground.
    is_ground: [bool; 2],
}

impl PortView {
    /// Loads the pictures that every space port needs.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const SIGNS: &str = "/data/Cg/obd/U000OBJ.obd";

        Ok(Self {
            panel: load(data, "U000BG1")?,
            gauges: load(data, "U000BG2")?,
            signs: SpriteSheet::parse(data.file(SIGNS)?)
                .ok_or_else(|| ViewError::Format(SIGNS.to_owned()))?,
            cast: None,
            prepared: <[Geometry; 2]>::default(),
            is_ground: [false; 2],
        })
    }

    /// Prepares a screen for drawing, and returns what is not in three dimensions.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        port: &Port,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        let commands = self.commands(data, game, port, layer)?;
        if let Some(cast) = &mut self.cast {
            for command in &commands {
                cast.engine.run(command);
            }
            let clock = game.world.clock.wrapping_sub(1);
            cast.glimmer.show(&mut cast.memories[0], Some(clock));
            self.is_ground[layer] = port.is_ground;
            self.prepared[layer].clone_from(&cast.engine);
        }

        Ok(self.picture(port, layer))
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        const BLACK: u16 = 0;

        let Some(cast) = &self.cast else {
            return SpaceFrame::default();
        };
        let backing = Backing {
            colour: BLACK,
            alpha: 31,
            highlights: cast.area.highlights,
            outlines: None,
            fog: None,
        };

        let memory = &cast.memories[usize::from(self.is_ground[layer])];
        draw(&self.prepared[layer], memory, &backing)
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        port: &Port,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let world = &game.world;
        let cast = match self.cast.take() {
            Some(cast) if cast.area == world.area && cast.site == port.site => cast,
            _ => {
                let mut cast = Cast::load(data, world.area, port.site)?;
                // The light at the start of a picture depends on the end of the one before.
                if port.passes > 1 {
                    for command in cast.commands(world, port, 1 - layer) {
                        cast.engine.run(&command);
                    }
                }
                cast
            }
        };

        Ok(self.cast.insert(cast).commands(world, port, layer))
    }

    fn picture(&self, port: &Port, layer: usize) -> Picture {
        let fade = Fade(port.whiteness);
        let mut gauges = self.gauges(port);
        let mut picture = Picture {
            scene_fade: fade,
            ..Picture::default()
        };

        if layer != UPPER {
            gauges.scroll[1] = LOWER_ROW * 8;
            picture.planes.push((self.labels(port), fade));
            picture.object_tiles.clone_from(&self.signs.tiles);
            picture.objects = self.signs(port);
            picture.object_palette.load(0, &self.signs.palette);
        }
        picture.planes.push((gauges, Fade::default()));

        let palette = &mut picture.plane_palette;
        palette.load(GAUGE_BANK, &self.gauges.palette);
        palette.load(PANEL_BANK, &self.panel.palette);
        picture
    }

    /// Writes what the player should know about the place, and how much money there is.
    fn gauges(&self, port: &Port) -> Plane {
        const FRAMES: [i32; 2] = [0xe, 0xf];
        const PEOPLE: [i32; 2] = [0x20, 0x21];
        const NATIONS: i32 = 0x10;
        const NAMES: i32 = 0x2a;
        const DIGITS: i32 = 1;
        const HUNDRED: i32 = 100;

        let mut plane = self.gauges.plane(GAUGE_PRIORITY, GAUGE_BANK);
        let mut show =
            |animation: i32, at: [i32; 2]| paint(&self.gauges, &mut plane, animation, 0, at);

        show(FRAMES[usize::from(port.is_major)], [0, 0]);
        show(NAMES + port.place, [0, 0]);
        show(NATIONS + port.nation, [0, 0]);
        show(PEOPLE[usize::from(port.population == 0)], [0, LOWER_ROW]);
        if port.population != 0 {
            number(&mut show, port.population * HUNDRED, 7, DIGITS, [6, 0x2f]);
        }
        number(&mut show, port.credits, 8, DIGITS, [5, 0x34]);

        plane
    }

    /// Writes the choices on the panel.
    fn labels(&self, port: &Port) -> Plane {
        const EMPTY: i32 = 0x41;
        const LEFT: i32 = 0x12;
        const TOP: i32 = 2;
        const HEIGHT: i32 = 3;

        let mut plane = self.panel.plane(PANEL_PRIORITY, PANEL_BANK);
        plane.scroll[0] = port.panel;

        for ((offer, Button { face, age }), row) in port.labels.into_iter().zip(0..) {
            let label = offer.map_or(EMPTY, |offer| label(offer, port));
            let animation = match face {
                Face::Off => EMPTY,
                Face::Ready => label,
                Face::Pressed => label + 1,
            };
            let at = [LEFT, TOP + row * HEIGHT];
            paint(&self.panel, &mut plane, animation, age, at);
        }

        plane
    }

    /// Returns the buttons of the menu, and the one to depart.
    fn signs(&self, port: &Port) -> Vec<Object> {
        const DEPART: usize = 0x12;
        const IS_SAVING: usize = 0x22;
        /// Passes from one picture of a screen to the next.
        const PERIOD: u32 = 2;

        let look = match port.depart.face {
            Face::Ready => 0,
            Face::Pressed => 1,
            Face::Off => 2,
        };
        let mut signs: Vec<_> = self
            .signs
            .objects(DEPART + look, port.depart.age, [0, 0])
            .collect();

        for entry in &port.entries {
            let Some(animation) = entry.offer.and_then(button) else {
                continue;
            };
            let (animation, age) = match entry.pressed {
                Some(age) => (animation + 1, age),
                None => (animation, 0),
            };
            signs.extend(self.signs.objects(animation, age, entry.position));
        }
        if let Some((x, passes)) = port.sign() {
            signs.extend(self.signs.objects(IS_SAVING, passes / PERIOD, [x, 0]));
        }

        signs
    }
}

/// Moves a lens to the part of the picture that a screen shows.
fn lens(lens: &Lens, layer: usize) -> Lens {
    let shift = if layer == UPPER { 0 } else { LOWER_SHIFT };
    Lens {
        shift: lens.shift + shift,
        ..*lens
    }
}

/// Draws a model whose root has a pose of its own.
fn place(prop: &Prop, pose: Pose, camera: &Camera, commands: &mut Vec<Command>) {
    let mut poses = prop.model.rest.clone();
    if let Some(root) = poses.first_mut() {
        *root = pose;
    }
    prop.model.draw(&poses, camera, prop.skin, None, commands);
}

/// Returns the number of a button on the menu.
const fn button(offer: Offer) -> Option<usize> {
    Some(match offer {
        Offer::Cta => 5,
        Offer::Shipyard => 7,
        Offer::Remodeling => 9,
        Offer::System => 0xb,
        Offer::BattleSim => 0xd,
        Offer::Elevator => 0xf,
        _ => return None,
    })
}

/// Returns the number of a label on the panel.
fn label(offer: Offer, port: &Port) -> i32 {
    match offer {
        Offer::EditCrew => 27,
        Offer::EditFleet => 29,
        Offer::Help => 31,
        Offer::Status => 33,
        Offer::Ranking => 35,
        Offer::Save => 45,
        Offer::Load => 47,
        Offer::Config => 49,
        Offer::Tavern => 25,
        Offer::ShipCompany => 67,
        Offer::FightersCompany => 137,
        Offer::ModuleCompany => 197,
        Offer::Special(number) => 0x100 + 2 * i32::from(number),
        Offer::Back => match port.back_from() {
            Some(Panel::Cta) => 37,
            Some(Panel::System) => 51,
            None => 23,
        },
        _ => 0x41,
    }
}
