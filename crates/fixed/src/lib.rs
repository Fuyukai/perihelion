//! Arithmetic with whole numbers, where 4096 stands for one.

/// The number that stands for one.
pub const ONE: i32 = 0x1000;

/// Returns the sine and the cosine of an angle, of which 65,536 make a turn.
///
/// Both stay the same for 16 units of the angle.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the values lie between -4096 and 4096"
)]
pub fn sine_cosine(angle: u16) -> [i32; 2] {
    let (sine, cosine) = (f64::from(angle >> 4) * std::f64::consts::PI / 2048.0).sin_cos();
    [sine, cosine].map(|value| (value * f64::from(ONE) + 0.5).floor() as i32)
}

/// Returns the dot product of two vectors.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the original drops the upper half of the result"
)]
pub fn dot(a: [i32; 3], b: [i32; 3]) -> i32 {
    let sum: i64 = (0..3).map(|at| i64::from(a[at]) * i64::from(b[at])).sum();
    ((sum + 0x800) >> 12) as i32
}

/// Returns the number halfway between two others.
pub const fn halfway(from: i32, to: i32) -> i32 {
    from.midpoint(to)
}

/// Returns the angle halfway between two others, on the shorter way around.
pub const fn halfway_angle(from: u16, to: u16) -> u16 {
    let turn = to.wrapping_sub(from).cast_signed();
    from.wrapping_add_signed(turn / 2)
}

/// Tells whether the second of three steps in a row is a leap to another place.
///
/// Things that move or start moving take steps of a similar size.
pub fn is_leap(steps: [u32; 3]) -> bool {
    const SLACK: u32 = 0x100;
    const FACTOR: u32 = 4;

    let [before, step, after] = steps;
    step > before
        .max(after)
        .saturating_mul(FACTOR)
        .saturating_add(SLACK)
}

/// Returns the largest distance along any axis.
pub fn stride<const AXES: usize>(from: [i32; AXES], to: [i32; AXES]) -> u32 {
    let distances = from.iter().zip(to).map(|(from, to)| from.abs_diff(to));
    distances.max().unwrap_or_default()
}

/// Returns the largest turn around any axis, on the shorter way around.
pub fn largest_turn<const AXES: usize>(from: [u16; AXES], to: [u16; AXES]) -> u32 {
    let turns = from
        .iter()
        .zip(to)
        .map(|(from, to)| u32::from(to.wrapping_sub(*from).cast_signed().unsigned_abs()));
    turns.max().unwrap_or_default()
}
