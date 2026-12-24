use std::collections::BTreeMap;

use perihelion_game::{
    Area, Battle, Battlefield, GameData, HULL_COUNT, Hull, Light, Viewpoint, World,
};
use perihelion_graphics::{
    Backing, Camera, Command, Finish, Geometry, Lens, MotionSet, Pose, SpaceFrame, TextureMemory,
    draw,
};

use crate::{
    Moment, ViewError,
    crowd::{CrowdCast, fog, texture},
    effects::EffectView,
    glimmer::Glimmer,
    monitor::Monitor,
    props::{
        BACKDROP_SIZE, Prop, Shelf, aim, drift, fitting_size, load_prop, look_through, near_dust,
        parse, reset, shine, stand, sweep, sweep_alarm,
    },
    sky::{LENS, UPPER, WHOLE_SCREEN},
    voyage::COCKPIT_LENS,
};

/// The first row of the enemy's ships.
const FIRST_ENEMY: usize = 5;

const FAR_LENS: Lens = Lens { shift: 0, ..LENS };
const SHIP_LENS: Lens = Lens {
    angle: [0x165, 0xff0],
    ..FAR_LENS
};
const EVENT_LENS: Lens = Lens {
    angle: [0x2c7, 0xfc2],
    ..FAR_LENS
};
const WINDOW_LENS: Lens = Lens {
    range: [0x1000, 0x12_c000],
    ..FAR_LENS
};
const TARGET_LENS: Lens = Lens {
    angle: [0xa49, 0xc42],
    range: [0x10, 0x1000],
    scale: 0xa000,
    aspect: 0x2000,
    shift: 0,
};

/// The part of the upper screen that shows the target.
const TARGET_VIEWPORT: [u8; 4] = [0xb8, 0x8f, 0xf8, 0xaf];

/// Colours of the lines around ships: none, the target by how full the enemy's gauge is, and
/// the player's ships while they dodge.
const OUTLINES: [u16; 8] = [0, 0x3e0, 0x3ff, 0x1f, 0x7720, 0x1f, 0x1f, 0x1f];
/// Groups that have the same colour.
const GROUPS: usize = 8;
const DODGING: usize = 4;

/// The models of a battle.
#[derive(Debug)]
pub struct BattleCast {
    area: Area,
    cockpit_number: i32,
    /// What each of the ships has looked like when it was loaded.
    hulls: [Option<Hull>; HULL_COUNT],
    ships: [Option<Prop>; HULL_COUNT],
    backdrops: Vec<Prop>,
    cockpit: Prop,
    monitor: Prop,
    effects: EffectView,
    /// Number of the texture that the effects have, unless there is a melee.
    effect_texture: i32,
    crowd: CrowdCast,
    memory: TextureMemory,
    ship_glimmers: [Option<Glimmer>; HULL_COUNT],
    cockpit_glimmer: Glimmer,
    effect_glimmer: Glimmer,
    engine: Geometry,
    /// Whether there is fog, which only melees have.
    has_fog: bool,
    /// The geometry engine with the polygons of each screen.
    prepared: [Geometry; 2],
}

impl BattleCast {
    /// Loads the models of a battle.
    pub fn load(data: &GameData, area: Area, field: &Battlefield) -> Result<Self, ViewError> {
        const EFFECTS: [&str; 5] = ["E000", "E001", "E002", "E003", "E004"];
        const CREWS: &str = "H000";

        let mut memory = TextureMemory::default();
        let mut shelf = Shelf {
            texels: 0,
            palette: 0,
            is_reversed: false,
        };
        let mut skins = BTreeMap::new();
        let mut get =
            |name: &str| load_prop(data, name, false, &mut memory, &mut shelf, &mut skins);

        let cockpit = get(&format!("C{:03}", field.cockpit))?;
        let monitor = get(&format!("M{:03}", field.cockpit))?;
        let room = get(CREWS)?;
        let backdrops = area
            .backdrops
            .iter()
            .map(|id| get(&format!("P{id:03}")))
            .collect::<Result<_, _>>()?;
        let sets = EFFECTS
            .iter()
            .map(|name| get(name))
            .collect::<Result<Vec<_>, _>>()?;
        let sets_texture = sets.first().map_or(0, |prop| prop.model.skin as i32);
        let effects = EffectView {
            skin: sets.first().map(|prop| prop.skin).unwrap_or_default(),
            sets: sets.into_iter().map(|prop| Some(prop.model)).collect(),
        };

        let mut ships = [const { None }; HULL_COUNT];
        for (ship, hull) in ships.iter_mut().zip(&field.hulls) {
            if let Some(hull) = hull {
                *ship = Some(load_ship(data, hull, &mut memory, &mut shelf)?);
            }
        }

        Ok(Self {
            area,
            cockpit_number: field.cockpit,
            hulls: field.hulls,
            backdrops,
            ship_glimmers: std::array::from_fn(|row| {
                let ship = ships[row].as_ref()?;
                Some(Glimmer::ship(&memory, ship.skin))
            }),
            cockpit_glimmer: Glimmer::cockpit(&memory, cockpit.skin),
            effect_glimmer: Glimmer::effects(&memory, effects.skin),
            ships,
            cockpit,
            monitor,
            effect_texture: sets_texture,
            crowd: CrowdCast::new(&memory, room),
            effects,
            memory,
            has_fog: false,
            engine: Geometry::default(),
            prepared: <[Geometry; 2]>::default(),
        })
    }

