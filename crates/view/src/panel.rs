//! Pictures and numbers on planes.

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

/// Puts everything on a plane that an animation has shown until now.
pub fn play(backdrop: &Backdrop, plane: &mut Plane, animation: usize, age: u32) {
    let pictures = backdrop
        .animations
        .get(animation)
        .into_iter()
        .flat_map(|animation| animation.pictures(age));

    for picture in pictures {
        backdrop.paint(plane, picture, [0, 0]);
    }
}

/// Writes a number, whose digits follow the animation `zero`. A blank comes before that.
pub fn number(
    show: &mut impl FnMut(i32, [i32; 2]),
    value: i32,
    width: usize,
    zero: i32,
    [x, y]: [i32; 2],
) {
    let text = format!("{:>width$}", value.unsigned_abs());

    for (digit, x) in text.chars().zip(x..) {
        let animation = digit
            .to_digit(10)
            .map_or(zero - 1, |digit| zero + digit.cast_signed());
        show(animation, [x, y]);
    }
}

/// Writes a number with two digits in each picture. A blank picture stands for leading zeros.
///
/// The pictures of all pairs come first in their file, and then those with a blank for the
/// first digit.
pub fn pairs(
    show: &mut impl FnMut(i32, [i32; 2]),
    value: i32,
    width: usize,
    blank: i32,
    [x, y]: [i32; 2],
) {
    const WITHOUT_ZERO: i32 = 100;

    let text = format!("{:0width$}", value.unsigned_abs());
    let pairs = text.as_bytes().as_chunks::<2>().0;
    let mut leads = true;

    for (index, ([tens, ones], x)) in pairs.iter().zip(x..).enumerate() {
        let pair = i32::from(tens - b'0') * 10 + i32::from(ones - b'0');
        let animation = match pair {
            0 if leads && index + 1 < pairs.len() => blank,
            0..10 if leads => pair + WITHOUT_ZERO,
            _ => pair,
        };
        leads &= animation == blank;
        show(animation, [x, y]);
    }
}
