//! Numbers on the tabs of saves, in the style of those from 1 to 5 that the original has.

use perihelion_graphics::Plane;

// Colours in the bank of a tab.
const FILL: u8 = 4;
const EDGE: u8 = 5;
const TAB: u8 = 7;

/// Width of a tab without its border.
const TAB_WIDTH: i32 = 13;
/// Rows of a digit without its edge.
const HEIGHT: i32 = 18;
/// The row in the middle of a digit.
const MIDDLE: i32 = 9;
/// Row of the tab in which digits start, counted from the corner of its entry.
const TOP: i32 = 25;
/// Tiles of the tab that show digits, counted from the corner of its entry.
const TILES: [std::ops::Range<usize>; 2] = [0..2, 3..6];

/// A digit on a tab.
#[derive(Clone, Copy)]
struct Digit {
    value: usize,
    left: i32,
    width: i32,
    /// Thickness of the strokes on the right.
    thickness: i32,
}

/// Replaces the number on the tab of an entry, whose corner is at a tile.
pub fn label(plane: &mut Plane, number: usize, [x, y]: [usize; 2]) {
    let digits = digits(number);
    let [columns, rows] = TILES;

    for (row, column) in rows.flat_map(|row| columns.clone().map(move |column| (row, column))) {
        plane.draw([x + column, y + row], |[across, down], old| {
            let at = [column * 8 + across, row * 8 + down].map(|at| at as i32);
            if at[0] < TAB_WIDTH {
                colour(&digits, [at[0], at[1] - TOP])
            } else {
                old
            }
        });
    }
}

/// Places the digits of a number. A single one is as wide as those of the original.
fn digits(number: usize) -> Vec<Digit> {
    if number < 10 {
        return vec![Digit {
            value: number,
            left: 3,
            width: 7,
            thickness: 2,
        }];
    }

    [(number / 10 % 10, 2), (number % 10, 7)]
        .map(|(value, left)| Digit {
            value,
            left,
            width: 4,
            thickness: 1,
        })
        .to_vec()
}

/// Returns the colour of a pixel. Digits have an edge of one pixel.
fn colour(digits: &[Digit], [x, y]: [i32; 2]) -> u8 {
    let is_filled = |x: i32, y: i32| digits.iter().any(|digit| digit.covers([x - digit.left, y]));
    if is_filled(x, y) {
        return FILL;
    }

    let mut around = (-1..=1).flat_map(|down| (-1..=1).map(move |across| (across, down)));
    if around.any(|(across, down)| is_filled(x + across, y + down)) {
        EDGE
    } else {
        TAB
    }
}

impl Digit {
    fn covers(self, [x, y]: [i32; 2]) -> bool {
        /// The strokes of each digit: top, middle, bottom, then the upper and the lower ones on the left, and those
        /// on the right.
        const STROKES: [[bool; 7]; 10] = {
            const N: bool = false;
            const Y: bool = true;
            [
                [Y, N, Y, Y, Y, Y, Y],
                [N, N, N, N, N, N, N],
                [Y, Y, Y, N, Y, Y, N],
                [Y, Y, Y, N, N, Y, Y],
                [N, Y, N, Y, N, Y, Y],
                [Y, Y, Y, Y, N, N, Y],
                [Y, Y, Y, Y, Y, N, Y],
                [Y, N, N, N, N, Y, Y],
                [Y, Y, Y, Y, Y, Y, Y],
                [Y, Y, Y, Y, N, Y, Y],
            ]
        };

        if !(0..self.width).contains(&x) || !(0..HEIGHT).contains(&y) {
            return false;
        }
        // A one stands in the middle, with a flag.
        if self.value == 1 {
            return x == 2 || x == 1 && y == 0;
        }

        let [
            top,
            middle,
            bottom,
            upper_left,
            lower_left,
            upper_right,
            lower_right,
        ] = STROKES[self.value];
        let is_left = x == 0;
        let is_right = x >= self.width - self.thickness;

        top && y == 0
            || middle && y == MIDDLE
            || bottom && y == HEIGHT - 1
            || y <= MIDDLE && (upper_left && is_left || upper_right && is_right)
            || y >= MIDDLE && (lower_left && is_left || lower_right && is_right)
    }
}
