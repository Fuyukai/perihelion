use perihelion_script::{Scene, ScriptState, Table};

use crate::{
    Area, Buttons, Choice, Effects, GameData, Input, Place, Route, Situation, World,
    chart::distance, effects::Burst, sounds::Reply,
};

// Script variables.
const HOW_IT_STARTS: usize = 1169;
const HERE: usize = 1165;
const LEFT_BEHIND: usize = 1168;
const REMAINING: usize = 1166;
const AREA: usize = 220;
const CANNOT_RETURN: usize = 1273;
const FINAL_PLACE: usize = 176;
const FIRST_LEG: usize = 1187;
const SAVED_SHIP: [usize; 3] = [1171, 1172, 1173];
const STAR_SYSTEM: usize = 1181;
const LAST_STAR_SYSTEM: usize = 1182;

/// Depth between two layers.
const LAYER_DEPTH: i32 = 0x2000;
/// Depth at which things show best, relative to the camera.
const FOCUS: i32 = 0x400;
/// Units of depth and width in a unit of a place's position.
const UNIT: i32 = 0x100;
/// Length of a connection for each of the lights along it.
const LIGHT_SPACING: i32 = 128_000;
const EFFECT_LIMIT: usize = 250;

/// A button that is drawn on the lower screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    /// How it looks.
    pub face: Face,
    /// Steps since it started to look like that.
    pub age: u32,
}

/// How a button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// It can be pressed.
    Ready,
    /// It has been pressed.
    Pressed,
    /// It does nothing.
    Off,
}

impl Face {
    /// Returns for how many steps a button keeps this look at least.
    pub(crate) const fn duration(self) -> u32 {
        match self {
            Self::Pressed => 12,
            Self::Ready | Self::Off => 2,
        }
    }
}

impl Button {
    /// Moves on by one step, and changes the look if the current one is over.
    ///
    /// Unless it is that of a pressed button, a look stays for `steady` steps.
    pub(crate) fn show(&mut self, face: Face, steady: u32) {
        self.wait();

        let duration = match self.face {
            Face::Pressed => self.face.duration(),
            Face::Ready | Face::Off => steady,
        };
        if face == Face::Pressed || self.age >= duration {
            *self = Self { face, age: 0 };
        }
    }

    /// Moves on by one step.
    pub(crate) const fn wait(&mut self) {
        self.age = self.age.saturating_add(1);
    }
}

/// What a sign on the map stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    /// The landmark with this position in [`StarMap::landmarks`].
    Landmark(usize),
    /// The player's fleet, at a step of its motion.
    Fleet(u32),
    /// A place that cannot be chosen next.
    Remote {
        /** Whether it leads to another star system. */
        is_gate: bool,
    },
    /// A place that can be chosen next.
    Near {
        /** Whether it leads to another star system. */
        is_gate: bool,
    },
    /// The end of the route.
    End {
        /** Whether it leads to another star system. */
        is_gate: bool,
        /** Step of its motion. */
        age: u32,
    },
    /// The name of the place with this position in [`StarMap::places`].
    Name(usize),
}

/// A sign on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sign {
    /// What it stands for.
    pub symbol: Symbol,
    /// Position in space.
    pub position: [i32; 3],
    /// Opacity, from 0 to 31.
    pub alpha: u8,
    /// Number that tells its polygons apart from others.
    pub group: u8,
}

/// Everything that is drawn for a layer of the map, in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    /// Signs.
    pub signs: Vec<Sign>,
    /// Lights between the places.
    pub lights: Effects,
}

/// What the player did to leave the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Parting {
    /// Sets off along the route.
    Launch,
    /// Goes back.
    Return,
}

