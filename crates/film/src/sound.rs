use crate::bytes::{short, word};

/// Samples in a block.
pub const BLOCK_SAMPLES: usize = 128;

const TAPS: usize = 8;
/// Vectors in each of the three books.
const VECTORS: usize = 64;
/// Bits after the point in the factors of a filter.
const FILTER_SHIFT: u32 = 14;

/// Factors for the last samples, that of the latest first.
type Filter = [i32; TAPS];
type Samples = [i32; BLOCK_SAMPLES];

/// Numbers that all blocks of a film share.
#[derive(Debug, Clone)]
struct Tables {
    /// What a block can add to the tone.
    books: [[Filter; VECTORS]; 3],
    /// Changes of the loudness.
    changes: [i32; 8],
    /// Tone and loudness after a break.
    tone: Filter,
    loudness: i32,
}

impl Tables {
    /// Reads the end of a file with sound.
    fn parse(data: &[u8]) -> Option<Self> {
        const BOOK_SIZE: usize = VECTORS * TAPS * 2;
        const CHANGES: usize = 3 * BOOK_SIZE;
        const TONE: usize = CHANGES + 0x10;
        const LOUDNESS: usize = TONE + 0x20;

        data.get(..LOUDNESS + 4)?;
        let signed = |at| i32::from(short(data, at).unwrap_or_default().cast_signed());
        let whole = |at| word(data, at).unwrap_or_default().cast_signed();
        let vector = |at| std::array::from_fn(|tap| signed(at + tap * 2));

        Some(Self {
            books: std::array::from_fn(|book| {
                std::array::from_fn(|index| vector(book * BOOK_SIZE + index * TAPS * 2))
            }),
            changes: vector(CHANGES),
            tone: std::array::from_fn(|tap| whole(TONE + tap * 4)),
            loudness: whole(LOUDNESS),
        })
    }
}

/// What two blocks in turn leave for the next ones.
#[derive(Debug, Clone)]
struct Trace {
    /// The pulses of the block before, and later the sound of the next one.
    past: Samples,
    /// What goes through the filter.
    pulses: Samples,
    filter: Filter,
}

/// The beginning of a block.
struct Header {
    /// How far back the pulses repeat, or one of two special values.
    lag: u16,
    /// Number of the change of the loudness.
    change: usize,
    /// Numbers of the vectors.
    vectors: [usize; 3],
    /// Place of the first pulse.
    phase: usize,
    /// How the pulses are written.
    spacing: Spacing,
}

impl Header {
    /// Nothing before the block counts.
    const BREAK: u16 = 0x7f;
    /// Pulses do not repeat.
    const FRESH: u16 = 0x7e;
    const SIZE: usize = 4;

    fn parse(data: &[u8]) -> Option<Self> {
        let [first, second] = [short(data, 0)?, short(data, 2)?];
        let vector = |bits: u16| usize::from(bits & 0x3f);

        Some(Self {
            lag: first >> 9,
            change: usize::from(first >> 6 & 7),
            vectors: [vector(first), vector(second >> 6), vector(second)],
            phase: usize::from(second >> 14),
            spacing: Spacing::new(second >> 12 & 3),
        })
    }
}

/// How the pulses of a block are written.
struct Spacing {
    /// Units of 16 bits.
    units: usize,
    /// Samples from one pulse to the next.
    distance: usize,
    /// Bits of a pulse.
    bits: u16,
}

impl Spacing {
    const fn new(kind: u16) -> Self {
        let (units, distance, bits) = match kind {
            0 => (8, 3, 3),
            1 => (5, 3, 2),
            2 => (4, 4, 2),
            _ => (3, 5, 2),
        };

        Self {
            units,
            distance,
            bits,
        }
    }

    /// Reads the pulses. Bits that are left over in the units make up the last ones.
    fn pulses(&self, data: &[u8]) -> Option<Vec<i32>> {
        const LEFT_OVER: u32 = 8;

        let highest = (1 << self.bits) - 1;
        let pulse = |code: u16| i32::from(code & highest) * 2 - i32::from(highest);
        let count = 16 / self.bits;
        let spare = 16 % self.bits;

        let mut pulses = Vec::new();
        let mut rest = 0;
        for unit in 0..self.units {
            let unit = short(data, unit * 2)?;
            pulses.extend((0..count).map(|at| pulse(unit >> (16 - (at + 1) * self.bits))));
            rest = rest << spare | unit & ((1 << spare) - 1);
        }
        if spare > 0 {
            pulses.extend([1, 2].map(|at| pulse(rest >> (LEFT_OVER - at * 3))));
        }

        Some(pulses)
    }
}

