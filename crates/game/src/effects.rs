//! Effects: short-lived shapes that fly through a cutscene, such as flames and sparks.

use perihelion_fixed::sine_cosine;
use perihelion_rom::{Rom, RomError};
use serde::{Deserialize, Serialize};

const ROW_SIZE: usize = 60;
const TEMPLATE_COUNT: usize = 512;
/// The most particles that can exist at once in a cutscene.
const CUTSCENE_LIMIT: usize = 150;

const FULL_BRIGHTNESS: i16 = 0x1e0;

/// Makes the position along each axis random.
const SCATTERS: [u32; 3] = [0x100, 0x200, 0x400];
/// Makes the pitch and the yaw random.
const SWERVES: [u32; 2] = [0x800, 0x1000];
/// Followers start where the particle is, and not where it started.
const FROM_POSITION: u32 = 0x2000;
/// Followers start in the direction of the particle.
const FROM_ANGLES: u32 = 0x4000;
/// The particle flies its path backwards.
const REVERSED: u32 = 0x8000;
/// The particle does not move along with the model that it belongs to.
const INDEPENDENT: u32 = 0x1_0000;
/// The particle is drawn at any distance.
const FAR_VISIBLE: u32 = 0x2_0000;

/// A source of random numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dice {
    /// Current state.
    pub state: u64,
}

impl Dice {
    const fn turn(&mut self) {
        self.state = self
            .state
            .wrapping_mul(0x5d58_8b65_6c07_8965)
            .wrapping_add(0x26_9ec3);
    }

    /// Returns true half of the time.
    pub(crate) const fn flip(&mut self) -> bool {
        self.turn();
        self.state.cast_signed() < 0
    }

    /// Returns a random number from zero up to a limit, which it does not reach.
    pub(crate) fn below(&mut self, limit: u32) -> u32 {
        self.turn();
        (((self.state >> 32) * u64::from(limit)) >> 32) as u32
    }

    /// Returns a random number between plus and minus half of a limit.
    fn throw(&mut self, limit: u32) -> i32 {
        self.turn();

        // The original does not scale the number if the limit is zero.
        let factor = if limit == 0 { 1 << 32 } else { limit.into() };
        let value = ((self.state >> 32) * factor) >> 32;

        (value as u32).wrapping_sub(limit >> 1).cast_signed()
    }
}

/// A particle as the effect file describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Template {
    shape: [u8; 2],
    flags: u32,
    repeats: i8,
    trigger: i8,
    follower: usize,
    offset: [i32; 3],
    angles: [u16; 2],
    speed: i32,
    acceleration: i32,
    life: u8,
    fade_in: [i16; 2],
    fade_out: u8,
}

/// Effects that scenes can start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EffectTable {
    effects: Vec<Vec<Template>>,
}

impl EffectTable {
    /// Loads a file of effects, or returns nothing if a file is damaged.
    ///
    /// Their shapes are in five models with consecutive numbers.
    pub(crate) fn load(
        rom: &Rom,
        name: &str,
        first_model: usize,
    ) -> Result<Option<Self>, RomError> {
        const SHAPE_COUNT: usize = 0x34;
        const MODEL_COUNT: usize = 5;

        let mut shapes = Vec::new();
        for number in first_model..first_model + MODEL_COUNT {
            let model = rom.file(&format!("/data/Cg/Model/E{number:03}.mdl"))?;
            shapes.push(word(model, SHAPE_COUNT).unwrap_or_default() as usize);
        }

        Ok(Self::parse(
            rom.file(&format!("/data/Cg/Effect/{name}.xef"))?,
            &shapes,
        ))
    }

    /// Reads the effect file. `shapes` are the numbers of shapes in each set.
    fn parse(file: &[u8], shapes: &[usize]) -> Option<Self> {
        let effect = |index: usize| {
            let count = word(file, index * 8)? as usize;
            let start = word(file, index * 8 + 4)? as usize;
            let rows = file.get(start..start + count * ROW_SIZE)?;

            // The original looks for a place in vain once a shape does not exist.
            let templates = rows
                .as_chunks::<ROW_SIZE>()
                .0
                .iter()
                .map(|row| Template::parse(row))
                .take_while(|row| {
                    let [set, shape] = row.shape.map(usize::from);
                    shapes.get(set).is_some_and(|count| shape < *count)
                })
                .collect();
            Some(templates)
        };

        Some(Self {
            effects: (0..TEMPLATE_COUNT).map(effect).collect::<Option<_>>()?,
        })
    }
}

impl Template {
    fn parse(row: &[u8]) -> Self {
        let word = |index: usize| {
            let bytes = &row[index * 4..index * 4 + 4];
            i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
        };
        let halves = |index: usize| [word(index) as u16, (word(index) >> 16) as u16];
        let [yaw, pitch] = halves(9);
        let life = (word(12) as u8).wrapping_add(1);

        Self {
            shape: [word(0) as u8, word(1) as u8],
            flags: word(2).cast_unsigned(),
            repeats: word(3) as i8,
            trigger: word(4) as i8,
            follower: word(5) as u16 as usize,
            offset: [word(6), word(7), word(8)],
            angles: [pitch, yaw],
            speed: word(10),
            acceleration: word(11),
            life,
            fade_in: halves(13).map(u16::cast_signed),
            fade_out: life.wrapping_sub(word(14) as u8),
        }
    }

