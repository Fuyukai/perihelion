//! The sixteen channels of the sound chip.

use std::sync::Arc;

use crate::{bank::Source, scale::Volume, wave::Wave};

/// Samples per second that the sound chip puts out: one for every 1024 cycles.
pub const RATE: f64 = 33_513_982.0 / 1024.0;
/// Channels of the sound chip.
pub const CHANNELS: usize = 16;

/// Ticks of the chip's clock for each sample.
pub(crate) const TICKS_PER_SAMPLE: i32 = 512;

/// The position of a sound in the middle.
pub(crate) const CENTRE: u8 = 64;

const LOUD: i16 = 0x7fff;

/// A change to one channel of the sound chip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Starts a sound.
    Start {
        /// What to play.
        source: Source,
        /// Ticks of the clock for each sample.
        period: u16,
        /// How loud to play it.
        volume: Volume,
        /// Position between left and right.
        pan: u8,
    },
    /// Changes the ticks for each sample.
    Period(u16),
    /// Changes the volume.
    Volume(Volume),
    /// Changes the position between left and right.
    Pan(u8),
    /// Silences the channel.
    Stop,
}

#[derive(Debug, Clone)]
struct Channel {
    source: Source,
    period: i32,
    volume: Volume,
    pan: u8,
    /// Ticks until the next sample.
    left: i32,
    position: isize,
    sample: i16,
    noise: u16,
}

/// The sound chip.
#[derive(Debug, Clone, Default)]
pub struct Chip {
    channels: [Option<Channel>; CHANNELS],
}

impl Chip {
    /// Reports whether a channel plays something.
    pub fn is_active(&self, channel: usize) -> bool {
        self.channels[channel].is_some()
    }

    /// Carries out a change.
    pub fn apply(&mut self, channel: usize, change: Change) {
        let channel = &mut self.channels[channel];
        if let Change::Start {
            source,
            period,
            volume,
            pan,
        } = change
        {
            *channel = Some(Channel::new(source, period, volume, pan));
            return;
        }

        let Some(playing) = channel else { return };
        match change {
            Change::Period(period) => playing.period = period.into(),
            Change::Volume(volume) => playing.volume = volume,
            Change::Pan(pan) => playing.pan = pan,
            Change::Stop | Change::Start { .. } => *channel = None,
        }
    }

    /// Returns the next sample for the left and the right, before any limit.
    pub fn mix(&mut self) -> [i32; 2] {
        let mut sides = [0; 2];
        for channel in &mut self.channels {
            let Some(playing) = channel else { continue };
            if !playing.advance() {
                *channel = None;
                continue;
            }

            let level = playing.level();
            let pan = widen(playing.pan);
            sides[0] += (level * i64::from(128 - pan)) >> 10;
            sides[1] += (level * i64::from(pan)) >> 10;
        }

        sides.map(|side| (side >> 8) as i32)
    }
}

impl Channel {
    fn new(source: Source, period: u16, volume: Volume, pan: u8) -> Self {
        // A wave starts once the chip has fetched its first samples.
        let position = if matches!(source, Source::Wave(_)) {
            -3
        } else {
            -1
        };

        Self {
            source,
            period: period.into(),
            volume,
            pan,
            left: period.into(),
            position,
            sample: 0,
            noise: LOUD.cast_unsigned(),
        }
    }

    /// Moves on by one sample of the output, and reports whether the sound goes on.
    fn advance(&mut self) -> bool {
        self.left -= TICKS_PER_SAMPLE;

        while self.left <= 0 {
            self.left += self.period;
            self.position += 1;

            self.sample = match &self.source {
                Source::Wave(wave) => match take(wave, &mut self.position) {
                    Some(sample) => sample,
                    None => return false,
                },
                Source::Square(width) => {
                    let is_high = self.position % 8 >= 7 - isize::from(*width) && *width < 7;
                    if is_high { LOUD } else { -LOUD }
                }
                Source::Noise => {
                    let is_low = self.noise & 1 != 0;
                    self.noise >>= 1;
                    if is_low {
                        self.noise ^= 0x6000;
                    }
                    if is_low { -LOUD } else { LOUD }
                }
            };
        }

        true
    }

    fn level(&self) -> i64 {
        let volume = i64::from(widen(self.volume.level));
        (i64::from(self.sample) << (4 - self.volume.shift)) * volume
    }
}

/// Takes the sample at a position, which goes back if the wave repeats.
fn take(wave: &Arc<Wave>, position: &mut isize) -> Option<i16> {
    let Ok(place) = usize::try_from(*position) else {
        return Some(0);
    };

    if let Some(sample) = wave.samples.get(place) {
        return Some(*sample);
    }

    let start = wave.repeats_from?;
    *position = start.cast_signed();
    wave.samples.get(start).copied()
}

/// Makes the highest of 128 steps a power of two, as the chip does.
fn widen(step: u8) -> i32 {
    if step >= 127 { 128 } else { step.into() }
}
