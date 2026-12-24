use perihelion_script::{ScriptState, Table};

use crate::{
    Button, Buttons, Effects, Face, GameData, Input, World,
    effects::Burst,
    map::{hit, set},
    sounds::Reply,
};

// Script variables.
const REMAINING: usize = 1166;
const PACE: usize = 1167;
const HERE: usize = 1165;
const LEFT_BEHIND: usize = 1168;
const HOW_MAP_STARTS: usize = 1169;
const IS_FAST: usize = 2059;
const FATIGUE: usize = 1238;
const FATIGUE_LIMIT: usize = 1239;
const CREDITS_HIGH: usize = 824;
const CREDITS_LOW: usize = 825;
const FAME: usize = 1772;

// Constant variables that hold the numbers of the columns.
const SITUATION: usize = 12;
const CREW: [usize; 2] = [15, 21];
const HEALTH: [usize; 2] = [22, 23];
const FIGHTERS: usize = 33;
const BRIDGE: usize = 401;
const SHIP: usize = 733;
const SHIP_SIZE: usize = 1089;
const BRIDGE_TYPE: usize = 771;
const MODEL_LENGTH: usize = 619;
const AREA_AND_LAYER: usize = 1759;

/// Ships that fly together.
const FLEET_SIZE: usize = 5;
const EFFECT_LIMIT: usize = 150;
/// Where particles start.
const EFFECT_ORIGIN: [i32; 3] = [0x30ca - 0xa000, 0x56b8 + 0x6000, -0x4b42 - 0x2_0000];

/// What the script says about the way ahead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Incident {
    /// The next place on the route has been reached.
    Arrival,
    /// Enemies are in the way.
    Enemies,
    /// Something happens that is told in dialogue.
    Story,
}

impl Incident {
    /// Reads the value with which the travel script ends.
    pub(crate) const fn from_route(route: u16) -> Option<Self> {
        match route {
            1 => Some(Self::Arrival),
            2 => Some(Self::Enemies),
            3 => Some(Self::Story),
            _ => None,
        }
    }
}

/// The state of a ship as the lower screen shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unit {
    /// Remaining and full strength of its hull.
    pub health: [i32; 2],
    /// Its crew, and how many it can have.
    pub crew: [i32; 2],
    /// Fighters on board.
    pub fighters: i32,
}

/// The numbers on the screens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gauges {
    /// Distance to the end of the route.
    pub distance: i32,
    /// Distance to the next place.
    pub remaining: i32,
    /// Number of the region of space around the next place.
    pub area: i32,
    /// How tired the crew is, and how tired it can get.
    pub fatigue: [i32; 2],
    /// Money.
    pub credits: i32,
    /// Fame.
    pub fame: i32,
    /// The ships of the fleet.
    pub units: [Option<Unit>; FLEET_SIZE],
}

/// The models that show the journey.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scenery {
    /// Number of the cockpit.
    pub cockpit: i32,
    /// Types of the ships in the fleet.
    pub ships: [Option<i32>; FLEET_SIZE],
    /// Length of the flagship, which decides how large it is shown.
    pub flagship_length: i32,
    /// Row of the place at the end of the route.
    pub goal: i32,
}

/// The fleet on its way through space (NAVI).
#[derive(Debug, Clone, PartialEq)]
pub struct Voyage {
    /// What the screens show it with.
    pub scenery: Scenery,
    /// What the screens say about it.
    pub gauges: Gauges,
    /// Distance to the end of the route.
    pub distance: i32,
    /// Distance to the next place.
    pub remaining: f32,
    /// Distance covered in each pass.
    pub pace: f32,
    /// Whether the player makes the fleet hurry.
    pub is_hurrying: bool,
    /// Passes so far.
    pub passes: u32,
    /// Buttons for the map, the monitor, and the view of the fleet.
    pub buttons: [Button; 3],
    /// Pictures that the monitor has shown of its film.
    pub film: u32,
    /// Steps for which the whole fleet has been in view.
    pub parade: u32,
    /// Particles that fly past.
    pub effects: Effects,
    /// Whether it stays where it is, so that it can be looked at.
    pub(crate) is_held: bool,
}

impl Voyage {
    /// Goes on along the route.
    pub(crate) fn open(data: &GameData, world: &World, script: &ScriptState) -> Self {
        let party = |row: i32, column: usize| world.cell(data, Table::Party, row, column);
        let ships =
            [0, 1, 2, 3, 4].map(|row| (party(row, SITUATION) == 1).then(|| party(row, SHIP)));
        let flagship = party(0, SHIP);
        let size = world.cell(data, Table::Ship, flagship, SHIP_SIZE);
        let bridge = world.cell(data, Table::Module, party(0, BRIDGE), BRIDGE_TYPE);

        let mut voyage = Self {
            scenery: Scenery {
                cockpit: 3 * (bridge + 1) - (size >> 1),
                ships,
                flagship_length: world.cell(data, Table::Model, flagship, MODEL_LENGTH),
                goal: if world.route.length < 2 {
                    0
                } else {
                    world.route.end()
                },
            },
            gauges: Gauges::default(),
            distance: 0,
            remaining: 0.0,
            pace: 0.0,
            is_hurrying: false,
            passes: 0,
            buttons: [Button {
                face: Face::Ready,
                age: Face::Ready.duration(),
            }; 3],
            film: 0,
            parade: 0,
            effects: Effects::with_room(EFFECT_LIMIT),
            is_held: false,
        };
        voyage.measure(world, script);
        voyage
    }

    /// Adds up what remains of the route.
    pub(crate) fn measure(&mut self, world: &World, script: &ScriptState) {
        let legs = world.route.length.saturating_sub(1);
        let later = world.route.legs.get(1..legs).unwrap_or_default();

        self.distance = later
            .iter()
            .fold(value(script, REMAINING), |sum, leg| sum.wrapping_add(*leg));
    }