    /// Returns how far from its start a particle appears, before chance moves it.
    fn displacement(&self, angles: [u16; 2]) -> [i32; 3] {
        const BACK: u16 = 0x8000;

        let [x, y, z] = self.offset;
        match angles {
            [0, 0] => return self.offset,
            [0, BACK] => return [x, y, z.wrapping_neg()],
            _ => {}
        }

        let [[rise, level], [across, along]] = angles.map(sine_cosine);
        [
            x.wrapping_mul((across + level) >> 1) >> 12,
            y.wrapping_mul(rise) >> 12,
            z.wrapping_mul((along + level) >> 1) >> 12,
        ]
    }
}

/// Where and how an effect starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Burst {
    /// Number of the effect.
    pub effect: usize,
    /// Number of the model that it belongs to, if there is one.
    pub owner: Option<usize>,
    /// Position in space.
    pub position: [i32; 3],
    /// Pitch and yaw.
    pub angles: [u16; 2],
    /// How many times it starts another, if that is not as the file says.
    pub repeats: Option<i8>,
    /// Another colour for its shapes, which then stay where they are.
    pub colour: Option<u16>,
}

/// A shape that flies through a cutscene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Particle {
    /// Number of the set that its shape is in.
    pub set: usize,
    /// Number of its shape in the set. Its colours have the same number.
    pub shape: usize,
    /// Position in space.
    pub position: [i32; 3],
    /// Pitch and yaw, of which 65,536 make a turn.
    pub angles: [u16; 2],
    /// Brightness, in sixteenths of the smallest step that shows.
    pub brightness: i16,
    burst: Burst,
    follower: usize,
    trigger: i8,
    repeats: i8,
    flags: u32,
    velocity: [i32; 3],
    acceleration: [i32; 3],
    /// How far the model that it belongs to has carried it.
    drift: i32,
    /// Steps that remain.
    life: u8,
    age: u8,
    fade_in: [i16; 2],
    fade_out: u8,
}

impl Particle {
    fn new(template: &Template, burst: Burst, dice: &mut Dice) -> Self {
        let Template {
            flags,
            life,
            fade_in,
            fade_out,
            ..
        } = *template;

        let mut chance = |flag: u32, limit: u32| {
            if flags & flag == 0 {
                0
            } else {
                dice.throw(limit)
            }
        };
        let scatter = SCATTERS.map(|flag| chance(flag, (flags & 15) * 0x1000));
        let swerve = SWERVES.map(|flag| chance(flag, (flags >> 4 & 15) * 0xfff));

        let displacement = template.displacement(burst.angles);
        let mut position = [0, 1, 2].map(|axis| {
            burst.position[axis]
                .wrapping_add(displacement[axis])
                .wrapping_add(scatter[axis])
        });
        let angles = [0, 1].map(|axis| {
            burst.angles[axis]
                .wrapping_add(template.angles[axis])
                .wrapping_add(swerve[axis] as u16)
        });

        let [[rise, level], [across, along]] = angles.map(sine_cosine);
        let direction = [(across * level) >> 12, rise, (along * level) >> 12];
        let along_path = |length: i32| match burst.colour {
            Some(_) => [0; 3],
            None => direction.map(|part| length.wrapping_mul(part) >> 12),
        };
        let mut velocity = along_path(template.speed);

        if flags & REVERSED != 0 {
            for (position, velocity) in position.iter_mut().zip(&mut velocity) {
                *position = position.wrapping_add(velocity.wrapping_mul(life.into()));
                *velocity = velocity.wrapping_neg();
            }
        }

        let [set, shape] = template.shape.map(usize::from);
        Self {
            set,
            shape,
            position,
            angles,
            brightness: if fade_in[0] == 0 { FULL_BRIGHTNESS } else { 0 },
            burst,
            follower: template.follower,
            trigger: template.trigger,
            repeats: burst.repeats.unwrap_or(template.repeats),
            flags,
            velocity,
            acceleration: along_path(template.acceleration),
            drift: 0,
            life,
            age: 0,
            fade_in,
            fade_out,
        }
    }

    /// Returns the number of the effect that it belongs to, and where that started.
    pub const fn origin(&self) -> (usize, [i32; 3]) {
        (self.burst.effect, self.burst.position)
    }

    /// Returns the colour that it has instead of its usual one, if there is one.
    pub const fn colour(&self) -> Option<u16> {
        self.burst.colour
    }

    /// Tells whether it is drawn at any distance.
    pub const fn is_far_visible(&self) -> bool {
        self.flags & FAR_VISIBLE != 0
    }

