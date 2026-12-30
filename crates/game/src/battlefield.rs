//! What a battle looks and sounds like. The rules do not depend on any of it.

use perihelion_fixed::sine_cosine;
use perihelion_script::{CutsceneFiles, ScriptState, Table};
use serde::{Deserialize, Serialize};

use crate::{
    Buttons, Cutscene, EffectTable, Effects, GameData, Input, Viewpoint, World,
    crowd::{Crowd, CrowdCamera},
    cutscene::{CameraPose, Happening},
    effects::Burst,
    sounds::{FULL_VOLUME, crew_recording},
};

/// Ships that take part, of which the first half are the player's.
pub const HULL_COUNT: usize = 10;
const FLEET_SIZE: usize = 5;
/// Places of the player's and the enemy's fighters, which follow those of the ships.
const FIGHTERS: [usize; 2] = [HULL_COUNT, HULL_COUNT + 1];
const PLACE_COUNT: usize = HULL_COUNT + 2;
const EFFECT_LIMIT: usize = 150;

// Script variables.
const COMMAND: usize = 782;
const DODGE: i32 = 3;
const TARGET: usize = 1218;
const RAIDED: usize = 1235;
const ENEMY_GAUGE: usize = 1035;
const FIGHTER_GOALS: [usize; 2] = [1727, 1728];
const FIGHTER_STATES: [usize; 2] = [862, 863];
const HAS_BOARDERS: usize = 1540;
const SPECIAL_BRIDGE: usize = 285;
const SILENCE_ORDER: usize = 1145;

// Constant variables that hold the numbers of the columns.
const SITUATION: usize = 12;
const COORDINATE: usize = 11;
const FIGHTER_COUNT: usize = 33;
const SHIP: usize = 733;
const SHIP_SIZE: usize = 1089;
const BRIDGE: usize = 401;
const BRIDGE_TYPE: usize = 771;
const CATAPULTS: usize = 250;
const FIRST_WEAPON: usize = 103;
/// The value of this variable is the number of columns between two weapons.
const WEAPON_STRIDE: usize = 446;
const CAMERA_FILE: usize = 1136;
const EVENT_FILE: usize = 869;
const MODEL_LENGTH: usize = 619;
const SHORTEST_DISTANCE: usize = 622;

// The first of three columns for a point on a model.
const GUNS: usize = 627;
const ANTI_AIR_GUNS: [usize; 2] = [642, 645];
const HIT_POINT: usize = 657;
const OTHER_HIT_POINT: usize = 660;
const THRUSTER: usize = 674;
const CATAPULT_POINTS: [usize; 2] = [681, 684];

const FORWARD_FLAME: usize = 673;
const REVERSE_FLAME: usize = 677;
const SHOT_EFFECT: usize = 694;
const SHOT_SOUND: usize = 696;
const DAMAGE_EFFECT: usize = 695;
const DAMAGE_SOUND: usize = 697;
const GRAZE_EFFECT: usize = 727;
const GRAZE_SOUND: usize = 724;

/// How far apart the ships of a fleet are, from its middle.
const LANES: [i32; FLEET_SIZE] = [0, -10_000, 10_000, -20_000, 20_000];
/// Directions in which the enemy's ships and effects face.
const ENEMY_ANGLE: u16 = 0x7fff;
const BACK: u16 = 0x8000;

const NEAR: i32 = 0x1000;
const FIRST_DISTANCE: i32 = 0x2_8000;
const SEAT: [i32; 3] = [-150, -156, 1352];
const SEAT_ANGLES: [u16; 2] = [1650, 3090];
const SEAT_DISTANCE: i32 = 2048;

/// How a ship looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    /// Whether it is damaged.
    pub is_broken: bool,
    /// Whether it has fewer details.
    pub is_simple: bool,
}

/// A ship on the battlefield.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hull {
    /// Row of the ship in the table of ships.
    pub ship: i32,
    /// How it looks.
    pub look: Look,
    /// Whether it uses its motion, if it has one.
    pub moves: bool,
    /// Steps of its motion that have passed.
    pub age: u32,
    /// Its length, on which its size in the small view depends.
    pub length: i32,
    /// Position in space.
    pub position: [i32; 3],
    /// The direction in which it faces, of which 65,536 make a turn.
    pub angle: u16,
}

/// How far the battle has given way to a melee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Phase {
    /// Not at all.
    Battle,
    /// The battle still shows, but nobody controls it.
    Farewell,
    /// The battle does not show.
    Melee,
}

/// A pass of the main loop for the battlefield.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Moment {
    /// Pictures that the upper screen has shown before.
    pub clock: u32,
    /// Whether this pass is for the lower screen.
    pub is_lower: bool,
    pub phase: Phase,
    /// The phase that the picture of this pass shows.
    pub shown: Phase,
}

