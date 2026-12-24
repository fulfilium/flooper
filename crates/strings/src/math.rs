//! The few functions that the samples depend on, from `+ − × ÷ √` alone, so that each target gives the same bits.

use std::f64::consts::{LN_2, PI, SQRT_2};

/// How many modes turn at once. On wasm32 each hot loop over them asks for `simd128`: without it they take four times as long.
pub const LANES: usize = 8;
pub type Lane = [f32; LANES];

pub fn lanes(f: impl FnMut(usize) -> f32) -> Lane {
    std::array::from_fn(f)
}

/// `eˣ`, for any `x` whose answer is a normal number.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn exp(x: f64) -> f64 {
    let halvings = (x / LN_2 + 0.5).floor();
    let rest = x - halvings * LN_2;
    let series = (1..=13)
        .rev()
        .fold(1.0, |sum, n| 1.0 + sum * rest / f64::from(n));
    series * f64::from_bits(((halvings as i64 + 1023) as u64) << 52)
}

/// The natural logarithm of a positive normal number.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_wrap)]
pub fn ln(x: f64) -> f64 {
    let bits = x.to_bits();
    let mut halvings = (bits >> 52) as i64 - 1023;
    let mut rest = f64::from_bits(bits & ((1 << 52) - 1) | 1023 << 52);
    if rest > SQRT_2 {
        rest /= 2.0;
        halvings += 1;
    }
    let part = (rest - 1.0) / (rest + 1.0);
    let square = part * part;
    let series = (0..=11)
        .rev()
        .fold(0.0, |sum, n| sum * square + 1.0 / f64::from(2 * n + 1));
    halvings as f64 * LN_2 + 2.0 * part * series
}

pub fn power(base: f64, exponent: f64) -> f64 {
    exp(exponent * ln(base))
}

/// The sine and the cosine of `x`.
pub fn sin_cos(x: f64) -> (f64, f64) {
    let half = (x - (x / (2.0 * PI) + 0.5).floor() * 2.0 * PI) / 2.0;
    let square = half * half;
    let odd = (1..=9).rev().fold(1.0, |sum, n| {
        1.0 - sum * square / f64::from(2 * n * (2 * n + 1))
    });
    let even = (1..=9).rev().fold(1.0, |sum, n| {
        1.0 - sum * square / f64::from(2 * n * (2 * n - 1))
    });
    let (sin, cos) = (half * odd, even);
    (2.0 * sin * cos, 1.0 - 2.0 * sin * sin)
}

/// One step of eight decaying rotations: `(d cos ω, d sin ω)`, for angles in `[0, π]` and `d` near `e⁻ˣ` and at most 1.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
pub fn rotation(angle: &Lane, loss: &Lane) -> [Lane; 2] {
    // The series of the sine and of the cosine, each step against the one before.
    const SIN: [f32; 6] = [
        1.0 / 6.0,
        1.0 / 20.0,
        1.0 / 42.0,
        1.0 / 72.0,
        1.0 / 110.0,
        1.0 / 156.0,
    ];
    const COS: [f32; 6] = [
        1.0 / 2.0,
        1.0 / 12.0,
        1.0 / 30.0,
        1.0 / 56.0,
        1.0 / 90.0,
        1.0 / 132.0,
    ];
    let series = |steps: &[f32; 6], square: f32| {
        steps
            .iter()
            .rev()
            .fold(1.0, |sum, step| 1.0 - sum * square * step)
    };
    let (mut cos, mut sin) = ([0.0; LANES], [0.0; LANES]);
    for i in 0..LANES {
        let half = angle[i] * 0.5;
        let square = half * half;
        let s = half * series(&SIN, square);
        let c = series(&COS, square);
        let x = loss[i];
        let shrink = 1.0 / (1.0 + x + 0.5 * x * x);
        cos[i] = shrink * (1.0 - 2.0 * s * s);
        sin[i] = shrink * (2.0 * s * c);
    }
    [cos, sin]
}
