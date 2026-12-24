//! Recorded waves that instruments play.

use crate::bytes::{offset_at, u8_at, u16_at};

const HEADER_SIZE: usize = 12;

/// Samples that precede the first of a compressed wave, while its header is read.
const COMPRESSED_LEAD: usize = 8;

const STEP_CHANGE: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// A decoded wave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wave {
    /// The samples, as the sound chip plays them.
    pub samples: Vec<i16>,
    /// The sample that follows the last one, if the wave repeats.
    pub repeats_from: Option<usize>,
    /// Ticks of the sound chip's clock for each sample at the original pitch.
    pub period: u16,
    /// A digest of the stored form, to recognise the wave in a recording.
    pub digest: u32,
}

impl Wave {
    /// Decodes a wave from its header and the data that follows it.
    pub(crate) fn decode(record: &[u8]) -> Option<Self> {
        let [format, repeats] = [u8_at(record, 0), u8_at(record, 1)];
        let start = usize::from(u16_at(record, 6)) * 4;
        let length = start + offset_at(record, 8) * 4;
        let data = record.get(HEADER_SIZE..HEADER_SIZE + length)?;

        let (samples, start): (Vec<i16>, _) = match format {
            0 => (
                data.iter()
                    .map(|&byte| i16::from_le_bytes([0, byte]))
                    .collect(),
                start,
            ),
            1 => (
                data.as_chunks()
                    .0
                    .iter()
                    .map(|pair| i16::from_le_bytes(*pair))
                    .collect(),
                start / 2,
            ),
            2 => (decompress(data), start * 2),
            _ => return None,
        };

        Some(Self {
            samples,
            repeats_from: (repeats != 0).then_some(start),
            period: u16_at(record, 4),
            digest: digest(data),
        })
    }
}

fn decompress(data: &[u8]) -> Vec<i16> {
    let mut value = i32::from(u16_at(data, 0).cast_signed());
    let mut index = usize::from(u16_at(data, 2) & 0x7f).min(STEPS.len() - 1);
    let mut samples = vec![0; COMPRESSED_LEAD];

    for byte in data.iter().skip(4) {
        for nibble in [byte & 15, byte >> 4] {
            let step = STEPS[index];
            let mut change = step >> 3;
            for (bit, part) in [(1, step >> 2), (2, step >> 1), (4, step)] {
                if nibble & bit != 0 {
                    change += part;
                }
            }

            value = match nibble & 8 {
                0 => (value + change).min(0x7fff),
                _ => (value - change).max(-0x7fff),
            };
            index = index
                .saturating_add_signed(STEP_CHANGE[usize::from(nibble & 7)] as isize)
                .min(STEPS.len() - 1);
            samples.push(value as i16);
        }
    }

    samples
}

fn digest(data: &[u8]) -> u32 {
    data.iter().fold(0x811c_9dc5, |digest: u32, &byte| {
        (digest ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}
