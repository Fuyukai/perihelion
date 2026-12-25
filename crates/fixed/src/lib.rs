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
