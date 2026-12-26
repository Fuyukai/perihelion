use std::{fs, io, path::Path};

use crate::Sources;

/// Reads the source files in a directory and the ones inside of it.
pub fn read_sources(directory: &Path) -> io::Result<Sources> {
    let mut sources = Sources::new();
    read(directory, "", &mut sources)?;
    Ok(sources)
}

/// Reads the text files in a directory whose path in the source is given.
fn read(directory: &Path, start: &str, sources: &mut Sources) -> io::Result<()> {
    let named = |path: &Path, problem: io::Error| {
        io::Error::new(problem.kind(), format!("{}: {problem}", path.display()))
    };

    let entries = fs::read_dir(directory).map_err(|problem| named(directory, problem))?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let name = format!("{start}{}", entry.file_name().to_string_lossy());

        if path.is_dir() {
            read(&path, &format!("{name}/"), sources)?;
            continue;
        }
        if path.extension().is_some_and(|extension| extension == "txt") {
            let text = fs::read_to_string(&path).map_err(|problem| named(&path, problem))?;
            sources.insert(name, text);
        }
    }
    Ok(())
}
