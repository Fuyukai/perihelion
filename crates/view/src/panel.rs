//! Pictures and numbers on planes.

use perihelion_game::{Button, Face};
use perihelion_graphics::{Backdrop, Plane};

/// Puts a step of an animation on a plane.
pub fn paint(backdrop: &Backdrop, plane: &mut Plane, animation: i32, age: u32, at: [i32; 2]) {
    let picture = usize::try_from(animation)
        .ok()
        .and_then(|animation| backdrop.animations.get(animation))
        .and_then(|animation| animation.picture(age));

    if let Some(picture) = picture {
        backdrop.paint(plane, picture, at);
    }
}

/// Returns the animation of a button, if those for ready, pressed, and off come in this order.
pub const fn look(ready: i32, button: Button) -> i32 {
    match button.face {
        Face::Ready => ready,
        Face::Pressed => ready + 1,
        Face::Off => ready + 2,
    }
}

/// Puts everything on a plane that an animation has shown until now.
pub fn play(backdrop: &Backdrop, plane: &mut Plane, animation: usize, age: u32, at: [i32; 2]) {
    let pictures = backdrop
        .animations
        .get(animation)
        .into_iter()
        .flat_map(|animation| animation.pictures(age));

    for picture in pictures {
        backdrop.paint(plane, picture, at);
    }
}

/// The animations with the digits of a number.
#[derive(Debug, Clone, Copy)]
pub struct Digits {
    /// The first of ten digits.
    pub zero: i32,
    /// What stands in front of a number.
    pub blank: i32,
}

impl From<i32> for Digits {
    /// Finds the digits that start at an animation, after a blank.
    fn from(zero: i32) -> Self {
        Self {
            zero,
            blank: zero - 1,
        }
    }
}

/// Writes a number.
pub fn number(
    show: &mut impl FnMut(i32, [i32; 2]),
    value: i32,
    width: usize,
    digits: impl Into<Digits>,
    [x, y]: [i32; 2],
) {
    let Digits { zero, blank } = digits.into();
    let text = format!("{:>width$}", value.unsigned_abs());

    for (digit, x) in text.chars().zip(x..) {
        let animation = digit
            .to_digit(10)
            .map_or(blank, |digit| zero + digit.cast_signed());
        show(animation, [x, y]);
    }
}

/// The animations with two digits of a number each.
///
/// Those of all pairs come first, and then those with a blank for the first digit.
#[derive(Debug, Clone, Copy)]
pub struct PairDigits {
    /// The pair of two zeros.
    pub zeros: i32,
    /// What stands for leading zeros, if anything does.
    pub blank: Option<i32>,
    /// What stands in front of a number below zero.
    pub minus: Option<i32>,
}

impl From<i32> for PairDigits {
    /// Finds the pairs at the start of a file, from the blank.
    fn from(blank: i32) -> Self {
        Self {
            zeros: 0,
            blank: Some(blank),
            minus: None,
        }
    }
}

/// Writes a number with two digits in each picture.
pub fn pairs(
    show: &mut impl FnMut(i32, [i32; 2]),
    value: i32,
    width: usize,
    digits: impl Into<PairDigits>,
    [x, y]: [i32; 2],
) {
    const WITHOUT_ZERO: i32 = 100;

    let digits = digits.into();
    let text = format!("{:0width$}", value.unsigned_abs());
    let pairs = text.as_bytes().as_chunks::<2>().0;
    let mut leads = true;

    for (index, ([tens, ones], x)) in pairs.iter().zip(x..).enumerate() {
        let pair = i32::from(tens - b'0') * 10 + i32::from(ones - b'0');
        if pair == 0 && leads && index + 1 < pairs.len() {
            if let Some(blank) = digits.blank {
                show(blank, [x, y]);
            }
            continue;
        }

        if leads && let Some(minus) = digits.minus.filter(|_| value < 0) {
            show(minus, [x - 1, y]);
        }
        let space = if leads && pair < 10 { WITHOUT_ZERO } else { 0 };
        leads = false;
        show(digits.zeros + pair + space, [x, y]);
    }
}
