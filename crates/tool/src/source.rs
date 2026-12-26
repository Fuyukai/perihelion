use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use clap::Subcommand;
use perihelion_decomp::{DecompError, Sources, compile, decompile};
use perihelion_script::{Phrasing, Script};

/// What to do with the source of the scripts.
#[derive(Debug, Subcommand)]
pub enum Action {
    /// Writes the source of all scripts into files.
    Decompile {
        /// Directory that receives the files.
        directory: PathBuf,
        /// Writes over files that are there already.
        #[arg(long)]
        replace: bool,
    },
    /// Makes a script file from its source, and compares it with the original.
    Compile {
        /// Directory with the files.
        directory: PathBuf,
        /// File that receives the script file.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Gives a variable or one of its values another name, in all files of the source.
    Rename {
        /// Directory with the files.
        directory: PathBuf,
        /// Name of the variable.
        name: String,
        /// The new name.
        new: String,
        /// The value that gets the name, instead of the variable.
        #[arg(long)]
        value: Option<u16>,
    },
    /// Writes the names in `variables.txt` into all scripts, after changes by hand.
    Tidy {
        /// Directory with the files.
        directory: PathBuf,
    },
}

impl Action {
    /// Does it, given the script file of the game.
    pub fn run(
        self,
        original: &[u8],
        script: &Script,
        phrasing: &Phrasing,
    ) -> Result<(), Box<dyn Error>> {
        match self {
            Self::Decompile { directory, replace } => {
                write(original, script, phrasing, &directory, replace)
            }
            Self::Compile { directory, output } => build(original, &directory, output.as_deref()),
            Self::Rename {
                directory,
                name,
                new,
                value,
            } => change(&directory, |sources| {
                perihelion_decomp::rename(sources, &name, &new, value)
            }),
            Self::Tidy { directory } => change(&directory, perihelion_decomp::tidy),
        }
    }
}

/// Writes the source of the scripts into a directory.
fn write(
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
fn build(original: &[u8], directory: &Path, output: Option<&Path>) -> Result<(), Box<dyn Error>> {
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

/// Changes the source in a directory, and writes the files that are different then.
fn change(
    directory: &Path,
    change: impl FnOnce(&mut Sources) -> Result<(), DecompError>,
) -> Result<(), Box<dyn Error>> {
    let mut before = Sources::new();
    read(directory, directory, &mut before)?;
    let mut sources = before.clone();
    change(&mut sources)?;

    let changed = sources
        .iter()
        .filter(|(path, text)| before.get(*path) != Some(text));
    let mut count = 0;
    for (path, text) in changed {
        fs::write(directory.join(path), text)?;
        count += 1;
    }
    println!("{count} files changed, which give the same script file");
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
