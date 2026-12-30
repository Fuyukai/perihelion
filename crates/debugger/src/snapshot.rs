use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib_with_limit};
use perihelion_game::{Game, GameData};
use perihelion_script::Scene;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// How each file starts.
const MAGIC: &[u8; 8] = b"PERISTAT";
/// The version of the format. It has to change if a game from an older file could go on in a wrong way, but not if
/// something in it has another name or type, since such a file cannot be read anyway.
const FORMAT: u8 = 1;
/// How hard to look for ways to make a file smaller, from 0 to 10.
const EFFORT: u8 = 4;
/// Bytes that the contents of a file have at most.
const SIZE_LIMIT: usize = 0x400_0000;

/// Why a save state cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SnapshotError {
    /// It is something else.
    #[error("the file is not a save state")]
    Unknown,
    /// It has another format, or another version of the game has written it.
    #[error("it is damaged, or from another version of Perihelion")]
    Version,
    /// It was made with another ROM.
    #[error("it belongs to another version of the ROM")]
    Rom,
}

/// What is known about a save state without reading all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heading {
    /// The scene that it is in.
    pub scene: Scene,
    /// How long the player had been playing, in seconds.
    pub seconds: i32,
    rom: u64,
}

impl Heading {
    /// Reads it from the start of a file.
    pub fn read(file: &[u8]) -> Result<Self, SnapshotError> {
        split(file).map(|(heading, _)| heading)
    }
}

/// A moment of a running game.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Snapshot {
    /// The game at the start of what happens at the moment.
    pub start: Game,
    /// The game as it is shown.
    pub shown: Game,
    /// Whether the next pass is for the lower screen.
    pub is_lower: bool,
}

impl Snapshot {
    /// Writes it as a file.
    pub fn write(mut self, data: &GameData) -> Result<Vec<u8>, String> {
        let heading = Heading {
            scene: self.shown.scene(),
            seconds: self.shown.world.played.seconds(),
            rom: data.fingerprint(),
        };
        self.start.pack(data);
        self.shown.pack(data);

        let mut file = [MAGIC.as_slice(), &[FORMAT]].concat();
        rmp_serde::encode::write_named(&mut file, &heading)
            .map_err(|problem| problem.to_string())?;
        let contents = rmp_serde::to_vec_named(&self).map_err(|problem| problem.to_string())?;
        file.extend(compress_to_vec_zlib(&contents, EFFORT));
        Ok(file)
    }

    /// Reads it from a file. Its games still have to be unpacked.
    pub fn read(file: &[u8], data: &GameData) -> Result<Self, SnapshotError> {
        let (heading, contents) = split(file)?;
        if heading.rom != data.fingerprint() {
            return Err(SnapshotError::Rom);
        }

        let contents = decompress_to_vec_zlib_with_limit(contents, SIZE_LIMIT)
            .map_err(|_| SnapshotError::Version)?;
        rmp_serde::from_slice(&contents).map_err(|_| SnapshotError::Version)
    }
}

/// Splits a file into its heading and its compressed contents.
fn split(file: &[u8]) -> Result<(Heading, &[u8]), SnapshotError> {
    let rest = file.strip_prefix(MAGIC).ok_or(SnapshotError::Unknown)?;
    let mut rest = rest.strip_prefix(&[FORMAT]).ok_or(SnapshotError::Version)?;
    let heading = rmp_serde::from_read(&mut rest).map_err(|_| SnapshotError::Version)?;

    Ok((heading, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_files_are_told_apart() {
        let older = [MAGIC.as_slice(), &[FORMAT - 1]].concat();
        let cut = [MAGIC.as_slice(), &[FORMAT]].concat();

        assert_eq!(Heading::read(b"garbage"), Err(SnapshotError::Unknown));
        assert_eq!(Heading::read(&older), Err(SnapshotError::Version));
        assert_eq!(Heading::read(&cut), Err(SnapshotError::Version));
    }
}