/// The map of the places in a star system (MAP3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarMap {
    /// Whether the fleet is between two places.
    pub is_underway: bool,
    /// Distance to the next place, if the fleet is underway.
    pub remaining: i32,
    /// Where the fleet is.
    pub fleet: [i32; 3],
    /// Length of the whole route.
    pub distance: i32,
    /// How deep the view is in the map.
    pub depth: i32,
    /// Depth that the view moves to.
    pub target: i32,
    /// The layer that shows best.
    pub layer: i32,
    /// Buttons to launch, to return, and to look at a deeper or at a shallower layer, as
    /// the lower screen shows them.
    pub buttons: [Button; 4],
    /// Number of the nation whose emblem the upper screen shows.
    pub emblem: i32,
    /// Rows of the places on the map.
    pub places: Vec<i32>,
    /// Rows of the landmarks on the map.
    pub landmarks: Vec<i32>,
    /// Position in [`Self::places`] of the place that the upper screen shows.
    pub subject: usize,
    /// For how many steps the upper screen has shown each of the places.
    pub views: Vec<i32>,
    /// Pictures of the upper screen so far.
    pub steps: i32,
    /// What the lower screen shows of each layer.
    pub sheets: Vec<Sheet>,
    /// The buttons and the emblem that the screens show next.
    next_buttons: [Button; 4],
    next_emblem: i32,
    /// The route as it was when the map opened.
    old_route: Route,
    can_return: bool,
    has_launched: bool,
    /// First and last layer with places.
    layers: [i32; 2],
    lights: Effects,
    fleet_age: u32,
    end_ages: [u32; 2],
}

impl StarMap {
    /// Opens the map, for which the script says where the fleet is.
    pub(crate) fn open(data: &GameData, world: &mut World, script: &mut ScriptState) -> Self {
        /// Distance from which the view starts to move to its layer.
        const APPROACH: i32 = 100_000;

        let value = |id: usize| i32::from(script.variables[id].value);
        let start = value(HOW_IT_STARTS);
        let old_route = world.route.clone();

        match start {
            0 => world.route = Route::through(&[value(HERE)]),
            2 => world.route.length = 2,
            3 => world.route = Route::through(&[value(LEFT_BEHIND), value(HERE)]),
            _ => {}
        }

        let ends = [0, 1].map(|at| world.place(data, world.route.nodes[at]).point());
        let is_underway = start != 0;
        let remaining = if is_underway { value(REMAINING) } else { 0 };
        let fleet = if is_underway {
            let whole = distance(ends[0], ends[1]);
            if start == 3 {
                world.route.legs[0] = whole;
            }
            between(ends[1], ends[0], remaining, whole)
        } else {
            ends[0]
        };

        let area = world.place(data, world.route.nodes[0]).area;
        script.variables[AREA].value = i16::try_from(area).unwrap_or_default();
        world.area = Area::load(data, area).unwrap_or_default();

        let rows = |table: Table| 0..i32::try_from(world.table(table).rows()).unwrap_or(i32::MAX);
        let places: Vec<_> = rows(Table::MapS)
            .filter(|row| {
                let place = world.place(data, *row);
                place.area == area && place.situation != Situation::Hidden
            })
            .collect();
        let landmarks = rows(Table::MapSEffect)
            .filter(|row| world.landmark(data, *row).area == area)
            .collect();
        let layers = places
            .iter()
            .map(|row| world.place(data, *row).layer)
            .fold([10, 0], |[first, last], layer| {
                [first.min(layer), last.max(layer)]
            });

        let end = world.route.end();
        let target = match end {
            -1 => 0,
            _ => world.place(data, end).layer * LAYER_DEPTH,
        };
        let button = Button {
            face: Face::Off,
            age: Face::Off.duration(),
        };

        Self {
            is_underway,
            remaining,
            fleet,
            distance: 0,
            depth: target - APPROACH,
            target,
            layer: 0,
            buttons: [button; 4],
            next_buttons: [button; 4],
            emblem: 0,
            next_emblem: 0,
            views: vec![0; places.len()],
            places,
            landmarks,
            subject: 0,
            steps: 0,
            sheets: Vec::new(),
            old_route,
            can_return: script.variables[CANNOT_RETURN].value == 0,
            has_launched: false,
            layers,
            lights: Effects::with_room(EFFECT_LIMIT),
            fleet_age: 0,
            end_ages: [0; 2],
        }
    }

    /// Tells whether the view has arrived at its layer.
    pub const fn is_still(&self) -> bool {
        // The view stops short of its target, where a tenth of the way is less than a step.
        self.depth.abs_diff(self.target) <= 10
    }

