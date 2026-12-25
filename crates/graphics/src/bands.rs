use std::{ops::Range, thread};

use crate::{HEIGHT, WIDTH};

/// Parts of the screen that are drawn at the same time.
const COUNT: usize = 4;
/// Rows of each part.
const ROWS: usize = HEIGHT / COUNT;

/// Draws the rows of a screen, several parts at a time, which each come with their row numbers.
pub(crate) fn draw_rows<Pixels: Send>(
    parts: impl Iterator<Item = Pixels>,
    draw: impl Fn(Range<usize>, Pixels) + Sync,
) {
    thread::scope(|scope| {
        for (number, part) in parts.enumerate() {
            let first = number * ROWS;
            let draw = &draw;
            scope.spawn(move || draw(first..first + ROWS, part));
        }
    });
}

/// Splits the pixels of a screen into the parts that are drawn at the same time.
pub(crate) fn split<Pixel>(pixels: &mut [Pixel]) -> impl Iterator<Item = &mut [Pixel]> {
    pixels.chunks_mut(ROWS * WIDTH)
}
