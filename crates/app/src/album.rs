use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
};

/// The directory with the pictures that the player takes.
#[derive(Debug)]
pub struct Album {
    /// Where it is. It is created with the first picture.
    pub directory: PathBuf,
}

impl Album {
    /// Adds a picture of a scene, and returns where it is.
    ///
    /// Pictures are numbered, so that they stay in order.
    pub fn add(&self, scene: &str, file: &[u8]) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.directory)?;

        let mut last = 0;
        for entry in fs::read_dir(&self.directory)? {
            last = last.max(number(&entry?.file_name().to_string_lossy()));
        }

        // Nothing that exists is replaced.
        let path = self.directory.join(format!("{:04} {scene}.png", last + 1));
        fs::File::create_new(&path)?.write_all(file)?;
        Ok(path)
    }
}

/// Returns the number at the start of a name, or zero.
fn number(name: &str) -> u32 {
    let end = name.find(|letter: char| !letter.is_ascii_digit());
    name[..end.unwrap_or(name.len())].parse().unwrap_or(0)
}

/// Returns where pictures go unless the player says otherwise.
pub fn default_directory() -> Option<PathBuf> {
    Some(env::home_dir()?.join("Pictures").join("Perihelion"))
}
