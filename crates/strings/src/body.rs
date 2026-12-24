//! The soundboard: modes of its own, which the bridge drives and two ears hear.

use std::f64::consts::PI;

use crate::bank::{Group, sum, trim, turn};
use crate::math::{LANES, Lane, lanes, rotation};
use crate::scale::scatter;

/// Below the first number, in hertz, the board has a mode about every [`APART`] hertz. Above it, ribs part the board into strips,
/// and the modes lie as close as their own widths, up to the second number.
const RANGE: (f64, f64) = (1_000.0, 13_000.0);
const LOWEST: f64 = 62.0;
const APART: f64 = 20.0;
/// The width of a mode's peak, in hertz: this much, and this much for each hertz of its height. Modes overlap by a third at 150
/// hertz and by two thirds at 550, as was measured.
const WIDTH: (f64, f64) = (3.5, 0.02);
/// Below the first the board is too small to push the air, and above the second it is too heavy to follow, in hertz.
const COLOUR: (f64, f64) = (140.0, 6_000.0);
/// What an ear hears of a mode's `v`: the part that all modes have alike, since the board gives way under the string in one
/// direction for all of them, and the part that each mode has by itself, either way.
const ALIKE: f64 = 0.9;
const OWN: f64 = 0.1;
/// What it hears of a mode's `s`, either way. It is a quarter of a turn from the rest, so it changes when a sound comes to an ear
/// more than how loud it is: two ears differ, and neighbour keys are alike.
const ASIDE: f64 = 0.35;
/// How much of what an ear hears depends on where along the bridge a string pulls.
const ALONG: f64 = 0.2;
/// So that the hard performance stays under full scale. One note struck hard has an eighth of it.
const LEVEL: f64 = 0.15;

#[derive(Clone, Copy)]
struct Heard {
    mode: Group,
    /// What a force on the bridge does, and a force that is further to the treble side.
    push: Lane,
    lean: Lane,
    /// What each ear takes of `v` and of `s`.
    left: [Lane; 2],
    right: [Lane; 2],
}

#[derive(Clone)]
pub struct Body {
    groups: Vec<Heard>,
}

fn width(at: f64) -> f64 {
    WIDTH.0 + WIDTH.1 * at
}

/// How far the next mode is.
fn apart(at: f64) -> f64 {
    if at < RANGE.0 { APART } else { width(at) }
}

/// The heights of the board's modes.
fn heights(rate: f64) -> Vec<f64> {
    std::iter::successors(Some(LOWEST), |&at| Some(at + apart(at)))
        .take_while(|&at| at < RANGE.1.min(0.42 * rate))
        .enumerate()
        .map(|(n, at)| at + 0.2 * apart(at) * scatter(n, 7))
        .collect()
}

impl Body {
    pub fn new(rate: f64) -> Self {
        let heights = heights(rate);
        let groups = (0..heights.len().div_ceil(LANES)).map(|group| {
            let of = |f: &dyn Fn(usize, f64) -> f64| {
                lanes(|lane| {
                    let n = group * LANES + lane;
                    heights.get(n).map_or(0.0, |&at| f(n, at) as f32)
                })
            };
            let loss = |at: f64| PI * width(at);
            // Each mode answers for the part of the scale that is nearest to it, whatever its width.
            let gain = |at: f64| {
                let low = at / COLOUR.0;
                let high = at / COLOUR.1;
                LEVEL * (loss(at) * apart(at) * 2.0 * PI / rate).sqrt() * low * low
                    / (1.0 + low * low)
                    / (1.0 + high * high).sqrt()
            };
            let either = |n, which| scatter(n, which).signum();
            let ear = |which| {
                [
                    of(&|n, _| ALIKE + OWN * either(n, which)),
                    of(&|n, _| ASIDE * either(n, which + 1)),
                ]
            };
            let [cos, sin] = rotation(
                &of(&|_, at| 2.0 * PI * at / rate),
                &of(&|_, at| loss(at) / rate),
            );
            Heard {
                mode: Group {
                    cos,
                    sin,
                    ..Group::NONE
                },
                push: of(&|_, at| gain(at)),
                lean: of(&|n, at| gain(at) * ALONG * either(n, 3)),
                left: ear(4),
                right: ear(6),
            }
        });
        Self {
            groups: groups.collect(),
        }
    }

    pub fn silence(&mut self) {
        self.groups
            .iter_mut()
            .for_each(|group| group.mode.silence());
    }

    /// Makes what is far below hearing zero, and answers the greatest `|v|` or `|s|`.
    pub fn trim(&mut self) -> f32 {
        trim(self.groups.iter_mut().map(|group| &mut group.mode))
    }

    /// One sample under the bridge's force, and what of it leans to the treble side.
    ///
    /// The ears hear each mode in the middle of the push. So the sum over all modes, which start in step, does not depend on how
    /// long a sample is.
    #[inline]
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    pub fn step(&mut self, force: f32, lean: f32) -> [f32; 2] {
        let (mut left, mut right) = ([0.0; LANES], [0.0; LANES]);
        for group in &mut self.groups {
            for i in 0..LANES {
                let push = group.push[i] * force + group.lean[i] * lean;
                let (v, s) = (group.mode.v[i] + 0.5 * push, group.mode.s[i]);
                left[i] += v * group.left[0][i] + s * group.left[1][i];
                right[i] += v * group.right[0][i] + s * group.right[1][i];
                group.mode.v[i] += push;
            }
            turn(std::slice::from_mut(&mut group.mode), 0.0);
        }
        [sum(&left), sum(&right)]
    }
}