    /// Tells whether these are the models of a battle, apart from how its ships look.
    pub fn is_for(&self, area: Area, field: &Battlefield) -> bool {
        let ships = |hulls: &[Option<Hull>; HULL_COUNT]| hulls.map(|hull| hull.map(|it| it.ship));

        self.area == area
            && self.cockpit_number == field.cockpit
            && ships(&self.hulls) == ships(&field.hulls)
    }

    /// Loads the ships again that have changed their look.
    pub fn refit(&mut self, data: &GameData, field: &Battlefield) -> Result<(), ViewError> {
        for (row, hull) in field.hulls.iter().enumerate() {
            let (Some(ship), Some(old), Some(hull)) = (&mut self.ships[row], self.hulls[row], hull)
            else {
                continue;
            };
            if (old.look, old.moves) == (hull.look, hull.moves) {
                continue;
            }

            let mut shelf = Shelf {
                texels: ship.skin.texels(),
                palette: ship.skin.colours(),
                is_reversed: false,
            };
            *ship = load_ship(data, hull, &mut self.memory, &mut shelf)?;
            self.ship_glimmers[row] = Some(Glimmer::ship(&self.memory, ship.skin));
            self.hulls[row] = Some(*hull);
        }

        Ok(())
    }

    /// Loads what only a melee needs, or what it has taken the place of.
    pub fn change_place(&mut self, data: &GameData, battle: &Battle) -> Result<(), ViewError> {
        let skin = self.effects.skin;
        if battle.shows_melee() {
            let uniform = battle.board.crews[1].uniform;
            return self.crowd.dress(data, uniform, skin, &mut self.memory);
        }

        if self.crowd.dismiss() {
            texture(data, self.effect_texture)?.load(
                &mut self.memory,
                skin.texels(),
                skin.colours(),
            );
        }
        Ok(())
    }

    /// Returns the commands that draw a screen.
    pub fn commands(&self, world: &World, battle: &Battle, layer: usize) -> Vec<Command> {
        if layer != UPPER {
            return self.lower(world, battle);
        }

        if battle.shows_melee() {
            self.crowd.commands(battle)
        } else {
            self.upper(world, battle)
        }
    }

    /// Keeps what the commands of a screen draw, and changes the colours that glimmer.
    pub fn prepare(&mut self, commands: &[Command], clock: u32, battle: &Battle, layer: usize) {
        let is_melee = battle.shows_melee();
        for command in commands {
            self.engine.run(command);
        }
        self.prepared[layer].clone_from(&self.engine);

        self.has_fog = is_melee;

        let ago = |steps: u32| clock.checked_sub(steps);
        for glimmer in self.ship_glimmers.iter().flatten() {
            glimmer.show(&mut self.memory, ago(1 + u32::from(layer == UPPER)));
        }
        self.cockpit_glimmer
            .show(&mut self.memory, battle.battlefield.lit_at);
        if is_melee {
            self.crowd.glimmer(&mut self.memory, ago(1));
        } else {
            self.effect_glimmer.show(&mut self.memory, ago(1));
        }
    }

