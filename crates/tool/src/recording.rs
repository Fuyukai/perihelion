use std::{error::Error, fs, mem};

use perihelion_graphics::{Command, Frame, SpacePixel, WIDTH};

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

/// Splits a recording into scenes, and those into the commands of each pass.
///
/// Scenes set their lights just before their first pass. The first item is what comes
/// before that.
pub fn recorded_scenes(prefix: &str) -> Result<Vec<Vec<Vec<Command>>>, Box<dyn Error>> {
    let mut scenes = Vec::new();
    let mut passes = Vec::new();
    let mut pass = Vec::new();

    for entry in read(prefix)? {
        let Entry::Command(command) = entry else {
            continue;
        };
        if matches!(command, Command::LightColour(..)) {
            scenes.push(mem::take(&mut passes));
            pass.clear();
            continue;
        }

        let ends = command == Command::Swap;
        pass.push(command);
        if ends {
            passes.push(mem::take(&mut pass));
        }
    }

    scenes.push(passes);
    Ok(scenes)
}

/// Reads the commands of each pass of the scene that starts in a recording.
///
/// This is for scenes that set their lights in every pass. The hardware is only cleared as
/// thoroughly as before their first pass when a scene starts.
pub fn recorded_scene(prefix: &str) -> Result<Vec<Vec<Command>>, Box<dyn Error>> {
    let commands = read(prefix)?.into_iter().filter_map(|entry| match entry {
        Entry::Command(command) => Some(command),
        Entry::Picture { .. } => None,
    });
    let commands: Vec<_> = commands.collect();
    let lit = |command: &Command| matches!(command, Command::LightDirection(..));

    let Some(scene) = commands
        .split(|command| *command == Command::Nothing)
        .filter(|scene| scene.iter().any(lit))
        .nth(1)
    else {
        return Ok(Vec::new());
    };
    let start = scene.iter().position(lit).unwrap_or_default();
    let has_viewport = scene[..start]
        .last()
        .is_some_and(|command| matches!(command, Command::Viewport(_)));

    Ok(scene[start - usize::from(has_viewport)..]
        .split_inclusive(|command| *command == Command::Swap)
        .map(<[_]>::to_vec)
        .collect())
}

/// Reads the commands of each pass of the first scene in a recording, if that sets the viewport
/// and its lights in every pass.
pub fn recorded_battle(prefix: &str) -> Result<Vec<Vec<Command>>, Box<dyn Error>> {
    let commands = read(prefix)?.into_iter().filter_map(|entry| match entry {
        Entry::Command(command) => Some(command),
        Entry::Picture { .. } => None,
    });
    let commands: Vec<_> = commands.collect();
    let lit = |command: &Command| matches!(command, Command::LightDirection(..));
    let first_light = commands.iter().position(lit).unwrap_or_default();
    // The camera takes four commands before that.
    let start = commands[..first_light]
        .iter()
        .rposition(|command| matches!(command, Command::Viewport(_)))
        .unwrap_or(first_light)
        .saturating_sub(4);

    Ok(commands[start..]
        .split_inclusive(|command| *command == Command::Swap)
        .map(<[_]>::to_vec)
        .collect())
}

/// Reads the commands of each pass of a scene that lights itself in every pass, and draws
/// nothing on the lower screen.
///
/// The first pass is one for the upper screen if `starts_above` is set.
pub fn recorded_library(
    prefix: &str,
    starts_above: bool,
) -> Result<Vec<Vec<Command>>, Box<dyn Error>> {
    let commands = read(prefix)?.into_iter().filter_map(|entry| match entry {
        Entry::Command(command) => Some(command),
        Entry::Picture { .. } => None,
    });
    let commands: Vec<_> = commands.collect();
    let passes: Vec<_> = commands
        .split_inclusive(|command| *command == Command::Swap)
        .collect();

    let is_empty = |pass: &&[Command]| {
        matches!(
            pass,
            [
                Command::LightDirection(..),
                Command::LightColour(..),
                Command::Swap
            ]
        )
    };
    let lower = passes.iter().position(is_empty).unwrap_or(passes.len());
    let start = lower.saturating_sub(usize::from(starts_above));

    Ok(passes[start..]
        .iter()
        .map(|pass| {
            let lit = |command: &Command| matches!(command, Command::LightDirection(..));
            let mut first = pass.iter().position(lit).unwrap_or_default();
            // The scene sets the light once more before it starts.
            while pass.get(first + 2).is_some_and(lit) {
                first += 2;
            }
            pass[first..].to_vec()
        })
        .collect())
}

/// Prints the first difference between the commands of a pass.
pub fn compare(index: usize, original: &[Command], ours: &[Command]) {
    let is_real = |command: &&Command| !matches!(command, Command::Name(_));
    let ours: Vec<_> = ours.iter().filter(is_real).copied().collect();
    if original == ours {
        return;
    }

    let same = original
        .iter()
        .zip(&ours)
        .take_while(|(a, b)| a == b)
        .count();
    eprintln!(
        "pass {index}: {} commands, not {}, differ from {same}",
        ours.len(),
        original.len(),
    );
    let around = same.saturating_sub(2)..same + 6;
    for (name, list) in [("original", original), ("ours", &ours)] {
        for command in around.clone().filter_map(|at| list.get(at)) {
            eprintln!("  {name} {command:?}");
        }
    }
}

/// Returns a frame as bytes for red, green, and blue, followed by its copy.
///
/// The copy is left out during a fade, because the brightness changes before it shows.
pub fn pixels(frame: &Frame) -> Vec<u8> {
    let copy = (frame.whiteness == 0).then(|| frame.copied());

    frame
        .drawn()
        .chain(copy.into_iter().flatten())
        .flatten()
        .map(|component| component << 2 | component >> 4)
        .collect()
}
