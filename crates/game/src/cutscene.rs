//! Cutscenes: a camera that moves among models, with events at set moments.

use perihelion_fixed::{halfway, halfway_angle, is_leap, largest_turn, stride};
use perihelion_script::CutsceneFiles;

use crate::{GameData, effects::Burst};

const KEY_SIZE: usize = 0x18;
const PLACE_SIZE: usize = 0x28;
const EVENT_SIZE: usize = 0x24;
const PLACE_LIMIT: usize = 32;

const START_EFFECT: i32 = 0;
const PLAY_EFFECT: i32 = 1;
const PLAY_RECORDING: i32 = 2;
const CHANGE_MOTION: i32 = 5;
const SPEAK: i32 = 6;

const NAME: usize = 0x18;
const BACKDROPS: &str = "P000";
const FLAGSHIP: &str = "S000";

/// Where the camera is, and where it looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraPose {
    /// Position in space.
    pub position: [i32; 3],
    /// Pitch and yaw, of which 65,536 make a turn.
    pub angles: [u16; 2],
}

impl Default for CameraPose {
    /// Returns where the camera of the dialogue scene is before its first cutscene.
    fn default() -> Self {
        Self {
            position: [-0x30ca, 0x56b8, -0x4b42],
            angles: [0x2580, 0x8d28],
        }
    }
}

impl CameraPose {
    /// Returns the pose in the middle of the second of three steps, unless that is a cut.
    fn between(path: [Self; 4]) -> Option<Self> {
        let steps = [0, 1, 2].map(|at| [path[at], path[at + 1]]);
        let moves = steps.map(|[from, to]| stride(from.position, to.position));
        let turns = steps.map(|[from, to]| largest_turn(from.angles, to.angles));
        if is_leap(moves) || is_leap(turns) {
            return None;
        }

        let [from, to] = steps[1];
        Some(Self {
            position: [0, 1, 2].map(|axis| halfway(from.position[axis], to.position[axis])),
            angles: [0, 1].map(|axis| halfway_angle(from.angles[axis], to.angles[axis])),
        })
    }
}

/// A moment at which the camera has a known pose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Key {
    time: i32,
    position: [i32; 3],
    angles: [i32; 2],
}

/// Something that happens at a set moment of a cutscene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Event {
    time: i32,
    kind: i32,
    values: [i32; 7],
}

/// What a cutscene asks for at one of its moments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cue {
    /// An effect that is seen.
    Burst(Burst),
    /// A sound effect.
    Effect(i32),
    Recording(i32),
}

/// What happens around a ship during an event of a battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Happening {
    /// An effect that is seen.
    Effect {
        /// Number of the effect.
        effect: usize,
        /// Where it starts, from the middle of the ship.
        offset: [i32; 3],
        /// Pitch and yaw, from the direction of the ship.
        angles: [i32; 2],
    },
    /// A sound that comes from the ship.
    Sound(i32),
    Recording(i32),
    /// Something that one of the crew says.
    Voice {
        /// Number of their post.
        post: i32,
        /// Number of the words.
        number: i32,
    },
}

/// Pictures of the region of space in which the game takes place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Area {
    /// Numbers of the two models that surround the camera.
    pub backdrops: [u32; 2],
    /// How fast each of them moves.
    pub speeds: [usize; 2],
    /// Colours of highlights, from the darkest to the brightest.
    pub highlights: [u16; 32],
    /// Light on what is in space.
    pub light: Light,
    /// Light on what is outside of a space port, besides the port's own.
    pub port_light: Light,
    /// Lights in the cockpit. The direction of the first is not fixed, and the second is dark
    /// except when a hit shakes the cockpit.
    pub cockpit_lights: [Light; 2],
    /// Number of the effect that shows movement, and the time between two chances for it.
    pub effect: [u32; 2],
}

/// A light that comes from far away.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Light {
    /// Where it shines to, where 512 stands for one.
    pub direction: [i16; 3],
    /// Its colour, with five bits for each component.
    pub colour: u16,
}

impl Light {
    /// Creates a light from a direction in which 4096 stands for one, and a colour.
    pub fn new(direction: [i32; 3], [red, green, blue]: [i32; 3]) -> Self {
        Self {
            // The hardware takes ten bits.
            direction: direction.map(|part| (part << 3) as i16 >> 6),
            colour: (red | green << 5 | blue << 10) as u16,
        }
    }
}

