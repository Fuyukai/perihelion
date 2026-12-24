//! How the original turns loudness and pitch into settings of the sound chip.
//!
//! Loudness is in tenths of a decibel below the loudest. Pitch is in 64ths of a semitone.

use std::sync::LazyLock;

/// Loudness at which nothing is heard.
pub(crate) const SILENCE: i32 = -0x8000;
/// The quietest loudness that the sound chip plays.
pub(crate) const QUIETEST: i32 = -723;

/// 64ths of a semitone in an octave.
const OCTAVE: i32 = 768;

/// Quieter steps of the volume table that end one below the formula.
const ROUNDED_DOWN: [i32; 3] = [-121, -61, -1];

static LOUDNESS: LazyLock<[i16; 128]> = LazyLock::new(|| {
    std::array::from_fn(|volume| match volume {
        0 => SILENCE as i16,
        _ => ((volume as f64 / 127.0).log10() * 400.0)
            .round()
            .max(-722.0) as i16,
    })
});

static VOLUMES: LazyLock<[Volume; (1 - QUIETEST) as usize]> = LazyLock::new(|| {
    std::array::from_fn(|index| {
        let loudness = index as i32 + QUIETEST;
        let shift = match loudness {
            ..-240 => 4,
            -240..-120 => 2,
            -120..-60 => 1,
            _ => 0,
        };

        let level = 10f64.powf(f64::from(loudness) / 200.0) * f64::from(128 << shift);
        let limit = if ROUNDED_DOWN.contains(&loudness) {
            126.0
        } else {
            127.0
        };
        Volume {
            level: level.round().min(limit) as u8,
            shift,
        }
    })
});

static PITCHES: LazyLock<[u32; OCTAVE as usize]> = LazyLock::new(|| {
    std::array::from_fn(|pitch| {
        (2f64.powf(pitch as f64 / f64::from(OCTAVE)) * 65536.0).round() as u32
    })
});

const SINE: [i8; 33] = [
    0, 6, 12, 19, 25, 31, 37, 43, 49, 54, 60, 65, 71, 76, 81, 85, 90, 94, 98, 102, 106, 109, 112,
    115, 117, 120, 122, 123, 125, 126, 126, 127, 127,
];

/// Volume of a channel, up to 127, divided by a power of two.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Volume {
    /// The volume before the division.
    pub level: u8,
    /// The power of two: 0, 1, 2, or 4.
    pub shift: u8,
}

impl Volume {
    /// Returns the volume for a loudness.
    pub(crate) fn of(loudness: i32) -> Self {
        VOLUMES[(loudness.clamp(QUIETEST, 0) - QUIETEST) as usize]
    }

    /// Returns the volume in 16ths, for comparing two of them.
    pub(crate) fn sixteenths(self) -> u32 {
        (u32::from(self.level) << 4) >> self.shift
    }
}

/// Returns the loudness that a volume of up to 127 gives a whole piece. The original's first
/// processor works it out, and has half as many decibels for each step as the second.
pub(crate) fn piece_loudness(volume: u8) -> i32 {
    match volume.min(127) {
        0 => SILENCE,
        volume => ((f64::from(volume) / 127.0).log10() * 200.0).round() as i32,
    }
}

/// Returns the loudness for a volume of up to 127.
pub(crate) fn loudness(volume: u8) -> i32 {
    LOUDNESS[usize::from(volume.min(127))].into()
}

/// Returns the period that raises a sound by a pitch.
pub(crate) fn shift_period(period: u16, pitch: i32) -> u16 {
    let lowered = -pitch;
    let octaves = lowered.div_euclid(OCTAVE);
    let ratio = PITCHES[lowered.rem_euclid(OCTAVE) as usize];
    let scaled = u64::from(ratio) * u64::from(period);

    let shifted = match octaves {
        ..=16 => scaled.checked_shr((16 - octaves) as u32).unwrap_or(0),
        17..=31 => scaled << (octaves - 16),
        _ => u64::MAX,
    };
    shifted.clamp(0x10, 0xffff) as u16
}

/// Returns 127 times the sine of an angle in 128ths of a turn.
pub(crate) fn sine(angle: u8) -> i32 {
    let step = usize::from(angle & 0x3f);
    let value = i32::from(SINE[step.min(0x40 - step)]);

    if angle & 0x40 == 0 { value } else { -value }
}
