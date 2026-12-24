use std::{error::Error, fs, path::Path};

use perihelion_graphics::{Backing, Geometry, HEIGHT, SpacePixel, TextureMemory, WIDTH, draw};

use crate::recording::{Entry, read, words};

const TEXEL_BYTES: usize = 0x8_0000;

/// Draws the pictures of a recording, and prints those that differ from the recorded ones.
///
/// `prefix` is what `geometry` was given in the script of `autodocs/tools/melon`.
pub fn compare(prefix: &str, output: Option<&Path>) -> Result<(), Box<dyn Error>> {
    let mut geometry = Geometry::default();
    let mut textures = TextureMemory::default();
    let [mut pictures, mut different] = [0; 2];

    for entry in read(prefix)? {
        let (value, settings) = match entry {
            Entry::Command(command) => {
                geometry.run(&command);
                continue;
            }
            Entry::Picture { number, settings } => (number, settings),
        };

        if let Ok(memory) = fs::read(format!("{prefix}{value:05}.vram")) {
            let (texels, palettes) = memory.split_at(TEXEL_BYTES);
            textures = TextureMemory {
                texels: texels.to_vec(),
                palettes: palettes.to_vec(),
            };
        }

        let original = fs::read(format!("{prefix}{value:05}.3d"))?;
        let picture = draw(&geometry, &textures, &backing(&settings));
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