impl Area {
    /// Loads an area by number.
    pub(crate) fn load(data: &GameData, id: i32) -> Option<Self> {
        Self::parse(data.file(&format!("/data/Config/AREA{id:03}.dat")).ok()?)
    }

    /// Reads an area from its file.
    pub fn parse(file: &[u8]) -> Option<Self> {
        const HIGHLIGHTS: usize = 0x10;
        const LIGHT: usize = 0x50;
        const PORT_LIGHT: usize = 0x68;
        const COCKPIT_LIGHTS: usize = 0x8c;

        let [first, second, effect, speeds] = numbers(file)?;
        let highlights = file.get(HIGHLIGHTS..)?.as_chunks().0.first_chunk()?;
        let [x, y, z, red, green, blue] = numbers(file.get(LIGHT..)?)?;
        let port: [i32; 6] = numbers(file.get(PORT_LIGHT..)?)?;
        let [
            first_red,
            first_green,
            first_blue,
            second_x,
            second_y,
            second_z,
            second_red,
            second_green,
            second_blue,
        ] = numbers(file.get(COCKPIT_LIGHTS..)?)?;
        let speed = |shift: i32| usize::try_from(speeds >> shift & 7).unwrap_or_default();

        Some(Self {
            backdrops: [first, second].map(i32::cast_unsigned),
            speeds: [speed(0), speed(3)],
            highlights: highlights.map(u16::from_le_bytes),
            light: Light::new([x, y, z], [red, green, blue]),
            port_light: Light::new([port[0], port[1], port[2]], [port[3], port[4], port[5]]),
            cockpit_lights: [
                Light::new([0; 3], [first_red, first_green, first_blue]),
                Light::new(
                    [second_x, second_y, second_z],
                    [second_red, second_green, second_blue],
                ),
            ],
            effect: [effect & 0xffff, effect >> 16 & 0xffff].map(i32::cast_unsigned),
        })
    }
}

/// A model that takes part in a cutscene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    /// Name of its files.
    pub name: String,
    /// Where it stands.
    pub position: [i32; 3],
    /// The direction in which it faces, of which 65,536 make a turn.
    pub angle: u16,
    /// Whether it has motions.
    pub moves: bool,
    /// Number of its current motion. It keeps still until an event gives it one.
    pub motion: Option<usize>,
    /// Steps of the motion that have passed.
    pub age: u32,
}

/// What a cutscene looks for when it starts.
#[derive(Debug, Clone, Copy, Default)]
pub struct Setting {
    /// The region of space.
    pub area: Area,
    /// Type of the player's flagship, if there is one.
    pub flagship: Option<i32>,
}

/// A cutscene that plays.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cutscene {
    /// Steps that have passed.
    pub time: i32,
    /// Steps that had passed at the start.
    start: i32,
    /// Models in it, in the order in which they are drawn.
    pub actors: Vec<Actor>,
    /// Numbers of the models that surround the camera, if it takes place in space.
    pub backdrops: Option<[u32; 2]>,
    /// Position, pitch, and yaw of everyone in the file, also of those who are left out.
    places: Vec<([i32; 3], [i32; 2])>,
    keys: Vec<Key>,
    key: usize,
    /// Where the camera was at the last step, and where it is.
    path: [Option<CameraPose>; 2],
    events: Vec<Event>,
}

impl Cutscene {
    /// Loads a cutscene.
    pub(crate) fn load(data: &GameData, files: CutsceneFiles, setting: &Setting) -> Self {
        // The camera needs its first record even if that has no time.
        let records = |id: Option<i32>, prefix: &str, suffix: &str, size: usize, needed: usize| {
            let path = format!("/data/Cg/Scene/{prefix}{:05}.{suffix}", id?);
            let file = data.file(&path).ok()?;
            Some(
                file.chunks_exact(size)
                    .enumerate()
                    .take_while(move |(index, record)| {
                        *index < needed || numbers::<1>(record).is_some_and(|[time]| time != 0)
                    })
                    .map(|(_, record)| record),
            )
        };

        let mut scene = Self {
            time: 1,
            start: 1,
            keys: records(files.camera, "CAM", "cam", KEY_SIZE, 1)
                .into_iter()
                .flatten()
                .filter_map(numbers)
                .map(|[time, x, y, z, pitch, yaw]| Key {
                    time,
                    position: [x, y, z],
                    angles: [pitch, yaw],
                })
                .collect(),
            events: records(files.events, "EVEFF", "eve", EVENT_SIZE, 0)
                .into_iter()
                .flatten()
                .filter_map(numbers)
                .map(|[time, kind, a, b, x, y, z, pitch, yaw]| Event {
                    time,
                    kind,
                    values: [a, b, x, y, z, pitch, yaw],
                })
                .collect(),
            ..Self::default()
        };

        let cast: Vec<_> = records(files.cast, "MPOS", "pos", PLACE_SIZE, 0)
            .into_iter()
            .flatten()
            .take(PLACE_LIMIT)
            .collect();
        scene.places = cast
            .iter()
            .filter_map(|record| numbers(record))
            .map(|[_, x, y, z, pitch, yaw]| ([x, y, z], [pitch, yaw]))
            .collect();
        scene.assemble(data, &cast, setting);

        scene
    }