    /// Puts a picture on the monitor in the cockpit.
    pub fn show_monitor(&mut self, picture: &[u16]) {
        Monitor::show(picture, self.monitor.skin, &mut self.memory);
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        const BLACK: u16 = 0;

        let backing = Backing {
            colour: BLACK,
            alpha: 31,
            highlights: self.area.highlights,
            outlines: Some(OUTLINES),
            fog: self.has_fog.then(fog),
        };
        draw(&self.prepared[layer], &self.memory, &backing)
    }

    /// Lights what is outside.
    fn light_space(&self) -> impl Iterator<Item = Command> {
        shine(0, self.area.light)
            .into_iter()
            .chain(shine(1, self.area.port_light))
    }

    fn backdrops(&self, camera: &Camera, pictures: u32, clock: u32, commands: &mut Vec<Command>) {
        for (index, prop) in self.backdrops.iter().enumerate() {
            let mut poses = prop.model.rest.clone();
            if let Some(root) = poses.first_mut() {
                let speed = self.area.speeds[index];
                *root = Pose {
                    scale: [BACKDROP_SIZE; 3],
                    angles: drift(index, speed, pictures.cast_signed(), clock),
                    position: camera.eye,
                };
            }
            prop.model.draw(&poses, camera, prop.skin, None, commands);
        }
    }

    /// Draws everything that is loose in space.
    fn debris(
        &self,
        world: &World,
        field: &Battlefield,
        view: Viewpoint,
        commands: &mut Vec<Command>,
    ) {
        let camera = around(view);
        if let Some(Some(specks)) = self.effects.sets.first() {
            let dust = near_dust(&world.dust, view.target);
            specks.strew(dust, &camera, self.effects.skin, commands);
        }
        self.effects
            .draw(&field.effects, &camera, Moment::Now, commands);
    }

    fn upper(&self, world: &World, battle: &Battle) -> Vec<Command> {
        let field = &*battle.battlefield;
        // The original counts this picture after it has drawn it.
        let clock = world.clock.wrapping_sub(1);
        let camera = around(field.view);
        let mut commands = Vec::new();
        if !battle.began_in_melee() {
            commands.extend(aim(&camera));
        }
        commands.push(Command::Viewport(WHOLE_SCREEN));
        commands.extend(look_through(&FAR_LENS));
        commands.extend(self.light_space());
        commands.extend(reset());
        self.backdrops(&camera, field.pictures, clock, &mut commands);

        commands.extend(look_through(if field.shows_event() {
            &EVENT_LENS
        } else {
            &SHIP_LENS
        }));
        self.fleet(field, &camera, &mut commands);
        self.debris(world, field, field.view, &mut commands);

        if !field.follows_enemy() && !field.shows_event() {
            self.target(field, &mut commands);
        }
        commands
    }

    /// Draws the fleet that the camera follows.
    fn fleet(&self, field: &Battlefield, camera: &Camera, commands: &mut Vec<Command>) {
        for (row, (hull, prop)) in field.hulls.iter().zip(&self.ships).enumerate() {
            let is_enemy = row >= FIRST_ENEMY;
            let (Some(hull), Some(prop)) = (hull, prop) else {
                continue;
            };
            if is_enemy != field.follows_enemy() {
                continue;
            }

            let is_target = row == field.target && !field.shows_event();
            let group = if is_enemy && is_target {
                Some(threat_group(field) + row - FIRST_ENEMY)
            } else if !is_enemy && field.dodges {
                Some(DODGING * GROUPS + row)
            } else {
                None
            };
            let poses = stand(prop, Some((0, hull.age)), hull.position, hull.angle);
            prop.model
                .draw(&poses, camera, prop.skin, group.map(finish), commands);
        }
    }

