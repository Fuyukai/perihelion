use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use clap::Subcommand;
use perihelion_decomp::{
    DecompError, Sources, compile, decompile, describe, describe_script, label_exits, read_sources,
    rename, rename_value, tidy, write_comment, write_label,
};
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
        /// The new name. A value loses its name without it.
        #[arg(required_unless_present = "value")]
        new: Option<String>,
        /// The value that gets the name, instead of the variable.
        #[arg(long)]
        value: Option<u16>,
    },
    /// Says what a variable or a script is for.
    Describe {
        /// Directory with the files.
        directory: PathBuf,
        /// Name of the variable, or number of the script.
        name: String,
        /// The description. Without it, there is none afterwards.
        #[arg(default_value = "", allow_hyphen_values = true)]
        about: String,
    },
    /// Writes a comment above a line of a script, in place of the one there.
    Comment {
        /// Directory with the files.
        directory: PathBuf,
        /// Number of the script, in decimal or prefixed hexadecimal.
        #[arg(value_parser = crate::parse_group)]
        script: u16,
        /// Number of the line in its file.
        line: usize,
        /// The comment. Without it, there is none afterwards.
        #[arg(default_value = "", allow_hyphen_values = true)]
        text: String,
        /// Changes nothing unless the line says this.
        #[arg(long, allow_hyphen_values = true)]
        expect: Option<String>,
    },
    /// Gives a segment of a script a label, which the jumps to it say then.
    Label {
        /// Directory with the files.
        directory: PathBuf,
        /// Number of the script, in decimal or prefixed hexadecimal.
        #[arg(value_parser = crate::parse_group)]
        script: u16,
        /// Number of the segment in the script.
        segment: u16,
        /// The label. The segment loses the one it has without it.
        label: Option<String>,
    },
    /// Labels the segments that only return or leave for a scene, in all scripts. Other labels stay.
    LabelExits {
        /// Directory with the files.
        directory: PathBuf,
    },
    /// Writes names and labels into all scripts, after changes by hand.
    Tidy {
        /// Directory with the files.
        directory: PathBuf,
    },
}

impl Action {
    /// Does it, given the scripts of the game.
    pub fn run(self, script: &Script, phrasing: &Phrasing) -> Result<(), Box<dyn Error>> {
        let original = script.data();
        match self {
            Self::Decompile { directory, replace } => write(script, phrasing, &directory, replace),
            Self::Compile { directory, output } => build(original, &directory, output.as_deref()),
            Self::Rename {
                directory,
                name,
                new,
                value,
            } => change(original, &directory, |sources| match (value, new) {
                (Some(value), new) => rename_value(sources, &name, value, new.as_deref()),
                (None, Some(new)) => rename(sources, &name, &new),
                (None, None) => Ok(()),
            }),
            Self::Describe {
                directory,
                name,
                about,
            } => change(original, &directory, |sources| {
                // Names of variables do not start with a digit.
                match crate::parse_group(&name) {
                    Ok(script) => describe_script(sources, script, &about),
                    Err(_) => describe(sources, &name, &about),
                }
            }),
            Self::Comment {
                directory,
                script,
                line,
                text,
                expect,
            } => change(original, &directory, |sources| {
                write_comment(sources, script, line, &text, expect.as_deref())
            }),
            Self::Label {
                directory,
                script,
                segment,
                label,
            } => change(original, &directory, |sources| {
                write_label(sources, script, segment, label.as_deref())
            }),
            Self::LabelExits { directory } => change(original, &directory, label_exits),
            Self::Tidy { directory } => change(original, &directory, tidy),
        }
    }
}

/// Writes the source of the scripts into a directory.
fn write(
    script: &Script,
    phrasing: &Phrasing,
    directory: &Path,
    replace: bool,
) -> Result<(), Box<dyn Error>> {
    if directory.join("scripts").exists() && !replace {
        return Err("there are scripts already; --replace writes over them".into());
    }

    let sources = decompile(script, phrasing)?;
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
    let sources = read_sources(directory)?;
    let file = compile(&sources)?;
    if let Some(output) = output {
        fs::write(output, &file)?;
    }

    if let Some(first) = first_difference(original, &file) {
        println!(
            "{} bytes, the original has {}; the first difference is at {first:#x}",
            file.len(),
            original.len()
        );
    } else {
        println!("the same as the original, {} bytes", file.len());
    }
    Ok(())
}

/// Returns where two files are different.
fn first_difference(one: &[u8], other: &[u8]) -> Option<usize> {
    let first = one.iter().zip(other).position(|(one, other)| one != other);
    first.or_else(|| (one.len() != other.len()).then(|| one.len().min(other.len())))
}

/// Changes the source in a directory, and writes the files that are different then.
///
/// Says so if the scripts are not those of the game, as a change by hand may have been a mistake.
fn change(
    original: &[u8],
    directory: &Path,
    change: impl FnOnce(&mut Sources) -> Result<(), DecompError>,
) -> Result<(), Box<dyn Error>> {
    let before = read_sources(directory)?;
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
    let files = if count == 1 { "file" } else { "files" };
    println!("{count} {files} changed, and the script file stays the same");

    let file = compile(&sources)?;
    if let Some(first) = first_difference(original, &file) {
        println!("Warning: it is not the one of the game. The first difference is at {first:#x}");
    }
    Ok(())
}