/// The battlefield, with everything that is seen on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Battlefield {
    /// Number of the cockpit.
    pub cockpit: i32,
    /// The ships, by their row in the table of parties.
    pub hulls: [Option<Hull>; HULL_COUNT],
    /// Row of the ship that the camera follows.
    pub focus: usize,
    /// How the camera outside sees the scene.
    pub view: Viewpoint,
    /// Where the camera in the cockpit is.
    pub seat: Viewpoint,
    /// Where the window of the cockpit is.
    pub window: [i32; 3],
    /// Shots, explosions, and numbers.
    pub effects: Effects,
    /// Moment for which the lamps in the cockpit have been lit. A melee stops them.
    pub lit_at: Option<u32>,
    /// How much a hit still shakes the cockpit.
    pub shock: i32,
    /// Times that the space around the battle has been drawn.
    pub pictures: u32,
    /// Whether the player's ships dodge, which marks them.
    pub dodges: bool,
    /// Row of the ship that the player attacks.
    pub target: usize,
    /// How full the gauge of the enemy is, from 0 to 2.
    pub threat: u8,

    /// How far each ship has come, and then the fighters of both sides.
    places: [f32; PLACE_COUNT],
    speeds: [f32; PLACE_COUNT],
    /// How deep in the scene each ship was, and how far it has moved since.
    depths: [i32; HULL_COUNT],
    shifts: [i32; HULL_COUNT],
    /// Steps for which each ship has moved, below zero if that was backwards.
    thrusts: [i32; HULL_COUNT],
    /// Passes in which thrusters are silent, since the camera has moved.
    hush: i32,

    /// Where the camera outside is about to be, and how it is turned.
    pub position: [i32; 3],
    angles: [u16; 2],
    /// Where it goes, once that is known.
    goal: Option<[i32; 3]>,
    /// Where it turns to.
    aims: [i32; 2],
    /// Distance from the ship that it follows, and the one that the player wants.
    distances: [i32; 2],
    /// How much the cockpit trembles from flying, and from hits.
    trembles: [f32; 2],
    is_raided: bool,
    keeps_away: bool,

    /// The people who fight, from the moment that a melee starts.
    crowd: Option<Crowd>,
    crowd_camera: CrowdCamera,

    /// The event that shows, and the ship that the camera followed before.
    event: Option<Cutscene>,
    last_focus: usize,
}

impl Battlefield {
    /// Sets up the battlefield for the ships in the table of parties.
    pub(crate) fn open(data: &GameData, world: &World, script: &ScriptState) -> Self {
        const SPECIAL_COCKPIT: i32 = 40;
        const AIMS: [i32; 2] = [0xc80, 0xa70f];

        let party = |column: usize| world.cell(data, Table::Party, 0, column);
        let size = world.cell(data, Table::Ship, party(SHIP), SHIP_SIZE);
        let bridge = world.cell(data, Table::Module, party(BRIDGE), BRIDGE_TYPE);
        let cockpit = if value(script, SPECIAL_BRIDGE) == 1 {
            SPECIAL_COCKPIT
        } else {
            3 * (bridge + 1) - (size >> 1)
        };

        let whole = Look {
            is_broken: false,
            is_simple: false,
        };
        let CameraPose { position, angles } = CameraPose::default();
        Self {
            cockpit,
            hulls: std::array::from_fn(|row| {
                is_present(data, world, row).then(|| Hull::load(data, world, row, whole))
            }),
            focus: 0,
            view: Viewpoint {
                target: position,
                angles,
                distance: NEAR,
            },
            seat: Viewpoint {
                target: SEAT,
                angles: SEAT_ANGLES,
                distance: SEAT_DISTANCE,
            },
            window: [0; 3],
            effects: Effects::with_room(EFFECT_LIMIT),
            lit_at: None,
            shock: 0,
            pictures: 0,
            dodges: false,
            target: FLEET_SIZE,
            threat: 0,
            places: [0.0; PLACE_COUNT],
            speeds: [0.0; PLACE_COUNT],
            depths: [0; HULL_COUNT],
            shifts: [0; HULL_COUNT],
            thrusts: [0; HULL_COUNT],
            hush: 0,
            position,
            angles,
            goal: None,
            aims: AIMS,
            distances: [FIRST_DISTANCE; 2],
            trembles: [0.0; 2],
            is_raided: false,
            keeps_away: false,
            crowd: None,
            crowd_camera: CrowdCamera::new(),
            event: None,
            last_focus: 0,
        }
    }

