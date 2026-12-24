//! Reads the emulated memory stored in melonDS 1.1 save states.

use std::path::Path;

use thiserror::Error;

const SUPPORTED_MAJOR: u16 = 13;
const HEADER_SIZE: usize = 16;
const MAIN_RAM_BASE: u32 = 0x0200_0000;
const MAIN_RAM_SIZE: usize = 0x40_0000;
const ITCM_BASE: u32 = 0x01ff_8000;
const ITCM_SIZE: usize = 0x8000;
const DTCM_BASE: u32 = 0x027e_0000;
const DTCM_SIZE: usize = 0x4000;
/// Size of the CP15 registers that precede the tightly coupled memories.
const CP15_REGISTERS: usize = 12;
/// Size of what precedes the backup memory of the game card.
const CARD_REGISTERS: usize = 16;
const CARD_SIZE: usize = 0x4_0000;

/// An error raised while opening a save state.
#[derive(Debug, Error)]
pub enum StateError {
    /// The file could not be read from disk.
    #[error("could not read the save state: {0}")]
    Io(#[from] std::io::Error),
    /// The file is not a melonDS save state.
    #[error("not a melonDS save state")]
    BadMagic,
    /// The save state was written by an incompatible melonDS version.
    #[error("save state version {0} is not supported (expected {SUPPORTED_MAJOR})")]
    Version(u16),
    /// A required section is absent or too short.
    #[error("save state section {0} is missing or truncated")]
    Section(&'static str),
}

/// The ARM9-visible memory of a paused game.
#[derive(Debug, Clone)]
pub struct Memory {
    main: Vec<u8>,
    itcm: Vec<u8>,
    dtcm: Vec<u8>,
    card: Vec<u8>,
}

impl Memory {
    /// Reads the memory of a save state file.
    pub fn open(path: &Path) -> Result<Self, StateError> {
        Self::from_state(&std::fs::read(path)?)
    }

    /// Reads the memory of a save state that is already loaded.
    pub fn from_state(state: &[u8]) -> Result<Self, StateError> {
        if !state.starts_with(b"MELN") || state.len() < HEADER_SIZE {
            return Err(StateError::BadMagic);
        }

        let major = u16::from_le_bytes([state[4], state[5]]);
        if major != SUPPORTED_MAJOR {
            return Err(StateError::Version(major));
        }

        // The console section starts with a configuration word.
        let main = section(state, "NDSG", 4, MAIN_RAM_SIZE)?;
        let itcm = section(state, "CP15", CP15_REGISTERS, ITCM_SIZE)?;
        let dtcm = section(state, "CP15", CP15_REGISTERS + ITCM_SIZE, DTCM_SIZE)?;

        let card = section(state, "NDCS", CARD_REGISTERS, CARD_SIZE)?;

        Ok(Self {
            card: card.to_vec(),
            main: main.to_vec(),
            itcm: itcm.to_vec(),
            dtcm: dtcm.to_vec(),
        })
    }

    /// Returns the backup memory of the game card.
    pub fn card(&self) -> &[u8] {
        &self.card
    }

    /// Returns the bytes from an address to the end of its memory region.
    pub fn tail(&self, address: u32) -> Option<&[u8]> {
        let (region, base) = match address {
            ITCM_BASE..MAIN_RAM_BASE => (&self.itcm, ITCM_BASE),
            DTCM_BASE..0x0280_0000 => (&self.dtcm, DTCM_BASE),
            _ => (&self.main, MAIN_RAM_BASE),
        };

        region.get(address.checked_sub(base)? as usize..)
    }

    /// Reads a halfword, or zero if the address is not backed by memory.
    pub fn u16(&self, address: u32) -> u16 {
        self.tail(address)
            .and_then(<[u8]>::first_chunk)
            .map_or(0, |bytes| u16::from_le_bytes(*bytes))
    }

    /// Reads a word, or zero if the address is not backed by memory.
    pub fn u32(&self, address: u32) -> u32 {
        self.tail(address)
            .and_then(<[u8]>::first_chunk)
            .map_or(0, |bytes| u32::from_le_bytes(*bytes))
    }

    /// Overwrites main memory, ignoring any part outside of it.
    pub fn write_main(&mut self, address: u32, bytes: &[u8]) {
        let Some(start) = address.checked_sub(MAIN_RAM_BASE) else {
            return;
        };
        let start = start as usize;
        if let Some(target) = self.main.get_mut(start..start + bytes.len()) {
            target.copy_from_slice(bytes);
        }
    }
}

fn section<'state>(
    state: &'state [u8],
    name: &'static str,
    offset: usize,
    length: usize,
) -> Result<&'state [u8], StateError> {
    let mut rest = &state[HEADER_SIZE..];

    while let Some(header) = rest.first_chunk::<HEADER_SIZE>() {
        let size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if size < HEADER_SIZE || size > rest.len() {
            break;
        }

        if header.starts_with(name.as_bytes()) {
            let start = HEADER_SIZE + offset;
            return rest[..size]
                .get(start..start + length)
                .ok_or(StateError::Section(name));
        }

        rest = &rest[size..];
    }

    Err(StateError::Section(name))
}
