//! Decodes the films of the game (`.mo`).
//!
//! The way in which pictures are coded was learned from FFmpeg's decoder for Mobiclip
//! (`libavcodec/mobiclip.c`), and its tables come from there. It is copyright 2015-2016
//! Florian Nouwt, 2017 Adib Surani, and 2020 Paul B Mahol, under the GNU Lesser General
//! Public License, version 2.1 or later. The container, the colours, and the sound follow the game.

mod bits;
mod bytes;
mod decoder;
mod intra;
mod picture;
mod sound;
mod tables;

use std::{collections::VecDeque, ops::Range, sync::Arc};

use bytes::{short, word};
use decoder::Decoder;
use sound::Voice;

pub use sound::BLOCK_SAMPLES;

/// Part of a film with a picture, and the sound that comes after it.
#[derive(Debug, Clone)]
struct Chunk {
    data: Range<usize>,
    /// How many blocks of sound it has.
    blocks: usize,
}

/// What a film says about itself.
#[derive(Debug, Clone, Default)]
pub struct Header {
    /// The number of pictures.
    pub length: u32,
    /// Pictures in a second, with 24 bits after the point.
    pub rate: u32,
    /// The sound, if there is any.
    pub sound: Option<SoundHeader>,
}

/// What a film says about its sound.
#[derive(Debug, Clone)]
pub struct SoundHeader {
    /// Samples per second.
    pub rate: u32,
    /// The number of blocks that come with each picture.
    pub blocks: Vec<usize>,
}
/// A film, and the picture of it that was shown last.
#[derive(Debug, Clone)]
pub struct Film {
    /// Width and height of its pictures.
    pub size: [usize; 2],
    file: Arc<[u8]>,
    chunks: Arc<[Chunk]>,
    /// Numbers of the pictures that do not depend on others.
    keys: Arc<[usize]>,
    decoder: Decoder,
    /// Number of the picture that comes after the last one.
    next: usize,
    colours: Vec<u16>,
}

impl Film {
    /// Reads a file. Returns nothing if it is damaged, or larger than a screen.
    pub fn parse(file: &[u8]) -> Option<Self> {
        const LARGEST: [usize; 2] = [256, 192];
        const BLOCK: usize = 16;

        let number = |at| word(file, at).and_then(|number| usize::try_from(number).ok());
        let size = [number(0x0c)?, number(0x10)?];
        let is_valid = size
            .iter()
            .zip(LARGEST)
            .all(|(size, largest)| (BLOCK..=largest).contains(size) && size.is_multiple_of(BLOCK));
        if !file.starts_with(b"MODS") || !is_valid {
            return None;
        }

        let (table, key_count) = (number(0x28)?, number(0x2c)?);
        let chunks = chunks(file)?;
        let keys = (0..key_count)
            .map(|index| number(table + index * 8))
            .collect::<Option<_>>()?;

        (!chunks.is_empty()).then(|| Self {
            size,
            file: file.into(),
            chunks: chunks.into(),
            keys,
            decoder: Decoder::new(size),
            next: 0,
            colours: Vec::new(),
        })
    }

    /// Reads what a file says about itself, or nothing if it is no film.
    pub fn header(file: &[u8]) -> Option<Header> {
        if !file.starts_with(b"MODS") {
            return None;
        }

        let sound = match short(file, 0x18)? {
            0 => None,
            _ => Some(SoundHeader {
                rate: word(file, 0x1c)?,
                blocks: chunks(file)?.iter().map(|chunk| chunk.blocks).collect(),
            }),
        };

        Some(Header {
            length: word(file, 0x08)?,
            rate: word(file, 0x14)?,
            sound,
        })
    }

    /// Returns the number of pictures.
    pub fn length(&self) -> usize {
        self.chunks.len()
    }

    /// Returns the colours of a picture row by row, or nothing if it is damaged.
    ///
    /// This is fastest when pictures are asked for in order.
    pub fn picture(&mut self, number: usize) -> Option<&[u16]> {
        if number + 1 != self.next || self.colours.is_empty() {
            let key = self.keys.iter().rev().find(|key| **key <= number)?;
            if number < self.next || *key > self.next {
                self.next = *key;
            }

            for chunk in self.chunks.get(self.next..=number)? {
                self.decoder.decode(self.file.get(chunk.data.clone())?)?;
            }
            self.next = number + 1;
            self.colours = self.decoder.latest().colours();
        }

        Some(&self.colours)
    }

    /// Returns the sound of the film from its start, if it has any.
    pub fn sound(&self) -> Option<Soundtrack> {
        /// The only format in the game, with one channel.
        const FORMAT: [u16; 2] = [1, 1];

        let format = [short(&self.file, 0x18)?, short(&self.file, 0x1a)?];
        let tables = usize::try_from(word(&self.file, 0x24)?).ok()?;
        if format != FORMAT {
            return None;
        }

        Some(Soundtrack {
            rate: word(&self.file, 0x1c)?,
            file: Arc::clone(&self.file),
            chunks: Arc::clone(&self.chunks),
            decoder: Decoder::new(self.size),
            voice: Voice::new(self.file.get(tables..)?)?,
            next: 0,
            ready: VecDeque::new(),
        })
    }
}

/// Finds the pictures of a film, each with the sound that comes with it.
fn chunks(file: &[u8]) -> Option<Vec<Chunk>> {
    let number = |at| word(file, at).and_then(|number| usize::try_from(number).ok());

    // The file says how many there are, but only its real length limits them.
    let mut start = number(number(0x28)? + 4)?;
    let mut chunks = Vec::new();
    for _ in 0..number(0x08)? {
        let head = number(start)?;
        let first = start + 4;
        start = first + (head >> 14);
        if start > file.len() {
            return None;
        }

        chunks.push(Chunk {
            data: first..start,
            blocks: head & 0x3fff,
        });
    }

    Some(chunks)
}

/// The sound of a film, which decodes as it plays.
#[derive(Debug, Clone)]
pub struct Soundtrack {
    /// Samples per second.
    pub rate: u32,
    file: Arc<[u8]>,
    chunks: Arc<[Chunk]>,
    /// The sound of a chunk starts where its picture ends, so that has to be decoded too.
    decoder: Decoder,
    voice: Voice,
    next: usize,
    ready: VecDeque<i16>,
}

impl Soundtrack {
    /// Decodes the sound of the next chunk. Returns nothing at the end, or if it is damaged.
    fn advance(&mut self) -> Option<()> {
        /// What another format needs to start anew. It is there in this one too.
        const STATE_SIZE: usize = 4;

        let chunk = self.chunks.get(self.next)?;
        let data = self.file.get(chunk.data.clone())?;
        let mut start = self.decoder.decode(data)?;
        if decoder::is_key(data) {
            start += STATE_SIZE;
        }
        self.next += 1;

        for _ in 0..chunk.blocks {
            let (sound, size) = self.voice.decode(data.get(start..)?)?;
            self.ready.extend(sound);
            start += size;
        }

        Some(())
    }
}

impl Iterator for Soundtrack {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        while self.ready.is_empty() {
            self.advance()?;
        }

        self.ready.pop_front()
    }
}
