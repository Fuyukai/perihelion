//! Recorded speech, noises, and one song, in CRI's ADX format.

use std::f64::consts::{PI, SQRT_2};

const BLOCK_SIZE: usize = 18;
const BLOCK_SAMPLES: usize = 32;
const LOOP_HEADER_SIZE: usize = 0x38;

/// A recording that decodes as it plays.
#[derive(Debug, Clone)]
pub struct Recording {
    blocks: Vec<u8>,
    length: usize,
    repeat: Option<Repeat>,
    weights: [i32; 2],
    history: [i32; 2],
    block: [i16; BLOCK_SAMPLES],
    position: usize,
}

/// A recording at the rate of the sound chip.
#[derive(Debug, Clone)]
pub struct Stretched {
    recording: Recording,
    ready: [i16; 4],
    place: usize,
}

impl Stretched {
    /// Starts a recording.
    pub const fn new(recording: Recording) -> Self {
        Self {
            recording,
            ready: [0; 4],
            place: 0,
        }
    }
}

impl Iterator for Stretched {
    type Item = i16;

    /// Returns the next sample. The original makes four out of three.
    fn next(&mut self) -> Option<i16> {
        if self.place == 0 {
            let first = self.recording.next()?;
            let [second, third] = [(); 2].map(|()| self.recording.next().unwrap_or_default());

            let between = |near: i16, far: i16| ((i32::from(near) * 2 + i32::from(far)) / 3) as i16;
            self.ready = [first, between(second, first), between(second, third), third];
        }

        let sample = self.ready[self.place];
        self.place = (self.place + 1) % self.ready.len();
        Some(sample)
    }
}

/// Samples between which a recording repeats.
#[derive(Debug, Clone, Copy)]
struct Repeat {
    start: usize,
    end: usize,
}

impl Recording {
    /// Opens a recording with one channel, or returns nothing if it has another form.
    pub fn open(file: &[u8]) -> Option<Self> {
        let header_size = usize::from(u16_at(file, 2)?) + 4;
        let form = file.get(4..8)?;
        if u16_at(file, 0)? != 0x8000 || form != [3, BLOCK_SIZE as u8, 4, 1] {
            return None;
        }

        let rate = u32_at(file, 8)?;
        let repeats = header_size > LOOP_HEADER_SIZE && u32_at(file, 0x24)? != 0;
        let repeat = match repeats {
            true => Some(Repeat {
                start: u32_at(file, 0x28)? as usize,
                end: u32_at(file, 0x30)? as usize,
            }),
            false => None,
        };

        Some(Self {
            blocks: file.get(header_size..)?.to_vec(),
            length: u32_at(file, 12)? as usize,
            repeat: repeat.filter(|repeat| repeat.start < repeat.end),
            weights: weights(f64::from(u16_at(file, 16)?), f64::from(rate)),
            history: [0x18, 0x1a]
                .map(|at| u16_at(file, at).unwrap_or_default().cast_signed().into()),
            block: [0; BLOCK_SAMPLES],
            position: 0,
        })
    }

    fn decode_block(&mut self, index: usize) {
        let start = index * BLOCK_SIZE;
        let Some(block) = self.blocks.get(start..start + BLOCK_SIZE) else {
            self.block = [0; BLOCK_SAMPLES];
            return;
        };
        let scale = i32::from(u16::from_be_bytes([block[0], block[1]]) & 0x1fff) + 1;

        for (index, sample) in self.block.iter_mut().enumerate() {
            let byte = block[2 + index / 2];
            let nibble = if index % 2 == 0 { byte >> 4 } else { byte & 15 };
            let change = i32::from((nibble << 4).cast_signed() >> 4) * scale;

            let [last, earlier] = self.history;
            let expected = (self.weights[0] * last + self.weights[1] * earlier) >> 12;
            let value = (expected + change).clamp(-0x8000, 0x7fff);
            self.history = [value, last];
            *sample = value as i16;
        }
    }
}

impl Iterator for Recording {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        if let Some(repeat) = self.repeat
            && self.position >= repeat.end
        {
            self.position = repeat.start;
            self.decode_block(self.position / BLOCK_SAMPLES);
        }

        if self.position >= self.length {
            return None;
        }

        let place = self.position % BLOCK_SAMPLES;
        if place == 0 {
            self.decode_block(self.position / BLOCK_SAMPLES);
        }

        self.position += 1;
        Some(self.block[place])
    }
}

/// How much each of the two samples before one counts towards it.
fn weights(cutoff: f64, rate: f64) -> [i32; 2] {
    let a = SQRT_2 - (2.0 * PI * cutoff / rate).cos();
    let b = SQRT_2 - 1.0;
    let c = (a - ((a + b) * (a - b)).sqrt()) / b;

    [(c * 8192.0) as i32, (c * c * -4096.0) as i32]
}

fn u16_at(file: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(file.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(file: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(file.get(at..at + 4)?.try_into().ok()?))
}
