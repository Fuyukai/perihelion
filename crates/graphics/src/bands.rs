use std::ops::Range;
#[cfg(not(target_family = "wasm"))]
use std::{panic::resume_unwind, thread};

use crate::HEIGHT;

/// Parts of the screen that are drawn at the same time.
const COUNT: usize = 4;
/// Rows of each part.
const ROWS: usize = HEIGHT / COUNT;

/// Some of the rows of a screen, at regular distances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rows {
    /// The first of them, which comes before `step`.
    pub first: usize,
    /// Distance from each to the next. The parts of a screen have to be divisible by it, and it
    /// cannot be two.
    pub step: usize,
    /// Distance between the pixels of a row that are needed, from the first one on. It is a power
    /// of two.
    pub columns: usize,
}

impl Rows {
    /// Every row.
    pub const ALL: Self = Self {
        first: 0,
        step: 1,
        columns: 1,
    };

    /// Returns how many there are.
    pub const fn count(self) -> usize {
        HEIGHT / self.step
    }

    /// Tells whether a row is one of them.
    pub const fn contains(self, row: usize) -> bool {
        row % self.step == self.first
    }
}

/// Draws the rows of a screen, several parts at a time, which each come with their row numbers.
pub(crate) fn draw_rows<Pixels: Send>(
    parts: impl Iterator<Item = Pixels>,
    draw: impl Fn(Range<usize>, Pixels) + Sync,
) {
    let parts = parts.enumerate().map(|(number, part)| {
        let first = number * ROWS;
        (first..first + ROWS, part)
    });

    #[cfg(target_family = "wasm")]
    parts.for_each(|(rows, part)| draw(rows, part));

    #[cfg(not(target_family = "wasm"))]
    thread::scope(|scope| {
        for (rows, part) in parts {
            let draw = &draw;
            scope.spawn(move || draw(rows, part));
        }
    });
}

/// Splits the pixels of all rows that are kept into the parts that are drawn at the same time.
pub(crate) fn split<Pixel>(pixels: &mut [Pixel]) -> impl Iterator<Item = &mut [Pixel]> {
    pixels.chunks_mut(pixels.len() / COUNT)
}

/// Does two things, at the same time where there are threads.
#[cfg(not(target_family = "wasm"))]
pub fn both<First, Second: Send>(
    first: impl FnOnce() -> First,
    second: impl FnOnce() -> Second + Send,
) -> (First, Second) {
    thread::scope(|scope| {
        let second = scope.spawn(second);
        let first = first();
        (
            first,
            second.join().unwrap_or_else(|panic| resume_unwind(panic)),
        )
    })
}

/// Does two things, at the same time where there are threads.
#[cfg(target_family = "wasm")]
pub fn both<First, Second>(
    first: impl FnOnce() -> First,
    second: impl FnOnce() -> Second,
) -> (First, Second) {
    (first(), second())
}