    /// Returns how far each ship has come, and then the fighters of both sides.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the fraction does not matter"
    )]
    pub fn places(&self) -> [i32; PLACE_COUNT] {
        self.places.map(|place| place as i32)
    }

    /// Tells whether the camera shows an event.
    pub const fn shows_event(&self) -> bool {
        self.event.is_some()
    }

    /// Tells whether the camera follows one of the enemy's ships.
    pub const fn follows_enemy(&self) -> bool {
        self.focus >= FLEET_SIZE
    }

    /// Lets the thrusters keep silent for a while, since the player looks at something else.
    pub(crate) const fn look_away(&mut self) {
        const HUSH: i32 = 0x21;

        self.hush = HUSH;
    }

    /// Returns how a melee is seen.
    pub const fn melee_view(&self) -> Viewpoint {
        self.crowd_camera.view
    }

    /// Follows someone else in a melee.
    pub(crate) const fn look_on(&mut self) {
        self.crowd_camera.look_on();
    }

    /// Lines up the crews for a melee.
    pub(crate) fn gather(&mut self, world: &mut World) {
        self.crowd = Some(Crowd::gather(&mut world.dice));
        self.crowd_camera.reset();
    }

    /// Starts a melee, with a number of people on each side.
    pub(crate) const fn begin_melee(&mut self, counts: [i32; 2]) {
        if let Some(crowd) = &mut self.crowd {
            crowd.count(counts);
        }
    }

    /// Goes back to the battle.
    pub(crate) fn end_melee(&mut self) {
        self.crowd = None;
    }

    /// Lets the crews go on for a step. Without commands, they do the same as before.
    pub(crate) fn brawl(
        &mut self,
        data: &GameData,
        world: &mut World,
        counts: [i32; 2],
        commands: Option<[i32; 2]>,
    ) {
        let Some(crowd) = &mut self.crowd else {
            return;
        };

        if let Some(commands) = commands {
            crowd.command(commands);
        }
        crowd.step(&data.melee_effects, &mut self.effects, world, counts);
    }

    /// Ends all effects at once.
    pub(crate) fn clear(&mut self) {
        self.effects.clear();
        self.depths = [0; HULL_COUNT];
        self.shifts = [0; HULL_COUNT];
    }

    /// Shows what the script has asked for in this step.
    pub(crate) fn act(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &ScriptState,
        orders: &[[i32; 4]],
        clock: u32,
    ) {
        /// Steps between two looks at where the ships should be.
        const INTERVAL: u32 = 10;
        const EVERY_EFFECT: i32 = -1;

        if value(script, SILENCE_ORDER) == 2 {
            world.sounds.stop_effect(EVERY_EFFECT, 0);
        }
        if clock.is_multiple_of(INTERVAL) || self.shows_event() {
            self.set_speeds(data, world, script);
        }

        let mut last_actor = 0;
        for order in orders {
            self.carry_out(data, world, script, *order, last_actor, clock);
            last_actor = usize::try_from(order[1]).unwrap_or_default();
        }
        if !self.shows_event() && value(script, HAS_BOARDERS) == 0 {
            self.fire_thrusters(data, world);
        }

        self.shock = (self.shock - 1).clamp(0, 100);
        self.film(data, world, script);
        self.effects.step_by(
            effect_table(data, self.crowd.as_ref()),
            &mut world.dice,
            &self.shifts,
        );
    }

    /// Moves everything after the player has had a say, and prepares the next picture.
    pub(crate) fn follow(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &ScriptState,
        input: Input,
        watches_enemy: bool,
        moment: Moment,
    ) {
        const PITCHES: [i32; 2] = [0x4b0, 5200];
        const YAWS: [i32; 2] = [40_767, 44_767];

        for (aim, [low, high]) in self.aims.iter_mut().zip([PITCHES, YAWS]) {
            *aim = (*aim).clamp(low, high);
        }

        if moment.phase == Phase::Battle {
            self.choose_focus(data, world, script, watches_enemy);
            if !moment.is_lower {
                self.fly_fighters(data, world, script, moment.clock);
                self.sample();
                self.sway(moment.clock);
                for (place, speed) in self.places.iter_mut().zip(self.speeds) {
                    *place += speed;
                }
            }
        }
        if let Some(crowd) = self.crowd.as_ref().filter(|_| moment.phase == Phase::Melee) {
            self.crowd_camera.step(crowd, input.held);
        } else if !self.shows_event() {
            self.move_camera(data, world, input);
        }

        let shows_space = moment.is_lower || moment.shown != Phase::Melee;
        self.pictures += u32::from(shows_space);
        if !moment.is_lower && shows_space {
            self.arrange(script);
            self.lit_at = Some(moment.clock);
        }
        if let Some(flagship) = self.hulls[0] {
            let ship = world.cell(data, Table::Party, 0, SHIP);
            let point = point(data, world, ship, OTHER_HIT_POINT);
            self.window = sum(flagship.position, point);
        }
    }

    /// Finds out how fast everyone has to be to arrive where the script has them.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the original calculates like this"
    )]
    fn set_speeds(&mut self, data: &GameData, world: &World, script: &ScriptState) {
        const STEPS: f32 = 10.0;

        for index in 0..PLACE_COUNT {
            let coordinate = match index.checked_sub(HULL_COUNT) {
                None => world.cell(data, Table::Party, index as i32, COORDINATE),
                Some(side) => value(script, FIGHTER_GOALS[side]),
            };
            let goal = (coordinate * 100 + 16_000) as f32;
            self.speeds[index] = (goal - self.places[index]) / STEPS;
        }
    }

    /// Carries out one order of the script.
    fn carry_out(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &ScriptState,
        [order, actor, first, second]: [i32; 4],
        last_actor: usize,
        clock: u32,
    ) {
        const EVENT: i32 = 0;
        const SHOT: i32 = 1;
        const HIT: i32 = 2;
        const DAMAGE: i32 = 3;
        const BREAK: i32 = 4;
        const LAUNCH: i32 = 5;
        const RETURN: i32 = 6;
        const ANTI_AIR: i32 = 7;
        const FIGHTER_DAMAGE: i32 = 9;
        const REPAIR: i32 = 11;
        const LAUNCH_EFFECTS: usize = 0x5a;
        const RETURN_EFFECTS: usize = 0x5e;
        const BLUE: u16 = 0x7c00;
        const RED: u16 = 0x1f;
        const VIOLET: u16 = 0x6b40;

        if order == EVENT {
            self.change_event(data, world, script, [actor, first, second]);
            return;
        }

        let Some(row) = usize::try_from(actor).ok().filter(|row| *row < HULL_COUNT) else {
            return;
        };
        let ship = world.cell(data, Table::Party, actor, SHIP);
        let mut count = |effect: usize, colour: u16, has_sign: bool| {
            self.count(data, world, [row, effect], first, colour, has_sign);
        };

        match order {
            SHOT => {
                let slot = usize::try_from(first).unwrap_or_default();
                self.shoot(data, world, row, slot, GUNS + slot * 3);
            }
            ANTI_AIR => {
                let slot = usize::try_from(first).unwrap_or_default();
                let guns = ANTI_AIR_GUNS[(clock & 1) as usize];
                self.shoot(data, world, row, slot, guns);
            }
            HIT => {
                let grazes = second == 0;
                let effect = if grazes { GRAZE_EFFECT } else { DAMAGE_EFFECT };
                let effect = world.cell(data, Table::ModelWeapon, first, effect);
                let point = point(data, world, ship, HIT_POINT);
                self.burst(data, world, row, effect, point);
                if grazes {
                    let sound = world.cell(data, Table::ModelWeapon, first, GRAZE_SOUND);
                    self.play(world, sound, self.spot(row, point));
                }
            }
            DAMAGE => self.damage(data, world, row, first, second),
            FIGHTER_DAMAGE => self.damage_by_fighters(data, world, row, first),
            BREAK | REPAIR => {
                let judge = if order == BREAK { row } else { last_actor };
                let look = Look {
                    is_broken: order == BREAK,
                    is_simple: is_simple(data, world, judge),
                };
                let moves = order == REPAIR || !(1..FLEET_SIZE).contains(&row);
                self.hulls[row] = Some(Hull {
                    moves,
                    ..Hull::load(data, world, row, look)
                });
            }
            LAUNCH => self.use_catapults(data, world, row, LAUNCH_EFFECTS),
            RETURN => self.use_catapults(data, world, row, RETURN_EFFECTS),
            10 => count(0xd7, BLUE, false),
            15 => count(0xd3, BLUE, false),
            16 => count(0xd4, BLUE, false),
            17 => count(0xd8, BLUE, false),
            12 => count(0xd0, RED, true),
            13 => count(0xd1, RED, true),
            14 => count(0xd2, VIOLET, true),
            _ => {}
        }
    }

    /// Starts an event, or returns to the ship that the camera followed before.
    fn change_event(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &ScriptState,
        [kind, actor, variant]: [i32; 3],
    ) {
        const NO_EVENT: i32 = 0xff;

        self.clear();
        world.sounds.silence(script);
        if kind == NO_EVENT {
            if self.event.take().is_some() {
                self.focus = self.last_focus;
            }
            return;
        }

        let Some(row) = usize::try_from(actor).ok().filter(|row| *row < HULL_COUNT) else {
            return;
        };
        let ship = world.cell(data, Table::Party, actor, SHIP);
        let file = |column: usize| world.cell(data, Table::BattleEvent, kind, column);
        let files = CutsceneFiles {
            camera: Some(file(CAMERA_FILE) + ship),
            events: Some(file(EVENT_FILE) + variant),
            cast: None,
        };

        if self.event.is_none() {
            self.last_focus = self.focus;
        }
        self.event = Some(Cutscene::load_from_zero(data, files));
        self.focus = row;
    }

    /// Fires one of the weapons of a ship from a point on it.
    fn shoot(&mut self, data: &GameData, world: &mut World, row: usize, slot: usize, guns: usize) {
        let variables = data.script.variables();
        let stride = i32::from(variables[WEAPON_STRIDE].value);
        let first = i32::from(variables[FIRST_WEAPON].value);
        let column = stride * slot as i32 + first;
        let weapon = world.table(Table::Party).get(row as i32, column).into();

        let ship = world.cell(data, Table::Party, row as i32, SHIP);
        let point = point(data, world, ship, guns);
        let mirrored = if row < FLEET_SIZE {
            point
        } else {
            [-point[0], point[1], point[2]]
        };
        let effect = world.cell(data, Table::ModelWeapon, weapon, SHOT_EFFECT);
        self.burst(data, world, row, effect, mirrored);

        let sound = world.cell(data, Table::ModelWeapon, weapon, SHOT_SOUND);
        self.play(world, sound, self.spot(row, mirrored));
    }

    /// Shows how much damage a weapon has done.
    fn damage(&mut self, data: &GameData, world: &mut World, row: usize, amount: i32, weapon: i32) {
        /// Damage from here on is critical, and this much too high.
        const CRITICAL: i32 = 10_000;
        const MISS: usize = 99;
        const NORMAL_HIT: usize = 0x62;
        const CRITICAL_HIT: usize = 100;
        const CRITICAL_SOUND: i32 = 0x4b;

        let (effect, amount) = match amount {
            0 => (MISS, 0),
            CRITICAL.. => (CRITICAL_HIT, amount - CRITICAL),
            _ => (NORMAL_HIT, amount),
        };
        if effect == CRITICAL_HIT {
            world.sounds.play_effect(CRITICAL_SOUND);
        }

        let middle = self.middle(data, world, row, HIT_POINT);
        self.sign(data, world, [row, effect], middle);
        if amount == 0 {
            return;
        }

        let sound = world.cell(data, Table::ModelWeapon, weapon, DAMAGE_SOUND);
        self.play(world, sound, middle);
        self.write(data, world, row, middle, amount, None, false);
        self.shake(row, amount);
    }

    /// Shows how much damage fighters have done.
    fn damage_by_fighters(&mut self, data: &GameData, world: &mut World, row: usize, amount: i32) {
        const MISS: usize = 99;
        const NORMAL_HIT: usize = 0x62;
        const EXPLOSION: usize = 0x4d;

        let middle = self.middle(data, world, row, OTHER_HIT_POINT);
        let effect = if amount == 0 { MISS } else { NORMAL_HIT };
        self.sign(data, world, [row, effect], middle);
        if amount == 0 {
            return;
        }

        self.write(data, world, row, middle, amount, None, false);
        self.shake(row, amount);

        let ship = world.cell(data, Table::Party, row as i32, SHIP);
        let [x, _, z] = point(data, world, ship, OTHER_HIT_POINT);
        let place = sum(self.root(row), [x, 0, z]);
        self.start(data, world, Some(row), EXPLOSION, place, 0, None);
    }

    /// Shows another number, with a word above it and digits in a colour.
    fn count(
        &mut self,
        data: &GameData,
        world: &mut World,
        [row, effect]: [usize; 2],
        amount: i32,
        colour: u16,
        has_sign: bool,
    ) {
        let middle = self.middle(data, world, row, OTHER_HIT_POINT);
        self.sign(data, world, [row, effect], middle);
        if amount != 0 {
            self.write(data, world, row, middle, amount, Some(colour), has_sign);
        }
    }

    /// Returns the point halfway between the camera and a point on a ship.
    fn middle(&self, data: &GameData, world: &World, row: usize, point_id: usize) -> [i32; 3] {
        let ship = world.cell(data, Table::Party, row as i32, SHIP);
        let point = facing(row, point(data, world, ship, point_id));
        let [eye, root] = [self.view.eye(), self.root(row)];

        [0, 1, 2].map(|axis| (eye[axis] + root[axis] + point[axis]) / 2)
    }

    /// Shows a word above a number.
    fn sign(
        &mut self,
        data: &GameData,
        world: &mut World,
        [row, effect]: [usize; 2],
        middle: [i32; 3],
    ) {
        const RAISED: [i32; 3] = [0, 0x400, 0];

        self.start(data, world, Some(row), effect, sum(middle, RAISED), 0, None);
    }

    /// Writes a number into the scene, one effect for each digit.
    #[expect(clippy::too_many_arguments, reason = "each says something else")]
    fn write(
        &mut self,
        data: &GameData,
        world: &mut World,
        row: usize,
        middle: [i32; 3],
        amount: i32,
        colour: Option<u16>,
        has_sign: bool,
    ) {
        const DIGITS: usize = 0x65;
        const SIGN: usize = 0x45;
        const QUARTER: u16 = 0x4000;
        const LAST: i32 = 3;

        let [_, level] = sine_cosine(self.angles[0]);
        let across = sine_cosine(self.angles[1].wrapping_add(QUARTER));
        let [right, along] = across.map(|part| (((part * level) >> 12) << 9) >> 12);
        let at = |step: i32| {
            let [x, y, z] = middle;
            [x - step * right, y, z - step * along]
        };

        let first = match amount {
            ..10 => 3,
            10..100 => 2,
            100..1000 => 1,
            _ => 0,
        };
        if has_sign {
            self.start(data, world, Some(row), SIGN, at(first - LAST), 0, colour);
        }

        // The digits start with the lowest, so they are farther to the left with each step.
        let mut rest = amount;
        for step in first..=LAST {
            let digit = DIGITS + (rest % 10) as usize;
            self.start(data, world, Some(row), digit, at(step - 2), 0, colour);
            rest /= 10;
        }
    }

    /// Shakes the cockpit if the flagship was hit.
    const fn shake(&mut self, row: usize, amount: i32) {
        if row == 0 {
            self.shock = (amount >> 3) + 10;
        }
    }

    /// Shows fighters at the catapults of a ship.
    fn use_catapults(&mut self, data: &GameData, world: &mut World, row: usize, effects: usize) {
        const FLASH: usize = 0x4b;

        let party = |column: usize| world.cell(data, Table::Party, row as i32, column);
        let ship = party(SHIP);
        let count = world.cell(data, Table::Ship, ship, CATAPULTS).min(2);
        let Some(fighters) = party(FIGHTER_COUNT).checked_div(count) else {
            return;
        };
        let size = match fighters {
            ..4 => 0,
            4..11 => 1,
            11..21 => 2,
            _ => 3,
        };

        for id in CATAPULT_POINTS.into_iter().take(count as usize) {
            let [x, y, z] = point(data, world, ship, id);
            let x = if row < FLEET_SIZE { x } else { -x };
            for effect in [effects + size, FLASH] {
                self.burst(data, world, row, effect as i32, [x, y, z]);
            }
        }
    }

    /// Shows the flames of the ships that have started to move.
    fn fire_thrusters(&mut self, data: &GameData, world: &mut World) {
        const FORWARD_SOUND: i32 = 7;
        const REVERSE_SOUND: i32 = 9;

        let mut has_sounded = [false; 2];
        let first = if self.follows_enemy() { FLEET_SIZE } else { 0 };

        for row in first..first + FLEET_SIZE {
            // The player's ships fly towards higher depths, and the enemy's towards lower ones.
            let shift = self.shifts[row];
            let is_forward = (shift > 0) == (row < FLEET_SIZE);
            let thrust = self.thrusts[row];
            let thrust = match shift {
                0 => 0,
                _ if is_forward => (thrust + 1).clamp(0, 2),
                _ => (thrust - 1).clamp(-2, 0),
            };
            self.thrusts[row] = thrust;
            if thrust == 0 {
                continue;
            }

            let (flame, sound) = if thrust > 0 {
                (FORWARD_FLAME, FORWARD_SOUND)
            } else {
                (REVERSE_FLAME, REVERSE_SOUND)
            };
            let ship = world.cell(data, Table::Party, row as i32, SHIP);
            let effect = world.cell(data, Table::Model, ship, flame);
            let point = point(data, world, ship, THRUSTER);
            self.burst(data, world, row, effect, point);

            let has_sounded = &mut has_sounded[usize::from(thrust > 0)];
            if thrust.abs() == 1 && !*has_sounded && self.hush == 0 {
                *has_sounded = true;
                self.play(world, sound, self.spot(row, point));
            }
        }
    }

    /// Moves an event on by one step.
    fn film(&mut self, data: &GameData, world: &mut World, script: &ScriptState) {
        const LAST_ANGLE: i32 = 0xffff;

        let row = self.focus;
        let root = self.root(row);
        let angle = self.hulls[row].map_or(0, |hull| hull.angle);
        let Some(event) = &mut self.event else {
            return;
        };

        if let Some(pose) = event.roll() {
            self.position = sum(root, pose.position);
            self.angles = pose.angles;
        }

        match event.happening() {
            Some(Happening::Effect {
                effect,
                offset,
                angles: [pitch, yaw],
            }) => {
                // Angles past either end of the range become the other end.
                let angles = [pitch, yaw + i32::from(angle)].map(|angle| match angle {
                    ..0 => LAST_ANGLE as u16,
                    0..=LAST_ANGLE => angle as u16,
                    _ => 0,
                });
                let burst = Burst {
                    effect,
                    owner: Some(row),
                    position: sum(root, offset),
                    angles,
                    repeats: None,
                    colour: None,
                };
                let table = effect_table(data, self.crowd.as_ref());
                self.effects.start(table, burst, &mut world.dice);
            }
            Some(Happening::Sound(number)) => self.play(world, number, root),
            Some(Happening::Recording(number)) => world.sounds.play_number(script, number),
            Some(Happening::Voice { post, number }) => {
                let name = crew_recording(data, world, script, post, number);
                world.sounds.play_recording(script, name);
            }
            None => {}
        }

        self.view = Viewpoint {
            target: self.position,
            angles: self.angles,
            distance: NEAR,
        };
    }

    /// Chooses the ship that the camera follows, unless an event does.
    fn choose_focus(
        &mut self,
        data: &GameData,
        world: &World,
        script: &ScriptState,
        watches_enemy: bool,
    ) {
        if self.shows_event() {
            self.hush = 0;
            return;
        }

        self.hush = (self.hush - 1).max(0);
        let row = |id: usize| usize::try_from(value(script, id)).unwrap_or_default();
        self.focus = if watches_enemy {
            FLEET_SIZE + row(TARGET)
        } else {
            (0..FLEET_SIZE)
                .find(|row| is_present(data, world, *row))
                .unwrap_or_else(|| if self.is_raided { row(RAIDED) } else { 0 })
        }
        .min(HULL_COUNT - 1);
    }

    /// Shows and plays the fighters of both sides.
    fn fly_fighters(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &ScriptState,
        clock: u32,
    ) {
        /// Values of the state while fighters are on their way, and while they fight.
        const ON_THEIR_WAY: [i32; 2] = [2, 5];
        const FIGHTING: [i32; 2] = [3, 4];
        const RAIDING: i32 = 4;
        const FLYING_EFFECT: usize = 0x2d;
        const FIGHTING_EFFECT: usize = 0x2e;
        const INTERVAL: u32 = 32;

        self.is_raided = false;
        self.keeps_away = false;

        for (side, id) in FIGHTER_STATES.into_iter().enumerate() {
            let state = value(script, id);
            let is_enemy = side == 1;
            if state == RAIDING {
                self.is_raided |= is_enemy;
                self.keeps_away |= is_enemy != self.follows_enemy();
            }

            let is_fighting = FIGHTING.contains(&state);
            let place = [0, 0, self.depth(FIGHTERS[side])];
            if is_fighting && !self.shows_event() {
                let sound = match world.dice.below(16) {
                    1 => 6,
                    4 | 5 => 0x17,
                    6 | 7 => 0x18,
                    _ => 0,
                };
                self.play(world, sound, place);
            }

            let effect = match state {
                _ if is_fighting => FIGHTING_EFFECT,
                _ if ON_THEIR_WAY.contains(&state) => FLYING_EFFECT,
                _ => continue,
            };
            if clock.is_multiple_of(INTERVAL) {
                let angle = if is_enemy { BACK } else { 0 };
                self.start(data, world, None, effect, place, angle, None);
            }
        }
    }

    /// Returns how deep in the scene a ship or fighters are.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the original drops the fraction"
    )]
    fn depth(&self, index: usize) -> i32 {
        /// Where the enemy's side starts.
        const FAR_END: f32 = 632_000.0;

        let place = self.places[index];
        let is_enemy = (FLEET_SIZE..HULL_COUNT).contains(&index) || index == FIGHTERS[1];
        (4.0 * if is_enemy { FAR_END - place } else { place }) as i32
    }

    /// Takes note of how far the ships have moved.
    fn sample(&mut self) {
        for (row, hull) in self.hulls.iter().enumerate() {
            let depth = hull.map(|hull| hull.position[2]);
            self.shifts[row] = depth.map_or(0, |depth| depth.wrapping_sub(self.depths[row]));
            self.depths[row] = depth.unwrap_or(0);
        }
    }

    /// Lets the cockpit tremble.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    fn sway(&mut self, clock: u32) {
        const CALMING: f32 = 0.1;
        const STIRRING: f32 = 0.01;
        /// How much the cockpit trembles at most, for each unit of the flagship's movement.
        const REACH: f32 = 0.0001;

        let [flight, hits] = &mut self.trembles;
        let speed = self.shifts[0].wrapping_abs();
        *flight = if speed == 0 {
            *flight - CALMING * *flight
        } else {
            *flight + STIRRING
        };
        *flight = flight.max(0.0).min(REACH * speed as f32);
        *hits = if self.shock == 0 {
            *hits - CALMING * *hits
        } else {
            *hits + STIRRING * self.shock as f32
        };
        *hits = hits.clamp(0.0, 1.0);

        let slow = (0.8 * clock.cast_signed() as f32) as i32 as u32;
        let [x, _] = sine_cosine(((clock & 0xf) << 12) as u16);
        let [y, _] = sine_cosine(((clock.wrapping_add(3000) & 0x1f) << 11) as u16);
        let [_, z] = sine_cosine(((slow & 0xf) << 12) as u16);
        let reach = *flight + *hits;
        let waves = [x, y, z];
        self.seat.target =
            [0, 1, 2].map(|axis| (SEAT[axis] as f32 + reach * (waves[axis] >> 8) as f32) as i32);
    }

    /// Moves the camera after the ship that it follows. The player can turn it,
    /// and change its distance.
    fn move_camera(&mut self, data: &GameData, world: &mut World, input: Input) {
        const TURN: i32 = 100;
        const STEP: i32 = 6000;
        const WHEEL_STEP: i32 = 24_000;
        const LONGEST: i32 = 0x6_8d80;
        /// Distance from which fighters are in view.
        const FAR: i32 = 0x3_2000;
        const UNIT: i32 = 16;

        let held = input.held;
        self.aims[1] +=
            TURN * (i32::from(held.any(Buttons::LEFT)) - i32::from(held.any(Buttons::RIGHT)));
        for (angle, aim) in world.gaze.iter_mut().zip(self.aims) {
            *angle += (aim - *angle) >> 2;
        }
        self.angles = world.gaze.map(|angle| angle as u16);
        if let Some(goal) = self.goal {
            for (value, goal) in self.position.iter_mut().zip(goal) {
                *value += approach(goal - *value);
            }
        }

        let away = direction(self.angles, NEAR);
        self.view = Viewpoint {
            target: [0, 1, 2].map(|axis| self.position[axis] - away[axis]),
            angles: self.angles,
            distance: NEAR,
        };

        let ship = world.cell(data, Table::Party, 0, SHIP);
        let shortest = world.cell(data, Table::Model, ship, SHORTEST_DISTANCE) * UNIT;
        let [shown, wanted] = &mut self.distances;
        *wanted += STEP * (i32::from(held.any(Buttons::DOWN)) - i32::from(held.any(Buttons::UP)));
        *wanted += WHEEL_STEP * input.wheel.rows;
        *wanted = (*wanted).max(shortest).min(LONGEST);
        *shown = if self.keeps_away {
            *shown + ((FAR - *shown) >> 2)
        } else {
            *wanted
        };
        let way = direction(self.angles, *shown);
        self.goal = Some(sum(self.root(self.focus), way));
    }

    /// Puts the ships where the next picture shows them.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the original drops the fraction"
    )]
    fn arrange(&mut self, script: &ScriptState) {
        const MIDDLE: i32 = 3000;
        const HIGH: i32 = 6000;
        const SMALL_VIEW: [i32; 3] = [0, 0, 0x80];
        const SMALL_VIEW_ANGLE: u16 = 0xc000;

        let is_event = self.shows_event();
        let follows_enemy = self.follows_enemy();
        for row in 0..HULL_COUNT {
            let depth = self.depth(row);
            let is_enemy = row >= FLEET_SIZE;
            let Some(hull) = &mut self.hulls[row] else {
                continue;
            };

            let lane = f64::from(LANES[row % FLEET_SIZE]);
            let lane = if is_enemy { lane } else { -lane };
            hull.position = [(4.0 * (0.7 * lane)) as i32, 0, depth];
            hull.angle = if is_enemy { ENEMY_ANGLE } else { 0 };
            hull.age += u32::from(is_enemy == follows_enemy);
        }

        self.dodges = value(script, COMMAND) == DODGE && !is_event;
        self.threat = match value(script, ENEMY_GAUGE) {
            ..MIDDLE => 0,
            MIDDLE..HIGH => 1,
            _ => 2,
        };
        let target = usize::try_from(value(script, TARGET)).unwrap_or_default();
        self.target = (FLEET_SIZE + target).min(HULL_COUNT - 1);

        // The small view leaves the target where it was shown, also for what happens next.
        if !follows_enemy
            && !is_event
            && let Some(hull) = &mut self.hulls[self.target]
        {
            hull.position = SMALL_VIEW;
            hull.angle = SMALL_VIEW_ANGLE;
        }
    }

    /// Returns where a ship is.
    fn root(&self, row: usize) -> [i32; 3] {
        self.hulls[row].map_or([0; 3], |hull| hull.position)
    }

    /// Returns where a point on a ship is.
    ///
    /// The original forgets to turn it around for the sounds of an enemy, but not for the effects.
    fn spot(&self, row: usize, point: [i32; 3]) -> [i32; 3] {
        sum(self.root(row), facing(row, point))
    }

    /// Starts an effect at a point on a ship, facing the other side.
    fn burst(
        &mut self,
        data: &GameData,
        world: &mut World,
        row: usize,
        effect: i32,
        point: [i32; 3],
    ) {
        let angle = if row < FLEET_SIZE { 0 } else { BACK };
        let position = self.spot(row, point);
        let effect = usize::try_from(effect).unwrap_or_default();
        self.start(data, world, Some(row), effect, position, angle, None);
    }

    #[expect(clippy::too_many_arguments, reason = "each says something else")]
    fn start(
        &mut self,
        data: &GameData,
        world: &mut World,
        owner: Option<usize>,
        effect: usize,
        position: [i32; 3],
        yaw: u16,
        colour: Option<u16>,
    ) {
        let burst = Burst {
            effect,
            owner,
            position,
            angles: [0, yaw],
            repeats: None,
            colour,
        };
        let table = effect_table(data, self.crowd.as_ref());
        self.effects.start(table, burst, &mut world.dice);
    }

    /// Plays a sound that comes from a place.
    fn play(&self, world: &mut World, number: i32, place: [i32; 3]) {
        const LOWEST: i64 = 5;

        let eye = self.view.eye();
        let square: i64 = [0, 1, 2]
            .map(|axis| i64::from((eye[axis] - place[axis]) >> 12).pow(2))
            .iter()
            .sum();
        // The original's root has six more bits, and is rounded to them.
        let distance = (((square << 32).isqrt() + 0x200) >> 10) >> 6;
        let volume = i64::from(FULL_VOLUME) - distance;
        let volume = volume.clamp(LOWEST, FULL_VOLUME.into()) as u8;

        world.sounds.play_effect_at(number, volume);
    }
}