    /// Lists what the player can do.
    pub(crate) fn choices(&self, data: &GameData, world: &World) -> Vec<Choice> {
        let route = &world.route;
        let nearby = world.place(data, route.end()).links;
        let can_pick = |row: &i32| {
            world.place(data, *row).situation == Situation::Open
                && nearby.contains(row)
                && (route.last_but_one() == Some(*row) || !route.places().contains(row))
        };

        let places = self.places.iter().filter(|_| !self.has_launched);
        let picks = places
            .copied()
            .filter(can_pick)
            .filter_map(|row| Some(Choice::Pick(u16::try_from(row).ok()?)));
        let launch = (route.length >= 2).then_some(Choice::Launch);
        let back = self.can_return.then_some(Choice::Back);

        picks.chain(launch).chain(back).collect()
    }

    /// Changes the route for a place that the player picks, and returns the answer if it did.
    ///
    /// The place before the last one takes the last away, and others are added.
    pub(crate) fn pick(&mut self, route: &mut Route, row: i32) -> Option<Reply> {
        if route.last_but_one() == Some(row) {
            if route.length == 2 && self.is_underway {
                route.nodes.swap(0, 1);
                self.remaining = route.legs[0] - self.remaining;
                return Some(Reply::Press);
            }

            route.shorten();
            return Some(Reply::Return);
        }

        if route.places().contains(&row) {
            return None;
        }

        route.extend(row);
        Some(Reply::Press)
    }

    /// Adds up the length of the route.
    pub(crate) fn measure(&mut self, data: &GameData, world: &mut World) {
        let first = usize::from(self.is_underway);
        self.distance = self.remaining;

        for leg in first..world.route.places().len().saturating_sub(1) {
            let [from, to] = [leg, leg + 1].map(|at| world.place(data, world.route.nodes[at]));
            world.route.legs[leg] = distance(from.point(), to.point());
            self.distance = self.distance.wrapping_add(world.route.legs[leg]);
        }
    }

    /// Tells the script about the journey that starts.
    pub(crate) fn launch(&mut self, route: &Route, script: &mut ScriptState) {
        const SAVED_ORIGIN: i32 = 1000;

        self.has_launched = true;
        let remaining = if self.is_underway {
            self.remaining
        } else {
            route.legs[0]
        };

        let mut set = |id: usize, value: i32| set(script, id, value);
        set(LEFT_BEHIND, route.nodes[0]);
        set(HERE, route.nodes[1]);
        set(FINAL_PLACE, route.end());
        set(REMAINING, remaining);
        set(FIRST_LEG, route.legs[0]);
        for (id, position) in SAVED_SHIP.into_iter().zip(self.fleet) {
            set(id, position + SAVED_ORIGIN);
        }
        set(HOW_IT_STARTS, 0);
    }

    /// Gives up the changes to the route, and returns the scene that the player came from.
    pub(crate) fn leave(
        &self,
        data: &GameData,
        world: &mut World,
        script: &mut ScriptState,
    ) -> Scene {
        set(script, HOW_IT_STARTS, 0);
        if self.is_underway {
            world.route = self.old_route.clone();
            return Scene::Navi;
        }

        let here = world.place(data, script.variables[HERE].value.into());
        if !here.is_gate {
            return Scene::Spaceport;
        }

        set(script, STAR_SYSTEM, here.star_system);
        set(script, LAST_STAR_SYSTEM, 0);
        Scene::Map4
    }

