use perihelion_fixed::sine_cosine;
use perihelion_graphics::{Skin, TextureMemory};

/// Colours that take each other's place in turn.
#[derive(Debug, Clone, Copy)]
struct Wheel {
    first: usize,
    count: usize,
    /// Number of times that the clock is halved.
    halvings: u32,
}

/// Two colours that get brighter and darker.
#[derive(Debug, Clone, Copy)]
struct Pulse {
    first: usize,
    start: u32,
    speed: u32,
    reach: i32,
}

/// A texture whose colours change all the time.
#[derive(Debug, Clone)]
pub struct Glimmer {
    /// Where the colours are in memory.
    start: usize,
    original: Vec<u16>,
    wheels: Vec<Wheel>,
    pulses: Vec<Pulse>,
}

impl Glimmer {
    /// Returns the lights on a ship.
    pub fn ship(memory: &TextureMemory, skin: Skin) -> Self {
        let wheels = [[2, 14, 0], [16, 16, 0], [32, 6, 0]];
        let pulses = vec![
            Pulse {
                first: 48,
                start: 0,
                speed: 0x1000,
                reach: 16,
            },
            Pulse {
                first: 50,
                start: 8,
                speed: 0x800,
                reach: 8,
            },
        ];

        Self::new(memory, skin, &wheels, pulses)
    }

    /// Returns the instruments in a cockpit.
    pub fn cockpit(memory: &TextureMemory, skin: Skin) -> Self {
        let wheels = [[6, 10, 1], [16, 8, 1], [24, 8, 1]];

        Self::new(memory, skin, &wheels, Self::lamps())
    }

    /// Returns two lamps that take turns.
    fn lamps() -> Vec<Pulse> {
        let lamp = |(first, start)| Pulse {
            first,
            start,
            speed: 0x1000,
            reach: 16,
        };

        [(2, 0), (4, 0x8000)].map(lamp).to_vec()
    }

    /// Returns the lights in the room of a melee.
    pub fn room(memory: &TextureMemory, skin: Skin) -> Self {
        Self::new(memory, skin, &[], Self::lamps())
    }

    /// Returns the glow of shots and explosions.
    pub fn effects(memory: &TextureMemory, skin: Skin) -> Self {
        let wheels = [[16, 10, 0], [26, 6, 0], [32, 8, 1], [40, 8, 0]];

        Self::new(memory, skin, &wheels, Vec::new())
    }

    fn new(memory: &TextureMemory, skin: Skin, wheels: &[[usize; 3]], pulses: Vec<Pulse>) -> Self {
        const COLOUR_COUNT: usize = 52;

        let start = skin.colours();
        let original = memory.palettes[start..].as_chunks().0;

        Self {
            start,
            original: original
                .iter()
                .take(COLOUR_COUNT)
                .map(|bytes| u16::from_le_bytes(*bytes))
                .collect(),
            wheels: wheels
                .iter()
                .map(|[first, count, halvings]| Wheel {
                    first: *first,
                    count: *count,
                    halvings: *halvings as u32,
                })
                .collect(),
            pulses,
        }
    }

    /// Puts the colours of a moment in memory, or the original ones without a clock.
    pub fn show(&self, memory: &mut TextureMemory, clock: Option<u32>) {
        let mut colours = self.original.clone();

        for Wheel {
            first,
            count,
            halvings,
        } in &self.wheels
        {
            let turned = clock.map_or(0, |clock| clock >> halvings) as usize;
            if let Some(part) = colours.get_mut(*first..first + count) {
                part.rotate_left(turned % count);
            }
        }
        for pulse in &self.pulses {
            let change = clock.map_or(0, |clock| pulse.change(clock));
            for colour in colours.iter_mut().skip(pulse.first).take(2) {
                *colour = brighten(*colour, change);
            }
        }

        let places = memory.palettes[self.start..].as_chunks_mut().0;
        for (place, colour) in places.iter_mut().zip(colours) {
            *place = colour.to_le_bytes();
        }
    }
}

impl Pulse {
    fn change(self, clock: u32) -> i32 {
        let angle = clock.wrapping_mul(self.speed).wrapping_add(self.start);
        let [sine, _] = sine_cosine(angle as u16);
        (self.reach * sine) >> 12
    }
}

/// Changes the brightness of a colour, which has five bits for each component.
fn brighten(colour: u16, change: i32) -> u16 {
    [0, 5, 10].into_iter().fold(0, |sum, shift| {
        let component = i32::from(colour >> shift & 31) + change;
        sum | (component.clamp(0, 31) as u16) << shift
    })
}
