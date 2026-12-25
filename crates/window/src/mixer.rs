use std::sync::Arc;

use perihelion_rom::Rom;
use perihelion_sound::{ArchiveError, Resampler, Speaker};

use crate::Order;

/// Samples that the game's rate gives at once.
const BLOCK: usize = 64;

/// Turns orders into samples for a sound output.
pub struct Mixer {
    speaker: Speaker,
    resampler: Resampler,
    block: [[i16; 2]; BLOCK],
    /// The next sample in the block.
    place: usize,
    is_running: bool,
    volume: f32,
}

impl Mixer {
    /// Opens the sounds of a ROM, for an output with a number of samples per second.
    pub fn new(rom: Arc<Rom>, rate: u32) -> Result<Self, ArchiveError> {
        Ok(Self {
            speaker: Speaker::new(rom)?,
            resampler: Resampler::new(rate),
            block: [[0; 2]; BLOCK],
            place: BLOCK,
            is_running: false,
            volume: 1.0,
        })
    }

    /// Returns whether there is anything to play.
    pub const fn is_running(&self) -> bool {
        self.is_running
    }

    /// Carries out an order.
    pub fn obey(&mut self, order: Order) {
        match order {
            Order::Request(request) => self.speaker.ask(&request),
            Order::Run(runs) => self.is_running = runs,
            Order::Volume(volume) => self.volume = volume,
        }
    }

    /// Returns the next samples for the left and the right.
    pub fn play(&mut self, count: usize) -> Vec<[f32; 2]> {
        let Self {
            speaker,
            resampler,
            block,
            place,
            volume,
            ..
        } = self;

        let samples = (0..count).map(|_| {
            let sample = resampler.next(|| {
                if *place == BLOCK {
                    speaker.play(block);
                    *place = 0;
                }
                *place += 1;
                block[*place - 1]
            });
            sample.map(|side| (side * *volume).clamp(-1.0, 1.0))
        });
        samples.collect()
    }
}