    /// Handles the buttons, and moves the numbers on both screens on.
    ///
    /// Touches only count while `is_open`.
    pub(crate) fn listen(
        &mut self,
        data: &GameData,
        world: &mut World,
        input: Input,
        is_open: bool,
    ) -> Option<Parting> {
        const DEEPER: Buttons = Buttons::UP.with(Buttons::R);
        const SHALLOWER: Buttons = Buttons::DOWN.with(Buttons::L);

        let touched = input
            .tap
            .filter(|_| is_open)
            .map_or(Spot::Nothing, |tap| Spot::at(data, tap));
        let [first, last] = self.layers;
        self.layer = (self.depth + LAYER_DEPTH / 2) / LAYER_DEPTH;

        if (input.pressed.any(DEEPER) || touched == Spot::Deeper) && self.layer != last {
            self.target = (self.target / LAYER_DEPTH + 1) * LAYER_DEPTH;
            world.sounds.reply(Reply::Return);
        }
        if (input.pressed.any(SHALLOWER) || touched == Spot::Shallower) && self.layer != first {
            self.target = (self.target / LAYER_DEPTH - 1) * LAYER_DEPTH;
            world.sounds.reply(Reply::Return);
        }

        let spots = [
            (Spot::Launch, world.route.length >= 2),
            (Spot::Return, self.can_return),
            (Spot::Deeper, self.layer != last),
            (Spot::Shallower, self.layer != first),
        ];
        for (button, (spot, works)) in self.next_buttons.iter_mut().zip(spots) {
            let face = match works {
                false => Face::Off,
                true if touched == spot => Face::Pressed,
                true => Face::Ready,
            };
            button.show(face, Face::Ready.duration());
        }

        let parting = match touched {
            Spot::Launch if world.route.length >= 2 => Some(Parting::Launch),
            Spot::Return if self.can_return => Some(Parting::Return),
            _ => None,
        };
        if let Some(parting) = parting {
            world.sounds.reply(match parting {
                Parting::Launch => Reply::Decide,
                Parting::Return => Reply::Return,
            });
        }
        self.measure(data, world);

        parting
    }

    /// Moves what the upper screen shows by one step.
    pub(crate) fn turn(&mut self, data: &GameData, world: &World) {
        let end = world.route.end();
        self.buttons = self.next_buttons;
        self.emblem = self.next_emblem;
        self.next_emblem = world.place(data, end).nation;

        // The original shows the first place if it has not loaded the right one.
        let found = self.places.iter().position(|row| *row == end);
        self.subject = found.unwrap_or_default();

        self.steps += 1;
        if let Some(views) = self.views.get_mut(self.subject) {
            *views += 1;
        }
    }

    /// Moves what the lower screen shows by one step, and returns the place that was picked.
    pub(crate) fn chart(
        &mut self,
        data: &GameData,
        world: &mut World,
        touch: Option<[i32; 2]>,
    ) -> Option<i32> {
        self.scroll();
        self.sheets.clear();
        let mut signs = self.landmark_signs(data, world);
        let mut picked = None;

        for layer in 0..=self.layers[1] {
            for index in 0..self.places.len() {
                let row = self.places[index];
                let place = world.place(data, row);
                if place.layer != layer || place.situation == Situation::Hidden {
                    continue;
                }

                let is_near = place.situation == Situation::Open
                    && (row == world.route.end()
                        || world.place(data, world.route.end()).links.contains(&row));
                if is_near
                    && !self.has_launched
                    && self.is_touched(&place, touch)
                    && let Some(reply) = self.pick(&mut world.route, row)
                {
                    world.sounds.reply(reply);
                    picked = Some(row);
                }

                signs.extend(self.fleet_sign());
                signs.extend(self.place_sign(&place, is_near, row == world.route.end(), picked));
                signs.extend(self.name_sign(&place, index));
                self.connect(data, world, row, &place);
            }

            self.point_out(data, world);
            self.lights.follow(std::iter::empty());
            self.lights.step(&data.effects, &mut world.dice);
            self.sheets.push(Sheet {
                signs: std::mem::take(&mut signs),
                lights: self.lights.clone(),
            });
        }

        picked
    }

    /// Moves the view a tenth of the way to its layer.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    fn scroll(&mut self) {
        const SPEED: f32 = 0.1;

        let [first, last] = self.layers.map(|layer| layer * LAYER_DEPTH);
        self.target = if self.target < first {
            first
        } else {
            self.target.min(last)
        };