    /// Loads the path of the camera around a flagship before a battle.
    pub(crate) fn preview(data: &GameData, ship: i32) -> Self {
        const FIRST_FILE: i32 = 40_500;

        let files = CutsceneFiles {
            camera: Some(FIRST_FILE + ship),
            events: None,
            cast: None,
        };
        Self::load_from_zero(data, files)
    }

    /// Loads a cutscene without models, whose first step has the number one.
    pub(crate) fn load_from_zero(data: &GameData, files: CutsceneFiles) -> Self {
        Self {
            time: 0,
            start: 0,
            ..Self::load(data, files, &Setting::default())
        }
    }

    /// Returns how many steps the events in a file take, which only those of a battle say.
    pub(crate) fn length(data: &GameData, events: i32) -> Option<i32> {
        const LENGTH: usize = 0x0c;

        let file = data
            .file(&format!("/data/Cg/Scene/EVEFF{events:05}.eve"))
            .ok()?;
        numbers(file.get(LENGTH..)?).map(|[length]| length)
    }

    /// Moves the camera on by one step along a path that repeats, and returns where it is.
    pub(crate) fn film(&mut self) -> Option<CameraPose> {
        self.play(&mut CameraPose::default(), true);
        self.path[1]
    }

    /// Finds the models that take part.
    fn assemble(&mut self, data: &GameData, cast: &[&[u8]], setting: &Setting) {
        for record in cast {
            let name = match name(record) {
                BACKDROPS => {
                    self.backdrops = Some(setting.area.backdrops);
                    continue;
                }
                FLAGSHIP => match setting.flagship {
                    Some(id) => format!("S{id:03}"),
                    None => continue,
                },
                name => name.to_owned(),
            };

            let exists = |path: String| data.file(&path).is_ok();
            if !exists(format!("/data/Cg/Model/{name}.mdl")) {
                continue;
            }

            // Models that are left out do not take their places with them.
            let Some((position, [_, angle])) = self.places.get(self.actors.len()) else {
                continue;
            };

            self.actors.push(Actor {
                moves: exists(format!("/data/Cg/Motion/{name}.mot")),
                name,
                position: *position,
                angle: *angle as u16,
                motion: None,
                age: 0,
            });
        }
    }

    /// Returns where the camera is halfway to the next step.
    ///
    /// There is nothing between two shots, and nothing before the first step.
    pub fn camera_ahead(&self) -> Option<CameraPose> {
        let now = self.path[1]?;
        let before = self.path[0].unwrap_or(now);
        let (key, next) = self.pose(self.key, self.time + 1)?;
        let (_, after) = self.pose(key, self.time + 2)?;

        CameraPose::between([before, now, next, after])
    }

    /// Finds the camera at a time, and the number of the key that it has passed last.
    fn pose(&self, last: usize, time: i32) -> Option<(usize, CameraPose)> {
        let reached = self
            .keys
            .iter()
            .take_while(|key| key.time != 0)
            .position(|key| key.time == time);
        let index = reached.unwrap_or(last);
        let key = self.keys.get(index)?;

        let next = self.keys.get(index + 1).unwrap_or(key);
        let elapsed = time - key.time;
        let span = (next.time - key.time).max(1);
        let part = |distance: i32| distance.wrapping_mul(elapsed) / span;

        let pose = CameraPose {
            position: [0, 1, 2]
                .map(|axis| key.position[axis] + part(next.position[axis] - key.position[axis])),
            angles: [0, 1].map(|axis| {
                let [from, to] = [key.angles[axis], next.angles[axis]];
                let turn = if next.time == key.time {
                    0
                } else {
                    part(turn(from, to))
                };
                (from + turn) as u16
            }),
        };

        Some((index, pose))
    }