impl Hull {
    fn load(data: &GameData, world: &World, row: usize, look: Look) -> Self {
        let ship = world.cell(data, Table::Party, row as i32, SHIP);

        Self {
            ship,
            look,
            moves: true,
            age: 0,
            length: world.cell(data, Table::Model, ship, MODEL_LENGTH),
            position: [0; 3],
            angle: 0,
        }
    }
}

impl Viewpoint {
    /// Returns where the camera is.
    pub fn eye(self) -> [i32; 3] {
        let [[rise, level], [across, along]] = self.angles.map(sine_cosine);
        let level = (level * self.distance) >> 12;
        let away = [
            (level * across) >> 12,
            (rise * self.distance) >> 12,
            (level * along) >> 12,
        ];
        sum(self.target, away)
    }
}

/// Returns a way of some length in a direction. The rounding is not that of a camera.
fn direction(angles: [u16; 2], length: i32) -> [i32; 3] {
    let [[rise, level], [across, along]] = angles.map(sine_cosine);
    let parts = [(across * level) >> 12, rise, (along * level) >> 12];

    parts.map(|part| ((i64::from(length) * i64::from(part)) >> 12) as i32)
}

/// Returns the part of a way that the camera goes at once.
fn approach(way: i32) -> i32 {
    [2, 1, 0]
        .into_iter()
        .map(|shift| (way >> shift, 1 << shift))
        .find(|(part, least)| part.abs() >= *least)
        .map_or(0, |(part, _)| part)
}

