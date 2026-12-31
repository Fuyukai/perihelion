//! Access to the files stored in a Nintendo DS ROM image.

use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    ops::Range,
    path::{Path, PathBuf},
};

use thiserror::Error;

/// The title at the start of every version of the game, before a code that ends with the region.
const TITLE: &[u8] = b"INFIN. SPACE";
const REGION: usize = 0x0f;
const JAPAN: u8 = b'J';

const PROGRAM_HEADER: usize = 0x20;
const FNT_OFFSET: usize = 0x40;
const FAT_OFFSET: usize = 0x48;
const ROOT_DIRECTORY: u16 = 0xf000;

/// An error raised while opening a ROM or looking up one of its files.
#[derive(Debug, Error)]
pub enum RomError {
    /// The image could not be read from disk.
    #[error("could not read the ROM image: {0}")]
    Io(#[from] std::io::Error),
    /// A header or filesystem table points outside the image.
    #[error("the ROM filesystem is truncated at offset {0:#x}")]
    Truncated(usize),
    /// The image contains no file with the requested path.
    #[error("the ROM contains no file named {0}")]
    MissingFile(String),
    /// Another file starts before the new contents of a file would end.
    #[error("there is no room in the ROM for a larger {0}")]
    NoRoom(String),
}

/// Finds the first ROM image of the game in a directory, by file name.
///
/// The Japanese version does not count, since its program is a different one.
pub fn find_rom(directory: &Path) -> io::Result<Option<PathBuf>> {
    let mut paths: Vec<_> = directory
        .read_dir()?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("nds"))
        })
        .collect();
    paths.sort();

    Ok(paths.into_iter().find(|path| {
        let mut header = [0; REGION + 1];
        let read = File::open(path).and_then(|mut file| file.read_exact(&mut header));
        read.is_ok() && is_playable(&header)
    }))
}

fn is_playable(header: &[u8; REGION + 1]) -> bool {
    header.starts_with(TITLE) && header[REGION] != JAPAN
}

/// A ROM image with an index of its named files.
#[derive(Debug, Clone)]
pub struct Rom {
    image: Vec<u8>,
    files: BTreeMap<String, Entry>,
}

/// A file in the image.
#[derive(Debug, Clone)]
struct Entry {
    /// Its number in the table of files.
    id: usize,
    range: Range<usize>,
}

impl Rom {
    /// Opens and indexes the ROM image at a path.
    pub fn open(path: &Path) -> Result<Self, RomError> {
        Self::from_image(std::fs::read(path)?)
    }

    /// Indexes a ROM image that is already in memory.
    pub fn from_image(image: Vec<u8>) -> Result<Self, RomError> {
        let mut rom = Self {
            image,
            files: BTreeMap::new(),
        };
        rom.index_directory(ROOT_DIRECTORY, "")?;

        Ok(rom)
    }

    /// Returns the whole image.
    pub fn image(&self) -> &[u8] {
        &self.image
    }

    /// Returns the contents of a file, given its absolute path in the ROM.
    ///
    /// Paths are matched without regard to ASCII case, as the game does.
    pub fn file(&self, path: &str) -> Result<&[u8], RomError> {
        self.files
            .get(&path.to_ascii_lowercase())
            .map(|entry| &self.image[entry.range.clone()])
            .ok_or_else(|| RomError::MissingFile(path.to_owned()))
    }

    /// Returns the image with other contents for a file, which stays where it is.
    pub fn with_file(&self, path: &str, contents: &[u8]) -> Result<Vec<u8>, RomError> {
        let entry = self.files.get(&path.to_ascii_lowercase());
        let Entry { id, range } = entry.ok_or_else(|| RomError::MissingFile(path.to_owned()))?;

        let end = range.start + contents.len();
        let others = self.files.values().map(|entry| entry.range.start);
        let next = others.filter(|start| *start > range.start).min();
        if end > next.unwrap_or(range.end) {
            return Err(RomError::NoRoom(path.to_owned()));
        }

        let mut image = self.image.clone();
        image[range.start..end].copy_from_slice(contents);
        // The space between files looks like this, too.
        image[end..range.end.max(end)].fill(0xff);
        let field = self.u32(FAT_OFFSET)? + id * 8 + 4;
        image[field..field + 4].copy_from_slice(&(end as u32).to_le_bytes());
        Ok(image)
    }

    /// Returns the main program's bytes, from a memory address to its end.
    pub fn program(&self, address: u32) -> Option<&[u8]> {
        let start = self.u32(PROGRAM_HEADER).ok()?;
        let base = self.u32(PROGRAM_HEADER + 8).ok()?;
        let length = self.u32(PROGRAM_HEADER + 12).ok()?;
        let offset = usize::try_from(address).ok()?.checked_sub(base)?;

        self.image.get(start..start + length)?.get(offset..)
    }

    /// Iterates over the lowercase paths of every file, in order.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    fn index_directory(&mut self, id: u16, parent: &str) -> Result<(), RomError> {
        let names = self.u32(FNT_OFFSET)?;
        let entry = names + usize::from(id & 0xfff) * 8;
        let mut cursor = names + self.u32(entry)?;
        let mut file_id = usize::from(self.u16(entry + 4)?);

        loop {
            let tag = self.bytes(cursor, 1)?[0];
            if tag == 0 {
                return Ok(());
            }

            let length = usize::from(tag & 0x7f);
            let name = String::from_utf8_lossy(self.bytes(cursor + 1, length)?);
            let path = format!("{parent}/{}", name.to_ascii_lowercase());
            cursor += 1 + length;

            if tag & 0x80 != 0 {
                let child = self.u16(cursor)?;
                cursor += 2;
                self.index_directory(child, &path)?;
                continue;
            }

            let range = self.file_range(file_id)?;
            self.files.insert(path, Entry { id: file_id, range });
            file_id += 1;
        }
    }

    fn file_range(&self, id: usize) -> Result<Range<usize>, RomError> {
        let entry = self.u32(FAT_OFFSET)? + id * 8;
        let range = self.u32(entry)?..self.u32(entry + 4)?;
        if self.image.get(range.clone()).is_none() {
            return Err(RomError::Truncated(range.start));
        }

        Ok(range)
    }

    fn bytes(&self, offset: usize, length: usize) -> Result<&[u8], RomError> {
        self.image
            .get(offset..offset + length)
            .ok_or(RomError::Truncated(offset))
    }

    fn u16(&self, offset: usize) -> Result<u16, RomError> {
        let bytes = self.bytes(offset, 2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&self, offset: usize) -> Result<usize, RomError> {
        let bytes = self.bytes(offset, 4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::is_playable;

    #[test]
    fn versions_are_told_apart_by_their_header() {
        assert!(is_playable(b"INFIN. SPACEC6CE"));
        assert!(is_playable(b"INFIN. SPACEC6CP"));
        assert!(!is_playable(b"INFIN. SPACEC6CJ"));
        assert!(!is_playable(b"ANOTHER GAMEC6CE"));
    }
}
