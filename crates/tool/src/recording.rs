use std::{error::Error, fs};

use perihelion_graphics::{Command, SpacePixel, WIDTH};

/// Marks a picture in the recording. Lower numbers are commands.
const PICTURE: u32 = 0x100;
const SETTINGS_BYTES: usize = 24 + 64 + 16 + 36;

/// Something in a recording of the original's geometry commands.
pub enum Entry {
    /// A command that the original sent.
    Command(Command),
    /// A moment at which the hardware drew a picture.
    Picture {
        /** Number of the frame. */
        number: u32,
        /** Registers that the picture depends on. */
        settings: Vec<u8>,
    },
}

/// Reads what the script command `geometry` of `autodocs/tools/melon` wrote.
pub fn read(prefix: &str) -> Result<Vec<Entry>, Box<dyn Error>> {
    let recording = fs::read(format!("{prefix}gx"))?;
    let mut rest = recording.as_slice();
    let mut pending: Option<(u8, Vec<u32>)> = None;
    let mut entries = Vec::new();

    while let Some((record, following)) = rest.split_first_chunk::<8>() {
        rest = following;
        let [number, value] = words(record);

        if number == PICTURE {
            let (settings, following) = rest
                .split_at_checked(SETTINGS_BYTES)
                .ok_or("the recording is cut off")?;
            rest = following;
            entries.push(Entry::Picture {
                number: value,
                settings: settings.to_vec(),
            });
            continue;
        }

        let number = u8::try_from(number)?;
        let mut parameters = match pending.take() {
            Some((last, parameters)) if last == number => parameters,
            _ => Vec::new(),
        };
        let count = Command::parameter_count(number)
            .ok_or_else(|| format!("command {number:#x} is not known"))?;

        parameters.push(value);
        if parameters.len() < count {
            pending = Some((number, parameters));
            continue;
        }

        parameters.truncate(count);
        let command = Command::decode(number, &parameters).ok_or("a command is damaged")?;
        entries.push(Entry::Command(command));
    }

    Ok(entries)
}

/// Compares a picture with the one that the hardware drew in a frame.
///
/// Returns the number of pixels that differ and where the first of them is, unless all
/// are the same.
pub fn difference(
    prefix: &str,
    number: u32,
    picture: &[SpacePixel],
) -> Result<Option<String>, Box<dyn Error>> {
    let original = fs::read(format!("{prefix}{number:05}.3d"))?;
    let wrong: Vec<_> = original
        .as_chunks::<4>()
        .0
        .iter()
        .zip(picture)
        .enumerate()
        .filter(|(_, (original, ours))| **original != bytes(ours))
        .map(|(at, _)| at)
        .collect();

    Ok(wrong.first().map(|first| {
        format!(
            "{} pixels differ, first at {}, {}",
            wrong.len(),
            first % WIDTH,
            first / WIDTH,
        )
    }))
}

/// Returns a pixel as recordings have it.
pub fn bytes(pixel: &SpacePixel) -> [u8; 4] {
    let [red, green, blue] = pixel.colour;
    [red, green, blue, pixel.alpha]
}

/// Reads the words at the start of a record.
pub fn words<const COUNT: usize>(record: &[u8]) -> [u32; COUNT] {
    std::array::from_fn(|at| {
        let word = record.get(at * 4..).and_then(|rest| rest.first_chunk());
        word.map(|word| u32::from_le_bytes(*word))
            .unwrap_or_default()
    })
}