        let way = SPEED * (self.target - self.depth) as f32;
        self.depth = (self.depth as f32 + way) as i32;
    }

    /// Tells whether a touch is on a place that shows clearly.
    fn is_touched(&self, place: &Place, touch: Option<[i32; 2]>) -> bool {
        const CLEAR: u8 = 24;
        const CENTRE: [i32; 2] = [128, 96];
        const REACH: u32 = 10;

        let Some(touch) = touch else {
            return false;
        };
        let [x, y] = place.position;
        let centre = [CENTRE[0] + x, CENTRE[1] - y];
        let is_clear = alpha(self.depth - place.layer * LAYER_DEPTH, LAYER_DEPTH)
            .is_some_and(|alpha| alpha > CLEAR);

        is_clear && (0..2).all(|axis| touch[axis].abs_diff(centre[axis]) < REACH)
    }

    fn landmark_signs(&self, data: &GameData, world: &World) -> Vec<Sign> {
        const REACH: i32 = 0x1000;
        const LAYER_UNITS: i32 = 0x20;
        const START: i32 = 0x10;

        let landmarks = self.landmarks.iter().enumerate();
        landmarks
            .filter_map(|(index, row)| {
                let landmark = world.landmark(data, *row);
                let z = self.depth + (START - landmark.layer * LAYER_UNITS) * UNIT;
                let [x, y] = landmark.position.map(|value| value * UNIT);

                Some(Sign {
                    symbol: Symbol::Landmark(index),
                    position: [x, y, z],
                    alpha: alpha(z, REACH)?,
                    group: group(index, 2),
                })
            })
            .collect()
    }

    /// The original draws the fleet once for each place.
    fn fleet_sign(&mut self) -> Option<Sign> {
        let [x, y, z] = self.fleet;
        let z = self.depth - z / 4 * UNIT;
        let alpha = alpha(z, LAYER_DEPTH)?;
        self.fleet_age += 1;

        Some(Sign {
            symbol: Symbol::Fleet(self.fleet_age),
            position: [x * UNIT, y * UNIT, z],
            alpha,
            group: 0,
        })
    }

    fn place_sign(
        &mut self,
        place: &Place,
        is_near: bool,
        is_end: bool,
        picked: Option<i32>,
    ) -> Option<Sign> {
        let position = self.position(place);
        let alpha = alpha(position[2], LAYER_DEPTH)?;
        let is_gate = place.is_gate;

        let symbol = if !is_near {
            Symbol::Remote { is_gate }
        } else if is_end {
            let age = &mut self.end_ages[usize::from(is_gate)];
            *age = if picked.is_some() { 0 } else { *age + 1 };
            Symbol::End { is_gate, age: *age }
        } else {
            Symbol::Near { is_gate }
        };

        Some(Sign {
            symbol,
            position,
            alpha,
            group: group(self.sheets.len(), 3),
        })
    }

    fn name_sign(&self, place: &Place, index: usize) -> Option<Sign> {
        const REACH: i32 = 0x1000;

        let position = self.position(place);
        Some(Sign {
            symbol: Symbol::Name(index),
            position,
            alpha: alpha(position[2], REACH)?,
            group: group(self.sheets.len(), 2),
        })
    }

    fn position(&self, place: &Place) -> [i32; 3] {
        let [x, y] = place.position.map(|value| value * UNIT);
        [x, y, self.depth - place.layer * LAYER_DEPTH]
    }

    /// Puts lights along the connections of a place with later ones.
    fn connect(&mut self, data: &GameData, world: &mut World, row: i32, place: &Place) {
        const REACH: u32 = 0x4000;
        const ON_ROUTE: usize = 7;
        const AT_END: usize = 2;
        const ELSEWHERE: usize = 5;

        for linked in place.links {
            let other = world.place(data, linked);
            if linked <= row || other.situation != Situation::Open {
                continue;
            }

            let route = &world.route;
            let end = route.end();
            let leads_on = |far: i32| !route.places().contains(&far);
            let effect = if route.connects(row, linked) {
                ON_ROUTE
            } else if linked == end && leads_on(row) || row == end && leads_on(linked) {
                AT_END
            } else {
                ELSEWHERE
            };

            let mut position = self.position(place);
            let way = self.way(place, &other);
            for _ in 0..way.count {
                for (value, whole) in position.iter_mut().zip(way.whole) {
                    *value += whole / way.count;
                }
                if (position[2] + FOCUS).unsigned_abs() < REACH {
                    self.light(data, world, effect, position);
                }
            }
        }
    }

    /// Sends lights from the end of the route to where it can go on.
    fn point_out(&mut self, data: &GameData, world: &mut World) {
        const EFFECT: usize = 3;

        let end = world.place(data, world.route.end());
        for linked in end.links {
            let other = world.place(data, linked);
            let is_known = linked == 0 || world.route.places().contains(&linked);
            if is_known || other.situation != Situation::Open {
                continue;
            }

            let way = self.way(&end, &other);
            if way.count == 0 {
                continue;
            }

            let step = world.clock.cast_signed() % way.count;
            let mut position = self.position(&end);
            for (value, whole) in position.iter_mut().zip(way.whole) {
                *value += step * whole / way.count;
            }
            self.light(data, world, EFFECT, position);
        }
    }

    fn way(&self, from: &Place, to: &Place) -> Way {
        let [from, to] = [from, to].map(|place| self.position(place));

        Way {
            whole: [0, 1, 2].map(|axis| to[axis] - from[axis]),
            count: distance(from, to) / LIGHT_SPACING,
        }
    }

    fn light(&mut self, data: &GameData, world: &mut World, effect: usize, position: [i32; 3]) {
        let burst = Burst {
            effect,
            owner: None,
            position,
            angles: [0; 2],
            repeats: None,
            colour: None,
        };
        self.lights.start(&data.effects, burst, &mut world.dice);
    }
}

