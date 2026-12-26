use std::{
    error::Error,
    fs, io,
    path::{Path, PathBuf},
};

use clap::{Args, Parser, Subcommand};
use perihelion_decomp::{
    DecompError, Sources, change_sources, compile, decompile, describe, describe_script,
    label_exits, read_sources, rename, rename_value, set_boolean, tidy, write_comment, write_label,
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
        #[command(flatten)]
        rename: Rename,
    },
    /// Says that a variable is only true or false, which replaces the names of its values 0 and 1.
    Boolean {
        /// Directory with the files.
        directory: PathBuf,
        #[command(flatten)]
        boolean: Boolean,
    },
    /// Says what a variable or a script is for.
    Describe {
        /// Directory with the files.
        directory: PathBuf,
        #[command(flatten)]
        describe: Describe,
    },
    /// Writes a comment above a line of a script, in place of the one there.
    Comment {
        /// Directory with the files.
        directory: PathBuf,
        #[command(flatten)]
        comment: Comment,
    },
    /// Gives a segment of a script a label, which the jumps to it say then.
    Label {
        /// Directory with the files.
        directory: PathBuf,
        #[command(flatten)]
        label: Label,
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
    /// Makes many changes at once, or none of them if one fails.
    ///
    /// Each line is one of the commands that change the source, without the directory:
    /// rename OLD NEW, describe NAME "Text", and so on. Empty lines and those that start with # are left out.
    Batch {
        /// Directory with the files.
        directory: PathBuf,
        /// File with the commands. Without it, they come from the standard input.
        commands: Option<PathBuf>,
    },
}

#[derive(Debug, Args)]
#[group(skip)]
pub struct Rename {
    /// Name of the variable.
    name: String,
    /// The new name. A value loses its name without it.
    #[arg(required_unless_present = "value")]
    new: Option<String>,
    /// The value that gets the name, instead of the variable.
    #[arg(long)]
    value: Option<u16>,
}

#[derive(Debug, Args)]
#[group(skip)]
pub struct Boolean {
    /// Name of the variable.
    name: String,
    /// Makes it a number again.
    #[arg(long)]
    remove: bool,
}

#[derive(Debug, Args)]
#[group(skip)]
pub struct Describe {
    /// Name of the variable, or number of the script.
    name: String,
    /// The description. Without it, there is none afterwards.
    #[arg(default_value = "", allow_hyphen_values = true)]
    about: String,
}

#[derive(Debug, Args)]
#[group(skip)]
pub struct Comment {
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
}

#[derive(Debug, Args)]
#[group(skip)]
pub struct Label {
    /// Number of the script, in decimal or prefixed hexadecimal.
    #[arg(value_parser = crate::parse_group)]
    script: u16,
    /// Number of the segment in the script.
    segment: u16,
    /// The label. The segment loses the one it has without it.
    label: Option<String>,
}

/// A line of a batch.
#[derive(Debug, Parser)]
#[command(no_binary_name = true, disable_help_subcommand = true)]
struct Line {
    #[command(subcommand)]
    change: Change,
}

/// A change to the source that leaves the script file as it is.
#[derive(Debug, Subcommand)]
enum Change {
    Rename(Rename),
    Boolean(Boolean),
    Describe(Describe),
    Comment(Comment),
    Label(Label),
    LabelExits,
    Tidy,
}

impl Change {
    fn apply(&self, sources: &mut Sources) -> Result<(), DecompError> {
        match self {
            Self::Rename(Rename { name, new, value }) => match (value, new) {
                (Some(value), new) => rename_value(sources, name, *value, new.as_deref()),
                (None, Some(new)) => rename(sources, name, new),
                (None, None) => Ok(()),
            },
            Self::Boolean(Boolean { name, remove }) => set_boolean(sources, name, !remove),
            // Names of variables do not start with a digit.
            Self::Describe(Describe { name, about }) => match crate::parse_group(name) {
                Ok(script) => describe_script(sources, script, about),
                Err(_) => describe(sources, name, about),
            },
            Self::Comment(comment) => write_comment(
                sources,
                comment.script,
                comment.line,
                &comment.text,
                comment.expect.as_deref(),
            ),
            Self::Label(label) => {
                write_label(sources, label.script, label.segment, label.label.as_deref())
            }
            Self::LabelExits => {
                label_exits(sources);
                Ok(())
            }
            Self::Tidy => tidy(sources),
        }
    }
}