    /// Changes the brightness by one step.
    fn fade(&mut self) {
        let [duration, step] = self.fade_in;
        if self.age < duration as u8 {
            self.brightness = self.brightness.wrapping_add(step);
        }

        if self.fade_out < self.age {
            let duration = i16::from(self.life + self.age) - i16::from(self.fade_out);
            let step = FULL_BRIGHTNESS.checked_div(duration).unwrap_or_default();
            self.brightness = self.brightness.wrapping_sub(step);
        }
    }

    /// Returns the effect that it starts at this moment.
    fn follower(&self) -> Option<Burst> {
        if self.repeats == 0 || i16::from(self.trigger) != i16::from(self.age) {
            return None;
        }

        let mut burst = Burst {
            effect: self.follower,
            repeats: (self.follower == self.burst.effect).then(|| self.repeats - 1),
            ..self.burst
        };
        if self.flags & FROM_POSITION != 0 {
            burst.position = self.position;
        } else {
            burst.position[2] = burst.position[2].wrapping_add(self.drift);
        }
        if self.flags & FROM_ANGLES != 0 {
            burst.angles = self.angles;
        }

        Some(burst)
    }

    /// Moves it by one step. `carried` is how far its model has moved.
    fn fly(&mut self, carried: i32) {
        for axis in 0..3 {
            self.velocity[axis] = self.velocity[axis].wrapping_add(self.acceleration[axis]);
            self.position[axis] = self.position[axis].wrapping_add(self.velocity[axis]);
        }
        self.position[2] = self.position[2].wrapping_add(carried);
        self.drift = self.drift.wrapping_add(carried);

        self.life -= 1;
        self.age = self.age.wrapping_add(1);
    }
}

/// The effects of a scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effects {
    /// The most particles that can exist at once.
    limit: usize,
    /// Places for particles. Those without life are free.
    places: Vec<Particle>,
    /// How deep in the scene each model is, now and at the last step.
    depths: [Vec<i32>; 2],
}

impl Default for Effects {
    /// Returns the effects of a cutscene before the first one starts.
    fn default() -> Self {
        Self::with_room(CUTSCENE_LIMIT)
    }
}

impl Effects {
    /// Creates a scene without effects, which can hold a number of particles.
    pub(crate) const fn with_room(limit: usize) -> Self {
        Self {
            limit,
            places: Vec::new(),
            depths: [Vec::new(), Vec::new()],
        }
    }

    /// Iterates over the particles and the numbers of their places.
    pub fn particles(&self) -> impl Iterator<Item = (usize, &Particle)> {
        self.places
            .iter()
            .enumerate()
            .filter(|(_, particle)| particle.life != 0)
    }

    /// Removes everything.
    pub(crate) fn clear(&mut self) {
        self.places.clear();
        self.depths[1].clear();
    }

    /// Takes note of how deep in the scene the models are.
    pub(crate) fn follow(&mut self, depths: impl Iterator<Item = i32>) {
        self.depths[0] = depths.collect();
    }

    /// Starts an effect.
    pub(crate) fn start(&mut self, table: &EffectTable, burst: Burst, dice: &mut Dice) {
        // The first effect is a gap in the numbering.
        let templates = table
            .effects
            .get(burst.effect)
            .filter(|_| burst.effect != 0);
        let mut place = 0;

        for template in templates.into_iter().flatten() {
            while self.places.get(place).is_some_and(|taken| taken.life != 0) {
                place += 1;
            }
            if place == self.limit {
                return;
            }

            let particle = Particle::new(template, burst, dice);
            match self.places.get_mut(place) {
                Some(free) => *free = particle,
                None => self.places.push(particle),
            }
        }
    }

    /// Moves everything by one step, along with the models that it belongs to.
    pub(crate) fn step(&mut self, table: &EffectTable, dice: &mut Dice) {
        let [now, last] = &mut self.depths;
        let carried: Vec<_> = now
            .iter()
            .enumerate()
            .map(|(model, depth)| depth.wrapping_sub(last.get(model).copied().unwrap_or(0)))
            .collect();
        last.clone_from(now);
        self.step_by(table, dice, &carried);
    }

    /// Moves everything by one step. `carried` says how far each model has moved.
    pub(crate) fn step_by(&mut self, table: &EffectTable, dice: &mut Dice, carried: &[i32]) {
        // Followers can take later places, and then move in the same step.
        let mut place = 0;
        while let Some(particle) = self.places.get_mut(place) {
            place += 1;
            if particle.life == 0 {
                continue;
            }

            particle.fade();
            if let Some(burst) = particle.follower() {
                self.start(table, burst, dice);
            }

            let particle = &mut self.places[place - 1];
            let owner = particle
                .burst
                .owner
                .filter(|_| particle.flags & INDEPENDENT == 0);
            let carried = owner.and_then(|owner| carried.get(owner)).copied();
            particle.fly(carried.unwrap_or_default());
        }
    }
}

fn word(file: &[u8], at: usize) -> Option<u32> {
    let bytes = file.get(at..)?.first_chunk()?;
    Some(u32::from_le_bytes(*bytes))
}
