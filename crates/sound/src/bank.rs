//! Instruments, and which of them plays a key.

use std::sync::Arc;

use crate::{
    bytes::{offset_at, u8_at, u16_at},
    wave::Wave,
};

const INSTRUMENTS: usize = 0x3c;

/// What makes the sound of a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A recorded wave.
    Wave(Arc<Wave>),
    /// A square wave, high for this many eighths of the time plus one.
    Square(u8),
    /// Noise.
    Noise,
}

/// The sound of an instrument for one key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timbre {
    /// What makes the sound.
    pub source: Source,
    /// The key at which a wave has its original pitch.
    pub root: u8,
    /// How fast the volume rises.
    pub attack: u8,
    /// How fast it then falls.
    pub decay: u8,
    /// The volume at which it stops falling.
    pub sustain: u8,
    /// How fast the volume falls after the end of the note.
    pub release: u8,
    /// Position between left and right.
    pub pan: u8,
}

/// The waves that one or more instruments use.
pub(crate) type WaveSet = Arc<Vec<Option<Arc<Wave>>>>;

/// A set of instruments with their waves.
#[derive(Debug, Clone)]
pub struct Bank {
    data: Arc<[u8]>,
    waves: [Option<WaveSet>; 4],
}

impl Bank {
    pub(crate) fn new(data: &[u8], waves: [Option<WaveSet>; 4]) -> Self {
        Self {
            data: data.into(),
            waves,
        }
    }

    /// Returns the sound of an instrument for a key, if it has one.
    pub fn timbre(&self, instrument: u16, key: u8) -> Option<Timbre> {
        let instrument = usize::from(instrument);
        if instrument >= offset_at(&self.data, INSTRUMENTS - 4) {
            return None;
        }

        let entry = offset_at(&self.data, INSTRUMENTS + instrument * 4);
        let (kind, at) = (entry & 0xff, entry >> 8);
        match kind {
            1..=15 => self.read(kind, at),
            16 => {
                let [first, last] = [u8_at(&self.data, at), u8_at(&self.data, at + 1)];
                let index = key.checked_sub(first).filter(|_| key <= last)?;
                self.read_split(at + 2 + usize::from(index) * 12)
            }
            17 => {
                let index = (0..8).find(|&index| key <= u8_at(&self.data, at + index))?;
                self.read_split(at + 8 + index * 12)
            }
            _ => None,
        }
    }

    fn read_split(&self, at: usize) -> Option<Timbre> {
        self.read(u16_at(&self.data, at).into(), at + 2)
    }

    fn read(&self, kind: usize, at: usize) -> Option<Timbre> {
        let number = u16_at(&self.data, at);
        let source = match kind {
            1 => {
                let set = usize::from(u16_at(&self.data, at + 2));
                let waves = self.waves.get(set)?.as_ref()?;
                Source::Wave(waves.get(usize::from(number))?.clone()?)
            }
            2 => Source::Square(number as u8 & 7),
            3 => Source::Noise,
            _ => return None,
        };

        let [root, attack, decay, sustain, release, pan] =
            [4, 5, 6, 7, 8, 9].map(|offset| u8_at(&self.data, at + offset));
        Some(Timbre {
            source,
            root,
            attack,
            decay,
            sustain,
            release,
            pan,
        })
    }
}
