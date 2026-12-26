use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use perihelion_decomp::{Sources, compile, decompile};
use perihelion_script::{Phrasing, Script};

/// Writes the source of the scripts into a directory.
pub fn write(
    file: &[u8],
    script: &Script,
    phrasing: &Phrasing,
    directory: &Path,
    replace: bool,
) -> Result<(), Box<dyn Error>> {
    if directory.join("scripts").exists() && !replace {
        return Err("there are scripts already; --replace writes over them".into());
    }

    let sources = decompile(file, script, phrasing)?;
    for (path, text) in &sources {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().unwrap_or(directory))?;
        fs::write(path, text)?;
    }

    println!("{} files, which give the same script file", sources.len());
    Ok(())
}

/// Makes a script file from its source, and tells whether it is the one of the game.
pub fn build(
    original: &[u8],
    directory: &Path,
    output: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    let mut sources = Sources::new();
    read(directory, directory, &mut sources)?;
    let file = compile(&sources)?;
    if let Some(output) = output {
        fs::write(output, &file)?;
    }

    let first = original
        .iter()
        .zip(&file)
        .position(|(one, other)| one != other);
    if original == file {
        println!("the same as the original, {} bytes", file.len());
    } else {
        let first = first.unwrap_or(original.len().min(file.len()));
        println!(
            "{} bytes, the original has {}; the first difference is at {first:#x}",
            file.len(),
            original.len()
        );
    }
    Ok(())
}

/// Collects the text files in a directory and the ones inside of it.
fn read(root: &Path, directory: &Path, sources: &mut Sources) -> Result<(), Box<dyn Error>> {
    let entries =
        fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    for entry in entries {
        let path: PathBuf = entry?.path();
        if path.is_dir() {
            read(root, &path, sources)?;
            continue;
        }
        if path.extension().is_none_or(|extension| extension != "txt") {
            continue;
        }

        let parts = path.strip_prefix(root)?.components();
        let parts: Vec<_> = parts
            .map(|part| part.as_os_str().to_string_lossy())
            .collect();
        sources.insert(parts.join("/"), fs::read_to_string(&path)?);
    }
    Ok(())
}
