use std::{error::Error, fs, path::Path};

use perihelion_graphics::{
    Backing, Command, Geometry, HEIGHT, SpacePixel, TextureMemory, WIDTH, draw,
};

/// Marks a picture in the recording. Lower numbers are commands.
const PICTURE: u32 = 0x100;
const SETTINGS_BYTES: usize = 24 + 64 + 16 + 36;
const TEXEL_BYTES: usize = 0x8_0000;

/// Draws the pictures of a recording, and prints those that differ from the recorded ones.
///
/// `prefix` is what `geometry` was given in the script of `autodocs/tools/melon`.
pub fn compare(prefix: &str, output: Option<&Path>) -> Result<(), Box<dyn Error>> {
    let recording = fs::read(format!("{prefix}gx"))?;
    let mut rest = recording.as_slice();
    let mut geometry = Geometry::default();
    let mut textures = TextureMemory::default();
    let mut pending: Option<(u8, Vec<u32>)> = None;
    let [mut pictures, mut different] = [0; 2];

    while let Some((record, following)) = rest.split_first_chunk::<8>() {
        rest = following;
        let [number, value] = words(record);

        if number != PICTURE {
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
            geometry.run(&command);
            continue;
        }

        let (settings, following) = rest
            .split_at_checked(SETTINGS_BYTES)
            .ok_or("the recording is cut off")?;
        rest = following;

        if let Ok(memory) = fs::read(format!("{prefix}{value:05}.vram")) {
            let (texels, palettes) = memory.split_at(TEXEL_BYTES);
            textures = TextureMemory {
                texels: texels.to_vec(),
                palettes: palettes.to_vec(),
            };
        }

        let original = fs::read(format!("{prefix}{value:05}.3d"))?;
        let picture = draw(&geometry, &textures, &backing(settings));
        let wrong: Vec<_> = original
            .as_chunks::<4>()
            .0
            .iter()
            .zip(&picture)
            .enumerate()
            .filter(|(_, (original, ours))| **original != bytes(ours))
            .map(|(at, _)| at)
            .collect();

        pictures += 1;
        if let Some(first) = wrong.first() {
            different += 1;
            println!(
                "picture {value}: {} pixels differ, first at {}, {}",
                wrong.len(),
                first % WIDTH,
                first / WIDTH,
            );
        }
        if let Some(output) = output {
            let pixels: Vec<_> = picture.iter().flat_map(bytes).collect();
            fs::write(output.join(format!("{value:05}.3d")), pixels)?;
        }
    }

    println!("{different} of {pictures} pictures of {WIDTH} by {HEIGHT} pixels differ");

    Ok(())
}

fn words<const COUNT: usize>(record: &[u8]) -> [u32; COUNT] {
    std::array::from_fn(|at| {
        let word = record.get(at * 4..).and_then(|rest| rest.first_chunk());
        word.map(|word| u32::from_le_bytes(*word))
            .unwrap_or_default()
    })
}

/// Reads the registers that are recorded with a picture.
fn backing(settings: &[u8]) -> Backing {
    let [_, _, clear] = words(settings);
    let table = &settings[24..];

    Backing {
        colour: (clear & 0x7fff) as u16,
        alpha: (clear >> 16 & 31) as u8,
        highlights: std::array::from_fn(|at| {
            u16::from_le_bytes([table[at * 2], table[at * 2 + 1]])
        }),
    }
}

fn bytes(pixel: &SpacePixel) -> [u8; 4] {
    let [red, green, blue] = pixel.colour;
    [red, green, blue, pixel.alpha]
}
