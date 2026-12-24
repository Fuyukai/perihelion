use std::{error::Error, fs, path::Path};

use perihelion_graphics::{Backing, Fog, Geometry, HEIGHT, TextureMemory, WIDTH, draw};

use crate::recording::{Entry, bytes, difference, read, words};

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

        let picture = draw(&geometry, &textures, &backing(&settings));

        pictures += 1;
        if let Some(difference) = difference(prefix, value, &picture)? {
            different += 1;
            println!("picture {value}: {difference}");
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
    const OUTLINES: u32 = 1 << 5;
    const FOG: u32 = 1 << 7;

    let [control, _, clear, _, fog, fog_start] = words(settings);
    let table = &settings[24..];
    let lines = &settings[88..];
    // The first density is there twice.
    let densities = &settings[105..];

    Backing {
        colour: (clear & 0x7fff) as u16,
        alpha: (clear >> 16 & 31) as u8,
        highlights: std::array::from_fn(|at| {
            u16::from_le_bytes([table[at * 2], table[at * 2 + 1]])
        }),
        outlines: (control & OUTLINES != 0).then(|| {
            std::array::from_fn(|at| u16::from_le_bytes([lines[at * 2], lines[at * 2 + 1]]))
        }),
        fog: (control & FOG != 0).then(|| Fog {
            colour: (fog & 0x7fff) as u16,
            alpha: (fog >> 16 & 31) as u8,
            start: fog_start.cast_signed(),
            halvings: control >> 8 & 15,
            densities: std::array::from_fn(|at| densities[at]),
        }),
    }
}