/// Returns a point on a ship as seen from its middle, with the enemy facing the player.
const fn facing(row: usize, [x, y, z]: [i32; 3]) -> [i32; 3] {
    [x, y, if row < FLEET_SIZE { z } else { -z }]
}

/// Reads a point on a model. `id` is that of the first of three columns.
fn point(data: &GameData, world: &World, ship: i32, id: usize) -> [i32; 3] {
    const UNIT: i32 = 16;

    [id, id + 1, id + 2].map(|id| {
        let cell = world.cell(data, Table::Model, ship, id);
        i32::from(cell as i16) * UNIT
    })
}

fn sum(one: [i32; 3], other: [i32; 3]) -> [i32; 3] {
    [0, 1, 2].map(|axis| one[axis].wrapping_add(other[axis]))
}

/// Returns the effects of a battle, or those of a melee.
const fn effect_table<'data>(data: &'data GameData, crowd: Option<&Crowd>) -> &'data EffectTable {
    if crowd.is_some() {
        &data.melee_effects
    } else {
        &data.travel_effects
    }
}

fn is_present(data: &GameData, world: &World, row: usize) -> bool {
    world.cell(data, Table::Party, row as i32, SITUATION) == 1
}

/// Tells whether a ship gets a model with fewer details, since there are many.
fn is_simple(data: &GameData, world: &World, row: usize) -> bool {
    let is_present = |row: usize| is_present(data, world, row);
    let is_last = (0..=row).filter(|row| is_present(*row)).count() == HULL_COUNT;
    !is_present(row) || is_last
}

fn value(script: &ScriptState, id: usize) -> i32 {
    script.variables[id].value.into()
}