/// Turns blocks into sound.
#[derive(Debug, Clone)]
pub struct Voice {
    tables: Tables,
    traces: [Trace; 2],
    /// The trace that the next block fills.
    turn: usize,
    tone: Filter,
    loudness: i32,
    /// The last samples, the latest first.
    last: Filter,
}

impl Voice {
    /// Reads the tables at the end of a file.
    pub fn new(tables: &[u8]) -> Option<Self> {
        let silence = Trace {
            past: [0; BLOCK_SAMPLES],
            pulses: [0; BLOCK_SAMPLES],
            filter: [0; TAPS],
        };

        Some(Self {
            tables: Tables::parse(tables)?,
            traces: [silence.clone(), silence],
            turn: 0,
            tone: [0; TAPS],
            loudness: 0,
            last: [0; TAPS],
        })
    }

    /// Decodes a block, and returns its sound and its size.
    pub fn decode(&mut self, data: &[u8]) -> Option<([i16; BLOCK_SAMPLES], usize)> {
        /// Samples between two steps from one filter to the next.
        const STEP: usize = BLOCK_SAMPLES / 4;

        let header = Header::parse(data)?;
        let is_break = header.lag == Header::BREAK;
        if is_break {
            self.turn = 1;
            self.tone = self.tables.tone;
            self.loudness = self.tables.loudness;
            self.last = [0; TAPS];
        }

        let other = 1 - self.turn;
        let mut pulses = match header.lag {
            Header::BREAK | Header::FRESH => [0; BLOCK_SAMPLES],
            lag => repeat(&self.traces[other], usize::from(lag)),
        };
        if !is_break {
            self.traces[self.turn].past = self.traces[other].pulses;
        }

        let change = self.tables.changes[header.change];
        self.loudness = change.wrapping_mul(self.loudness) >> 13;
        let fresh = header.spacing.pulses(&data[Header::SIZE..])?;
        let places = (header.phase..).step_by(header.spacing.distance);
        for (place, pulse) in places.zip(fresh) {
            pulses[place] += self.loudness.wrapping_mul(pulse);
        }

        for (book, vector) in self.tables.books.iter().zip(header.vectors) {
            for (part, change) in self.tone.iter_mut().zip(&book[vector]) {
                *part += change;
            }
        }
        let filter = filter(self.tone);
        let before = self.traces[other].filter;
        let middle = between(before, filter);
        let filters = if is_break {
            [filter; 4]
        } else {
            [
                between(before, middle),
                middle,
                between(middle, filter),
                filter,
            ]
        };

        let mut sound = [0; BLOCK_SAMPLES];
        let parts = sound.chunks_mut(STEP).zip(pulses.chunks(STEP));
        for ((sound, pulses), filter) in parts.zip(filters) {
            self.sing(pulses, &filter, sound);
        }

        self.traces[self.turn].pulses = pulses;
        self.traces[self.turn].filter = filter;
        self.traces[other].past = sound;
        self.turn = other;

        let size = Header::SIZE + header.spacing.units * 2;
        Some((sound.map(|value| value.clamp(-0x8000, 0x7fff) as i16), size))
    }

    /// Lets pulses go through a filter.
    fn sing(&mut self, pulses: &[i32], filter: &Filter, sound: &mut [i32]) {
        for (pulse, sound) in pulses.iter().zip(sound) {
            let sum = filter
                .iter()
                .zip(&self.last)
                .fold(pulse << FILTER_SHIFT, |sum, (factor, last)| {
                    sum.wrapping_add(factor.wrapping_mul(*last))
                });

            *sound = sum >> FILTER_SHIFT;
            self.last.rotate_right(1);
            self.last[0] = *sound;
        }
    }
}

/// Takes pulses from the last two blocks, more quietly, and with soft edges.
fn repeat(trace: &Trace, lag: usize) -> Samples {
    /// The largest share, in sixteenths.
    const FULL: usize = 8;

    let source = [trace.past, trace.pulses].concat();
    let source = &source[BLOCK_SAMPLES - 1 - lag..];

    std::array::from_fn(|at| {
        let share = (at.min(BLOCK_SAMPLES - 1 - at) + 1).min(FULL);
        source[at].wrapping_mul(share as i32) >> 4
    })
}

/// Works out the filter for a tone.
fn filter(tone: Filter) -> Filter {
    let mut factors = tone;
    for count in 1..TAPS {
        let last = factors[count];
        let before = factors;
        for tap in 0..count {
            factors[tap] += before[count - 1 - tap].wrapping_mul(last) >> 15;
        }
    }

    factors.map(|factor| -(factor >> 1))
}

/// Returns the filter in the middle between two.
fn between(one: Filter, other: Filter) -> Filter {
    std::array::from_fn(|tap| (one[tap] + other[tap]) >> 1)
}
