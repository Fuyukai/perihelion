//! Decodes the films of the game (`.mo`).
//!
//! The way in which pictures are coded was learned from FFmpeg's decoder for Mobiclip
//! (`libavcodec/mobiclip.c`), and its tables come from there. It is copyright 2015-2016
//! Florian Nouwt, 2017 Adib Surani, and 2020 Paul B Mahol, under the GNU Lesser General
//! Public License, version 2.1 or later. The container and the colours follow the game.

mod bits;
mod decoder;
mod intra;
mod picture;
mod tables;

use std::ops::Range;

use decoder::Decoder;

/// A film, and the picture of it that was shown last.
#[derive(Debug, Clone)]
pub struct Film {
    /// Width and height of its pictures.
    pub size: [usize; 2],
    file: Vec<u8>,
    chunks: Vec<Range<usize>>,
    /// Numbers of the pictures that do not depend on others.
    keys: Vec<usize>,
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

        let size = [word(file, 0x0c)?, word(file, 0x10)?];
        let is_valid = size
            .iter()
            .zip(LARGEST)
            .all(|(size, largest)| (BLOCK..=largest).contains(size) && size.is_multiple_of(BLOCK));
        if !file.starts_with(b"MODS") || !is_valid {
            return None;
        }

        let (table, key_count) = (word(file, 0x28)?, word(file, 0x2c)?);
        let keys = (0..key_count)
            .map(|index| word(file, table + index * 8))
            .collect::<Option<Vec<_>>>()?;

        // The file says how many there are, but only its real length limits them.
        let mut start = word(file, table + 4)?;
        let mut chunks = Vec::new();
        for _ in 0..word(file, 0x08)? {
            let first = start + 4;
            start = first + (word(file, start)? >> 14);
            if start > file.len() {
                return None;
            }
            chunks.push(first..start);
        }

        (!chunks.is_empty()).then(|| Self {
            size,
            file: file.to_vec(),
            chunks,
            keys,
            decoder: Decoder::new(size),
            next: 0,
            colours: Vec::new(),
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
                self.decoder.decode(self.file.get(chunk.clone())?)?;
            }
            self.next = number + 1;
            self.colours = self.decoder.latest().colours();
        }

        Some(&self.colours)
    }
}

/// Reads a number of 32 bits.
fn word(file: &[u8], at: usize) -> Option<usize> {
    let bytes = file.get(at..)?.first_chunk()?;
    usize::try_from(u32::from_le_bytes(*bytes)).ok()
}