    /// Returns for how many passes a run of the travel script counts.
    pub(crate) fn interval(script: &ScriptState) -> u32 {
        if value(script, IS_FAST) == 0 { 16 } else { 4 }
    }

    /// Tells whether the travel script runs in this pass.
    pub(crate) const fn is_due(&self, interval: u32) -> bool {
        self.is_hurrying || self.passes.is_multiple_of(interval)
    }

    /// Takes over what the travel script has decided.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the original calculates like this"
    )]
    pub(crate) fn heed(&mut self, script: &ScriptState, interval: u32) {
        self.pace = value(script, PACE) as f32 / interval as f32;
        self.remaining = value(script, REMAINING) as f32;
    }

    /// Covers the distance of a number of passes.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    pub(crate) fn travel(&mut self, passes: u32) {
        let way = self.pace * passes as f32;
        self.remaining -= way;
        self.distance = (self.distance as f32 - way) as i32;
    }

    /// Handles the buttons, and returns whether the player opens the map.
    ///
    /// Touches only count while `is_open`, and the map only opens while the voyage goes on.
    pub(crate) fn listen(
        &mut self,
        data: &GameData,
        world: &mut World,
        input: Input,
        is_open: bool,
        is_over: bool,
    ) -> bool {
        const MAP: u8 = 1;
        const MONITOR: u8 = 2;
        const HURRY: u8 = 3;
        const FLEET: u8 = 4;

        let spot = |point: Option<[i32; 2]>| {
            point
                .filter(|_| is_open)
                .map_or(0, |point| hit(data, "E000", 0, point))
        };
        let [tapped, touched] = [spot(input.tap), spot(input.touch)];

        let opens_map = !is_over && (input.pressed.any(Buttons::B) || tapped == MAP);
        let changes_monitor = !is_over && tapped == MONITOR;
        let changes_view = tapped == FLEET;
        let hurries = input.held.any(Buttons::L.with(Buttons::R)) || touched == HURRY;
        let starts_to_hurry = hurries && !self.is_hurrying;
        self.is_hurrying = hurries;
        world.shows_outside ^= changes_monitor;
        world.shows_fleet ^= changes_view;

        if opens_map {
            world.sounds.reply(Reply::Decide);
        }
        for _ in [changes_monitor, starts_to_hurry, changes_view]
            .into_iter()
            .filter(|happens| *happens)
        {
            world.sounds.reply(Reply::Press);
        }

        let presses = [opens_map, changes_monitor, changes_view];
        for (button, is_pressed) in self.buttons.iter_mut().zip(presses) {
            let face = if is_pressed {
                Face::Pressed
            } else {
                Face::Ready
            };
            button.show(face, Face::Ready.duration());
        }

        opens_map
    }

    /// Moves what the upper screen shows by one step.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the original drops the fraction"
    )]
    pub(crate) fn look(&mut self, data: &GameData, world: &mut World, script: &ScriptState) {
        let party = |row: i32, column: usize| world.cell(data, Table::Party, row, column);
        let unit = |row: i32| {
            (party(row, SITUATION) == 1).then(|| Unit {
                health: HEALTH.map(|column| party(row, column)),
                crew: CREW.map(|column| party(row, column)),
                fighters: party(row, FIGHTERS),
            })
        };

        self.gauges = Gauges {
            distance: self.distance,
            remaining: (self.remaining as i32).clamp(0, i16::MAX.into()),
            area: world.cell(data, Table::MapS, value(script, HERE), AREA_AND_LAYER),
            fatigue: [FATIGUE, FATIGUE_LIMIT].map(|id| value(script, id)),
            credits: value(script, CREDITS_HIGH) * 10_000 + value(script, CREDITS_LOW),
            fame: value(script, FAME),
            units: [0, 1, 2, 3, 4].map(unit),
        };

        self.film += u32::from(!world.shows_outside);
        self.parade += u32::from(world.shows_fleet);
        self.stir(data, world);
    }

    /// Lets new particles appear by chance, and moves all of them.
    fn stir(&mut self, data: &GameData, world: &mut World) {
        // The original counts this picture after it has drawn it.
        let clock = world.clock.wrapping_sub(1);
        let [effect, interval] = world.area.effect;
        let is_due = interval == 0 || clock.is_multiple_of(interval);

        if is_due && world.dice.flip() {
            let burst = Burst {
                effect: effect as usize,
                owner: None,
                position: EFFECT_ORIGIN,
                angles: [0; 2],
                repeats: None,
                colour: None,
            };
            self.effects
                .start(&data.travel_effects, burst, &mut world.dice);
        }
        self.effects.follow(std::iter::empty());
        self.effects.step(&data.travel_effects, &mut world.dice);
    }

    /// Goes on from the place that has just been reached, if the route does.
    pub(crate) fn pass_place(world: &mut World, script: &mut ScriptState) -> bool {
        const LAST_LEG: usize = 3;

        let route = &mut world.route;
        if route.length < LAST_LEG {
            return false;
        }

        route.nodes.copy_within(1..route.length, 0);
        route.legs.copy_within(1..route.length, 0);
        route.length -= 1;
        set(script, LEFT_BEHIND, route.nodes[0]);
        set(script, HERE, route.nodes[1]);
        set(script, REMAINING, route.legs[0]);
        true
    }

    /// Prepares the script for a map that opens during the voyage.
    pub(crate) fn interrupt(script: &mut ScriptState) {
        set(script, HOW_MAP_STARTS, 1);
    }
}

fn value(script: &ScriptState, id: usize) -> i32 {
    script
        .variables
        .get(id)
        .map_or(0, |variable| variable.value.into())
}
