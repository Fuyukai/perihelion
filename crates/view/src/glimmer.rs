use perihelion_fixed::sine_cosine;
use perihelion_graphics::{Skin, TextureMemory};

/// Colours that take each other's place in turn.
#[derive(Debug, Clone, Copy)]
struct Wheel {
    first: usize,
    count: usize,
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
    wheels: [Wheel; 3],
    pulses: [Pulse; 2],
    /// Number of times that the clock is halved for the wheels.
    halvings: u32,
}

impl Glimmer {
    /// Returns the lights on a ship.
    pub fn ship(memory: &TextureMemory, skin: Skin) -> Self {
        let wheels = [[2, 14], [16, 16], [32, 6]];
        let pulses = [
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

        Self::new(memory, skin, wheels, pulses, 0)
    }

    /// Returns the instruments in a cockpit.
    pub fn cockpit(memory: &TextureMemory, skin: Skin) -> Self {
        let wheels = [[6, 10], [16, 8], [24, 8]];
        let pulses = [[2, 0], [4, 0x8000]].map(|[first, start]| Pulse {
            first: first as usize,
            start,
            speed: 0x1000,
            reach: 16,
        });

        Self::new(memory, skin, wheels, pulses, 1)
    }

    fn new(
        memory: &TextureMemory,
        skin: Skin,
        wheels: [[usize; 2]; 3],
        pulses: [Pulse; 2],
        halvings: u32,
    ) -> Self {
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
            wheels: wheels.map(|[first, count]| Wheel { first, count }),
            pulses,
            halvings,
        }
    }

    /// Puts the colours of a moment in memory, or the original ones without a clock.
    pub fn show(&self, memory: &mut TextureMemory, clock: Option<u32>) {
        let mut colours = self.original.clone();

        for Wheel { first, count } in self.wheels {
            let turned = clock.map_or(0, |clock| clock >> self.halvings) as usize;
            if let Some(part) = colours.get_mut(first..first + count) {
                part.rotate_left(turned % count);
            }
        }
        for pulse in self.pulses {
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
