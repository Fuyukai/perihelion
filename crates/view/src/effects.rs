use std::hash::{DefaultHasher, Hash, Hasher};

use perihelion_fixed::dot;
use perihelion_game::{Effects, Particle};
use perihelion_graphics::{Camera, Command, Model, Shape, Skin};

/// Squared distance from which most particles are not drawn.
const FAR: i32 = 0x1f_ffff;

/// The models that hold the shapes of particles.
#[derive(Debug)]
pub struct EffectView {
    /// The first of them also has the colours and the texture of the others. Scenes can
    /// do without some of them.
    pub sets: Vec<Option<Model>>,
    /// Where that texture is.
    pub skin: Skin,
    /// Whether effects start in every step, and always in the same places on the screen.
    pub restarts: bool,
}

impl EffectView {
    /// Adds the commands that draw effects, the farthest particle first.
    pub fn draw(&self, effects: &Effects, camera: &Camera, commands: &mut Vec<Command>) {
        let mut particles: Vec<_> = effects
            .particles()
            .map(|(place, particle)| {
                let position = particle.position;
                let line = [0, 1, 2].map(|axis| position[axis] - camera.eye[axis]);
                (dot(line, line), place, position, particle)
            })
            .filter(|(distance, .., particle)| particle.is_far_visible() || *distance < FAR)
            .collect();
        sort(&mut particles, |(one, ..), (other, ..)| {
            other.wrapping_sub(*one)
        });

        for (_, place, position, particle) in particles {
            let set = |set: usize| self.sets.get(set).and_then(Option::as_ref);
            let Some((model, looks)) = set(particle.set).zip(set(0)) else {
                continue;
            };

            let shape = Shape {
                name: Some(self.name(place, particle)),
                index: particle.shape,
                position,
                angles: particle.angles,
                attributes: attributes(place, particle),
                colour: particle.colour(),
            };
            model.draw_shape(&shape, looks, self.skin, camera, commands);
        }
    }

    /// Returns a name by which a particle is known again in the next step.
    ///
    /// The number of its place is not enough, because others take that once it is free.
    fn name(&self, place: usize, particle: &Particle) -> u64 {
        let (effect, [x, y, z]) = particle.origin();
        let start = if self.restarts {
            (None, [x, y, 0])
        } else {
            (Some(place), [x, y, z])
        };

        let mut name = DefaultHasher::new();
        (effect, particle.set, particle.shape, start).hash(&mut name);
        name.finish()
    }
}

/// Returns the attributes of a particle's polygons.
fn attributes(place: usize, particle: &Particle) -> u32 {
    /// Seen from both sides, with fog, and unlit.
    const COMMON: u32 = 0x88c0;
    const NUMBER_COUNT: usize = 60;

    let number = (place % NUMBER_COUNT + 1) as u32;
    let alpha = (particle.brightness >> 4).clamp(1, 30).cast_unsigned();

    COMMON | number << 24 | u32::from(alpha) << 16
}

/// Sorts like the original, which matters for the order of equal items.
///
/// `compare` returns a positive number if its arguments are in the wrong order.
fn sort<Item>(items: &mut [Item], compare: fn(&Item, &Item) -> i32) {
    let count = items.len();
    if count < 2 {
        return;
    }
    if count == 2 {
        if compare(&items[0], &items[1]) > 0 {
            items.swap(0, 1);
        }
        return;
    }

    items.swap(0, (count - 1) / 2);
    let [mut low, mut high] = [1, count - 1];
    loop {
        while low < count - 1 && compare(&items[low], &items[0]) < 0 {
            low += 1;
        }
        while compare(&items[high], &items[0]) > 0 {
            high -= 1;
        }
        if high <= low {
            break;
        }

        items.swap(low, high);
        low += 1;
        high -= 1;
        if low > high {
            break;
        }
    }
    items.swap(0, high);

    let (before, after) = items.split_at_mut(high);
    sort(before, compare);
    sort(&mut after[1..], compare);
}