impl Action {
    /// Does it, given the scripts of the game.
    pub fn run(self, script: &Script, phrasing: &Phrasing) -> Result<(), Box<dyn Error>> {
        let original = script.data();
        match self {
            Self::Decompile { directory, replace } => write(script, phrasing, &directory, replace),
            Self::Compile { directory, output } => build(original, &directory, output.as_deref()),
            Self::Rename { directory, rename } => {
                change(original, &directory, &[(1, Change::Rename(rename))])
            }
            Self::Boolean { directory, boolean } => {
                change(original, &directory, &[(1, Change::Boolean(boolean))])
            }
            Self::Describe {
                directory,
                describe,
            } => change(original, &directory, &[(1, Change::Describe(describe))]),
            Self::Comment { directory, comment } => {
                change(original, &directory, &[(1, Change::Comment(comment))])
            }
            Self::Label { directory, label } => {
                change(original, &directory, &[(1, Change::Label(label))])
            }
            Self::LabelExits { directory } => {
                change(original, &directory, &[(1, Change::LabelExits)])
            }
            Self::Tidy { directory } => change(original, &directory, &[(1, Change::Tidy)]),
            Self::Batch {
                directory,
                commands,
            } => {
                let text =
                    commands.map_or_else(|| io::read_to_string(io::stdin()), fs::read_to_string)?;
                change(original, &directory, &read_batch(&text)?)
            }
        }
    }
}

/// Reads the commands of a batch, with the numbers of the lines that they start in.
fn read_batch(text: &str) -> Result<Vec<(usize, Change)>, Box<dyn Error>> {
    let mut changes = Vec::new();
    let mut lines = (1..).zip(text.lines());
    while let Some((number, line)) = lines.next() {
        // Text in quotes can go on in the next line.
        let mut command = line.to_owned();
        let words = loop {
            if let Some(words) = shlex::split(&command) {
                break words;
            }
            let (_, next) = lines
                .next()
                .ok_or_else(|| format!("line {number}: a quotation mark is missing"))?;
            command.push('\n');
            command.push_str(next);
        };
        if words.is_empty() {
            continue;
        }

        let line =
            Line::try_parse_from(words).map_err(|problem| format!("line {number}: {problem}"))?;
        changes.push((number, line.change));
    }
    Ok(changes)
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
    changes: &[(usize, Change)],
) -> Result<(), Box<dyn Error>> {
    let before = read_sources(directory)?;
    let mut sources = before.clone();
    let file = change_sources(&mut sources, |sources| {
        for (number, change) in changes {
            change.apply(sources).map_err(|problem| match changes {
                [_] => problem.to_string(),
                _ => format!("line {number}: {problem}. Nothing has changed"),
            })?;
        }
        Ok::<_, Box<dyn Error>>(())
    })?;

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

    if let Some(first) = first_difference(original, &file) {
        println!("Warning: it is not the one of the game. The first difference is at {first:#x}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batches_have_a_command_on_each_line() {
        let text = "# Names\nrename A B\n\nrename B Owned --value 2\ndescribe B 'One.\nTwo.'\nlabel-exits\n";
        let changes = read_batch(text).unwrap();
        let numbers: Vec<_> = changes.iter().map(|(number, _)| *number).collect();
        assert_eq!(numbers, [2, 4, 5, 7]);
        assert!(
            matches!(&changes[2].1, Change::Describe(describe) if describe.about == "One.\nTwo.")
        );

        for (text, start) in [
            ("tidy\nrename A", "line 2: "),
            ("tidy\n\ndescribe A 'x", "line 3: "),
        ] {
            assert!(read_batch(text).unwrap_err().to_string().starts_with(start));
        }
    }
}