    /// Draws the target in the corner of the screen.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the original drops the fraction"
    )]
    fn target(&self, field: &Battlefield, commands: &mut Vec<Command>) {
        const SCALE: f32 = 0.03;

        let camera = Camera::around([0; 3], [0; 2], 0x100);
        commands.extend(aim(&camera));
        commands.push(Command::Viewport(TARGET_VIEWPORT));
        commands.extend(look_through(&TARGET_LENS));

        if let (Some(hull), Some(prop)) = (field.hulls[field.target], &self.ships[field.target]) {
            let mut poses = prop.model.rest.clone();
            if let Some(motions) = prop.motions.as_ref().filter(|_| hull.age > 0) {
                motions.apply(0, hull.age, &mut poses);
            }
            if let Some(root) = poses.first_mut() {
                *root = Pose {
                    scale: [(SCALE * fitting_size(hull.length)) as i32; 3],
                    angles: [0, hull.angle, 0],
                    position: hull.position,
                };
            }
            let finish = finish(threat_group(field));
            prop.model
                .draw(&poses, &camera, prop.skin, Some(finish), commands);
        }

        commands.push(Command::Viewport(WHOLE_SCREEN));
    }

    fn lower(&self, world: &World, battle: &Battle) -> Vec<Command> {
        let field = &*battle.battlefield;
        let clock = world.clock;
        let camera = around(field.seat);
        let [lamp, alarm] = self.area.cockpit_lights;
        let is_alarmed = battle.is_boarding() || field.shock != 0;
        let alarm = if !is_alarmed {
            Light { colour: 0, ..alarm }
        } else {
            sweep_alarm(alarm, clock)
        };

        let mut commands = Vec::new();
        if !battle.began_in_melee() && !field.shows_event() {
            commands.extend(aim(&around(field.view)));
        }
        commands.push(Command::Viewport(WHOLE_SCREEN));
        commands.extend(reset());
        commands.extend(look_through(&COCKPIT_LENS));
        commands.extend(aim(&camera));
        commands.extend(shine(0, sweep(lamp, clock)));
        commands.extend(shine(1, alarm));
        for prop in [&self.cockpit, &self.monitor] {
            let poses = stand(prop, None, [0, 0, field.seat.distance], 0);
            prop.model
                .draw(&poses, &camera, prop.skin, None, &mut commands);
        }

        commands.extend(look_through(&WINDOW_LENS));
        commands.extend(self.light_space());
        let view = window(field);
        commands.extend(aim(&around(view)));
        self.backdrops(&around(view), field.pictures, clock, &mut commands);
        if !battle.shows_melee() {
            self.debris(world, field, view, &mut commands);
        }

        commands
    }
}

/// Loads a ship, whose texture nothing else shares, since its colours glimmer.
fn load_ship(
    data: &GameData,
    hull: &Hull,
    memory: &mut TextureMemory,
    shelf: &mut Shelf,
) -> Result<Prop, ViewError> {
    let look = hull.look;
    let whole = format!("S{:03}", hull.ship);
    let base = format!("{whole}{}", if look.is_broken { "BR" } else { "" });
    let name = format!("{base}{}", if look.is_simple { "LOW" } else { "" });
    let has_model = |name: &&String| data.file(&format!("/data/Cg/Model/{name}.mdl")).is_ok();
    let name = [&name, &base, &whole]
        .into_iter()
        .find(has_model)
        .unwrap_or(&whole);
    let mut prop = load_prop(data, name, false, memory, shelf, &mut BTreeMap::new())?;

    let motions = format!("/data/Cg/Motion/{base}.mot");
    if hull.moves && data.file(&motions).is_ok() {
        prop.motions = Some(parse(data, motions, MotionSet::parse)?);
    }
    Ok(prop)
}

/// Returns the camera for a view.
pub fn around(view: Viewpoint) -> Camera {
    Camera::around(view.target, view.angles, view.distance)
}

/// Returns where the player looks to through the window of the cockpit.
fn window(field: &Battlefield) -> Viewpoint {
    const HALF_TURN: u16 = 0x7fff;
    const DISTANCE: i32 = 0x1000;

    let [pitch, yaw] = field.seat.angles;
    let view = Viewpoint {
        target: field.window,
        angles: [pitch, yaw.wrapping_add(HALF_TURN)],
        distance: DISTANCE,
    };
    // The window is where the player is, and not what they look at.
    let eye = view.eye();
    Viewpoint {
        target: [0, 1, 2].map(|axis| 2 * field.window[axis] - eye[axis]),
        ..view
    }
}

/// Returns the first group for the target, which decides the colour of its outline.
fn threat_group(field: &Battlefield) -> usize {
    (usize::from(field.threat) + 1) * GROUPS
}

const fn finish(group: usize) -> Finish {
    Finish {
        alpha: None,
        group: group as u8,
        has_fog: false,
    }
}
