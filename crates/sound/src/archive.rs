//! The archive that holds all music and sound effects.

use std::{ops::Range, sync::Arc};

use perihelion_rom::{Rom, RomError};
use thiserror::Error;

use crate::{
    bank::{Bank, WaveSet},
    bytes::{offset_at, u8_at, u16_at},
    wave::Wave,
};

const PATH: &str = "/data/Sound/se/ar_sounds.sdat";

/// Where each kind of entry is listed.
const SEQUENCES: usize = 0;
const COLLECTIONS: usize = 1;
const BANKS: usize = 2;
const WAVES: usize = 3;
const GROUPS: usize = 4;

const NO_WAVES: u16 = 0xffff;

/// Offset of the commands of a sequence file, and of the first entry of a collection.
const COMMANDS: usize = 0x18;
const COLLECTION_ENTRIES: usize = 0x20;

/// An error raised while opening the sound archive.
#[derive(Debug, Error)]
pub enum ArchiveError {
    /// The ROM has no sound archive.
    #[error(transparent)]
    Rom(#[from] RomError),
    /// The file has another format.
    #[error("the sound archive is damaged")]
    Damaged,
}

/// Music and sound effects, ready to be looked up.
#[derive(Debug, Clone)]
pub struct Archive {
    data: Arc<[u8]>,
    info: usize,
    files: usize,
}

/// A piece of music, or a sound effect.
#[derive(Debug, Clone)]
pub struct Piece {
    /// The commands. They address each other from the start of this data.
    pub(crate) commands: Arc<[u8]>,
    /// Where the first track starts.
    pub(crate) start: usize,
    /// The instruments.
    pub(crate) bank: Bank,
    /// Volume, up to 127.
    pub(crate) volume: u8,
    /// How important its notes are when channels run out.
    pub(crate) note_priority: u8,
    /// How important it is when too many pieces play.
    pub(crate) priority: u8,
    /// The group of pieces that it shares a limit with.
    pub(crate) group: u8,
}

impl Archive {
    /// Opens the archive in a ROM.
    pub fn open(rom: &Rom) -> Result<Self, ArchiveError> {
        let data = rom.file(PATH)?;
        if !data.starts_with(b"SDAT") {
            return Err(ArchiveError::Damaged);
        }

        Ok(Self {
            info: offset_at(data, 24),
            files: offset_at(data, 32),
            data: data.into(),
        })
    }

    /// Finds a sequence that has a file of its own, such as music.
    pub fn sequence(&self, number: u16) -> Option<Piece> {
        let entry = self.entry(SEQUENCES, number)?;
        self.piece(self.file(entry)?, 0, entry + 4)
    }

    /// Finds a sequence in one of the collections, such as a sound effect.
    pub fn effect(&self, collection: u16, number: u16) -> Option<Piece> {
        let file = self.file(self.entry(COLLECTIONS, collection)?)?;
        let list = file.start + COLLECTION_ENTRIES;
        if usize::from(number) >= offset_at(&self.data, list - 4) {
            return None;
        }

        let entry = list + usize::from(number) * 12;
        self.piece(file, offset_at(&self.data, entry), entry + 4)
    }

    /// Returns how many pieces of a group can play at once.
    pub(crate) fn limit(&self, group: u8) -> usize {
        self.entry(GROUPS, group.into())
            .map_or(1, |entry| usize::from(u8_at(&self.data, entry)))
    }

    fn piece(&self, file: Range<usize>, start: usize, settings: usize) -> Option<Piece> {
        let file = &self.data[file];
        let [volume, note_priority, priority, group] =
            [2, 3, 4, 5].map(|offset| u8_at(&self.data, settings + offset));

        Some(Piece {
            commands: file.get(offset_at(file, COMMANDS)..)?.into(),
            start,
            bank: self.bank(u16_at(&self.data, settings))?,
            volume,
            note_priority,
            priority,
            group,
        })
    }

    fn bank(&self, number: u16) -> Option<Bank> {
        let entry = self.entry(BANKS, number)?;
        let waves = [0, 1, 2, 3].map(|index| {
            let set = u16_at(&self.data, entry + 4 + index * 2);
            (set != NO_WAVES).then(|| self.waves(set)).flatten()
        });

        Some(Bank::new(&self.data[self.file(entry)?], waves))
    }

    fn waves(&self, number: u16) -> Option<WaveSet> {
        let file = &self.data[self.file(self.entry(WAVES, number)?)?];
        let count = offset_at(file, 0x38);

        let waves = (0..count.min(file.len() / 4)).map(|index| {
            let record = file.get(offset_at(file, 0x3c + index * 4)..)?;
            Wave::decode(record).map(Arc::new)
        });
        Some(Arc::new(waves.collect()))
    }

    /// Returns the place of an entry, which starts with the number of its file.
    fn entry(&self, kind: usize, number: u16) -> Option<usize> {
        let list = self.info + offset_at(&self.data, self.info + 8 + kind * 4);
        let number = usize::from(number);
        if number >= offset_at(&self.data, list) {
            return None;
        }

        let offset = offset_at(&self.data, list + 4 + number * 4);
        (offset != 0).then_some(self.info + offset)
    }

    fn file(&self, entry: usize) -> Option<Range<usize>> {
        let record = self.files + 12 + usize::from(u16_at(&self.data, entry)) * 16;
        let start = offset_at(&self.data, record);
        let end = start + offset_at(&self.data, record + 4);

        (end <= self.data.len()).then_some(start..end)
    }
}
