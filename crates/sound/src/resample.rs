//! Changes the rate of samples.

use std::f64::consts::PI;

use crate::RATE;

/// Samples that take part in each new one.
const REACH: usize = 16;
/// Places between two samples for which the weights are known.
const PLACES: usize = 512;

/// Turns samples at [`RATE`] into samples at another rate.
#[derive(Debug, Clone)]
pub struct Resampler {
    weights: Vec<[f32; REACH]>,
    recent: [[f32; 2]; REACH],
    /// How far the next sample is from the one in the middle, in samples of the source.
    place: f64,
    step: f64,
}

impl Resampler {
    /// Prepares for a rate in samples per second.
    pub fn new(rate: u32) -> Self {
        let step = RATE / f64::from(rate);

        Self {
            weights: (0..PLACES)
                .map(|place| weights(place as f64 / PLACES as f64, step))
                .collect(),
            recent: [[0.0; 2]; REACH],
            place: 0.0,
            step,
        }
    }

    /// Returns the next sample for the left and the right, where one is the loudest.
    ///
    /// `source` gives the samples that this needs.
    pub fn next(&mut self, mut source: impl FnMut() -> [i16; 2]) -> [f32; 2] {
        const LOUDEST: f32 = 32768.0;

        while self.place >= 1.0 {
            self.place -= 1.0;
            self.recent.rotate_left(1);
            self.recent[REACH - 1] = source().map(|side| f32::from(side) / LOUDEST);
        }

        let weights = &self.weights[(self.place * PLACES as f64) as usize];
        self.place += self.step;

        let mut sides = [0.0; 2];
        for (weight, sample) in weights.iter().zip(&self.recent) {
            for (side, value) in sides.iter_mut().zip(sample) {
                *side += weight * value;
            }
        }
        sides
    }
}

/// Returns how much each of the recent samples counts at a place between the two in the middle.
fn weights(place: f64, step: f64) -> [f32; REACH] {
    let half = REACH as f64 / 2.0;
    // Tones that the new rate cannot carry have to go.
    let highest = step.recip().min(1.0);

    let mut weights = [0.0; REACH];
    for (index, weight) in weights.iter_mut().enumerate() {
        let distance = index as f64 - (half - 1.0) - place;
        let angle = PI * distance * highest;
        let wave = if angle == 0.0 {
            1.0
        } else {
            angle.sin() / angle
        };
        *weight = wave * (0.5 + 0.5 * (PI * distance / half).cos());
    }

    let sum: f64 = weights.iter().sum();
    weights.map(|weight| (weight / sum) as f32)
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use super::Resampler;
    use crate::RATE;

    /// Greatest distance between a tone and its copy at another rate.
    fn error(tone: f64, rate: u32) -> f64 {
        const LOUDNESS: f64 = 16384.0;
        const DELAY: f64 = 8.0;

        let mut resampler = Resampler::new(rate);
        let mut time = 0.0;
        let copy: Vec<_> = (0..4096)
            .map(|_| {
                let [left, _] = resampler.next(|| {
                    let sample = (time / RATE * tone * TAU).sin() * LOUDNESS;
                    time += 1.0;
                    [sample.round() as i16; 2]
                });
                f64::from(left)
            })
            .collect();

        let ideal = |at: usize| {
            let seconds = at as f64 / f64::from(rate) - (DELAY + 1.0) / RATE;
            (seconds * tone * TAU).sin() * LOUDNESS / 32768.0
        };
        let steady = copy.iter().enumerate().skip(64);
        steady
            .map(|(at, value)| (value - ideal(at)).abs())
            .fold(0.0, f64::max)
    }

    #[test]
    fn tones_keep_their_shape() {
        for rate in [32000, 44100, 48000, 96000] {
            for tone in [100.0, 1000.0, 8000.0] {
                let error = error(tone, rate);
                assert!(error < 0.01, "{tone} Hz at {rate} Hz is off by {error}");
            }
        }
    }
}
