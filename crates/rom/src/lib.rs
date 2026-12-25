//! Read-only access to the files stored in a Nintendo DS ROM image.

use std::{collections::BTreeMap, ops::Range, path::Path};

use thiserror::Error;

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
}

/// A ROM image with an index of its named files.
#[derive(Debug, Clone)]
pub struct Rom {
    image: Vec<u8>,
    files: BTreeMap<String, Range<usize>>,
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
            .map(|range| &self.image[range.clone()])
            .ok_or_else(|| RomError::MissingFile(path.to_owned()))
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
            self.files.insert(path, range);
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
