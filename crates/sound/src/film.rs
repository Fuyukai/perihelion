//! The sound of films.

use perihelion_film::{Film, Soundtrack};

use crate::chip::TICKS_PER_SAMPLE;

/// The sound of a film at the rate of the sound chip.
#[derive(Debug, Clone)]
pub struct FilmSound {
    track: Soundtrack,
    /// Ticks of the chip's clock for each sample of the film.
    period: i32,
    /// Ticks until the next one.
    left: i32,
    sample: i16,
}

impl FilmSound {
    /// Opens the sound of a film, or returns nothing if it has none.
    pub fn open(file: &[u8]) -> Option<Self> {
        /// Ticks in a second, as the original counts them here.
        const CLOCK: u32 = 0x00ff_b0ff;
        /// Samples that pass before the chip plays the first one.
        const DELAY: i32 = 3;

        let track = Film::parse(file)?.sound()?;
        let period = CLOCK.checked_div(track.rate)?.cast_signed();

        Some(Self {
            track,
            period,
            left: period * DELAY,
            sample: 0,
        })
    }
}

impl Iterator for FilmSound {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        self.left -= TICKS_PER_SAMPLE;
        while self.left <= 0 {
            self.left += self.period;
            self.sample = self.track.next()?;
        }

        Some(self.sample)
    }
}
