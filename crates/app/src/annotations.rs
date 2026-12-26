use std::{
    error::Error,
    fs, io,
    path::{Path, PathBuf},
};

use perihelion_decomp::{Sources, VARIABLES, annotations};
use perihelion_script::Annotations;

/// Where the source of the scripts is looked for.
const USUAL: &str = "script-source";

/// Reads what the source of the scripts says about variables.
///
/// Mistakes in a file that nobody asked for by name are only reported.
pub fn read(directory: Option<PathBuf>) -> Result<Annotations, Box<dyn Error>> {
    if let Some(directory) = directory {
        return read_from(&directory);
    }

    let usual = Path::new(USUAL);
    if !usual.join(VARIABLES).exists() {
        return Ok(Annotations::default());
    }
    Ok(read_from(usual).unwrap_or_else(|problem| {
        eprintln!("{problem}. The debugger shows the developers' names.");
        Annotations::default()
    }))
}

fn read_from(directory: &Path) -> Result<Annotations, Box<dyn Error>> {
    let path = directory.join(VARIABLES);
    let text = fs::read_to_string(&path)
        .map_err(|problem: io::Error| format!("{}: {problem}", path.display()))?;
    let sources = Sources::from([(VARIABLES.to_owned(), text)]);
    let annotations = annotations(&sources)?;

    let count = annotations.variables.len();
    println!("{count} variables have notes in {}", path.display());
    Ok(annotations)
}