/// The way from one place on the map to another.
struct Way {
    /// Distance along each axis.
    whole: [i32; 3],
    /// Number of lights along it.
    count: i32,
}

/// A part of the lower screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    Nothing,
    Launch,
    Return,
    Deeper,
    Shallower,
}

impl Spot {
    /// Finds the part of the screen that a touch is in.
    fn at(data: &GameData, point: [i32; 2]) -> Self {
        match hit(data, "P000", 0, point) {
            1 => Self::Launch,
            2 => Self::Return,
            3 => Self::Deeper,
            4 => Self::Shallower,
            _ => Self::Nothing,
        }
    }
}

/// Returns how clearly something shows, unless it is farther from the focus than it can be.
fn alpha(z: i32, reach: i32) -> Option<u8> {
    const OPAQUE: i32 = 31;

    let away = (z + FOCUS).abs();
    if away >= reach {
        return None;
    }

    u8::try_from(OPAQUE - away * OPAQUE / reach).ok()
}

/// Returns the number of the polygons of a sign. Each layer has three.
fn group(layer: usize, first: usize) -> u8 {
    u8::try_from((layer * 3 + first) & 0x3f).unwrap_or_default()
}

/// Returns the point at a distance from another, on the line to a third.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the original calculates with small floating-point numbers"
)]
fn between(from: [i32; 3], to: [i32; 3], distance: i32, whole: i32) -> [i32; 3] {
    let share = distance as f32 / whole as f32;
    [0, 1, 2].map(|axis| (from[axis] as f32 + share * (to[axis] - from[axis]) as f32) as i32)
}

/// Returns the number of the part of the lower screen that a point is in, by a file of these.
///
/// Some of the files have several layers, for different things on the same screen.
pub(crate) fn hit(data: &GameData, name: &str, layer: usize, [x, y]: [i32; 2]) -> u8 {
    const CELL: i32 = 4;
    const ROW: i32 = 64;
    const LAYER_SIZE: usize = 0xc00;

    let cell = usize::try_from(y / CELL * ROW + x / CELL).ok();
    let cells = data.file(&format!("/data/Cg/hit/{name}.hit"));

    cell.zip(cells.ok())
        .and_then(|(cell, cells)| cells.get(layer * LAYER_SIZE + cell))
        .copied()
        .unwrap_or_default()
}

/// Sets a variable as the script engine does.
pub(crate) fn set(script: &mut ScriptState, id: usize, value: i32) {
    if let Some(variable) = script.variables.get_mut(id) {
        variable.value = i16::try_from(value.max(0)).unwrap_or(i16::MAX);
    }
}
