use std::{
    error::Error,
    path::{Path, PathBuf},
    sync::Arc,
};

use perihelion_decomp::{VARIABLES, annotations, comments, read_sources};
use perihelion_game::GameData;
use perihelion_rom::Rom;
use perihelion_script::{Annotations, Phrasing};

/// Where the source of the scripts is looked for.
const USUAL: &str = "script-source";

/// Reads names and comments from the source of the scripts.
///
/// The source belongs to the scripts as they are in the ROM, without fixes. Mistakes in files that nobody asked for
/// by name are only reported.
pub fn read(directory: Option<PathBuf>, rom: &Arc<Rom>) -> Result<Annotations, Box<dyn Error>> {
    if let Some(directory) = directory {
        return read_from(&directory, rom);
    }

    let usual = Path::new(USUAL);
    if !usual.join(VARIABLES).exists() {
        return Ok(Annotations::default());
    }
    Ok(read_from(usual, rom).unwrap_or_else(|problem| {
        eprintln!("{problem}. The debugger shows no names and comments of yours.");
        Annotations::default()
    }))
}

fn read_from(directory: &Path, rom: &Arc<Rom>) -> Result<Annotations, Box<dyn Error>> {
    let sources = read_sources(directory)?;
    let data = GameData::load(Arc::clone(rom))?;
    let phrasing = Phrasing::new(&data.script, data.variables.clone(), data.speakers.clone())?;
    let annotations = Annotations {
        comments: comments(&sources, &data.script, &phrasing)?,
        ..annotations(&sources)?
    };

    println!(
        "{} has notes on {} variables, and {} comments",
        directory.display(),
        annotations.variables.len(),
        annotations.comments.values().map(Vec::len).sum::<usize>()
    );
    Ok(annotations)
}