    /// Moves the cutscene on by one step, and the camera with it.
    ///
    /// One that `repeats` starts again at its end.
    pub(crate) fn play(&mut self, camera: &mut CameraPose, repeats: bool) -> Option<Cue> {
        self.time += 1;
        let pose;
        (self.key, pose) = self.pose(self.key, self.time)?;

        let is_last = self.keys.get(self.key + 1).is_none_or(|key| key.time == 0);
        if repeats && is_last {
            self.key = 0;
            self.time = self.start;
        } else {
            self.path = [self.path[1], Some(pose)];
            *camera = pose;
        }

        // Of several events at one moment, only the first happens.
        let event = *self.events.iter().find(|event| event.time == self.time)?;
        let owner = usize::try_from(event.values[0]).ok();

        match event.kind {
            START_EFFECT => return self.burst(event.values, owner).map(Cue::Burst),
            PLAY_EFFECT => return Some(Cue::Effect(event.values[1])),
            PLAY_RECORDING => return Some(Cue::Recording(event.values[1])),
            CHANGE_MOTION => {
                if let Some(actor) = owner.and_then(|owner| self.actors.get_mut(owner)) {
                    actor.motion = usize::try_from(event.values[1]).ok();
                    actor.age = 0;
                }
            }
            _ => {}
        }

        None
    }

    /// Goes on by one step, and returns where the camera moves to. It stays before its last key.
    pub(crate) fn roll(&mut self) -> Option<CameraPose> {
        self.time += 1;
        let pose;
        (self.key, pose) = self.pose(self.key, self.time)?;

        let next = self.keys.get(self.key + 1)?;
        (next.time != 0).then_some(pose)
    }

    /// Returns what happens at this step around the ship that an event shows.
    pub(crate) fn happening(&self) -> Option<Happening> {
        let event = self.events.iter().find(|event| event.time == self.time)?;
        let [first, number, x, y, z, pitch, yaw] = event.values;

        match event.kind {
            START_EFFECT => Some(Happening::Effect {
                effect: usize::try_from(number).ok()?,
                offset: [x, y, z],
                angles: [pitch, yaw],
            }),
            PLAY_EFFECT => Some(Happening::Sound(number)),
            PLAY_RECORDING => Some(Happening::Recording(number)),
            SPEAK => Some(Happening::Voice {
                post: first,
                number,
            }),
            _ => None,
        }
    }

    /// Returns the effect that an event starts at one of the places.
    fn burst(&self, values: [i32; 7], owner: Option<usize>) -> Option<Burst> {
        const LAST_ANGLE: i32 = 0xffff;

        let [_, effect, x, y, z, pitch, yaw] = values;
        let (start, angles) = owner
            .and_then(|owner| self.places.get(owner).copied())
            .unwrap_or_default();

        // Angles past either end of the range become the other end.
        let angles = [pitch + angles[0], yaw + angles[1]].map(|angle| match angle {
            ..0 => LAST_ANGLE,
            0..=LAST_ANGLE => angle,
            _ => 0,
        });

        Some(Burst {
            effect: usize::try_from(effect).ok()?,
            owner,
            position: [x + start[0], y + start[1], z + start[2]],
            angles: angles.map(|angle| angle as u16),
            repeats: None,
            colour: None,
        })
    }
}

/// Returns the shortest way from one angle to another.
const fn turn(from: i32, to: i32) -> i32 {
    let back = from.wrapping_sub(to) & 0xffff;

    // The original turns one unit less than it should when it turns forwards.
    if back < 0x7fff { -back } else { 0xffff - back }
}

/// Reads the words at the start of a record.
pub(crate) fn numbers<const COUNT: usize>(record: &[u8]) -> Option<[i32; COUNT]> {
    let words = record.as_chunks().0.first_chunk::<COUNT>()?;
    Some(words.map(i32::from_le_bytes))
}

/// Reads the name of a model.
fn name(record: &[u8]) -> &str {
    let name = &record[NAME..];
    let end = name.iter().position(|byte| *byte == 0);
    str::from_utf8(&name[..end.unwrap_or(name.len())]).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::turn;

    #[test]
    fn turns_the_short_way() {
        assert_eq!(turn(0x1000, 0x0800), -0x0800);
        assert_eq!(turn(0x0100, 0xff00), -0x0200);
        assert_eq!(turn(0xff00, 0x0100), 0x01ff);
    }
}
