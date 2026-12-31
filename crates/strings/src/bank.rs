//! The bank: the product of all modes, eight to a group.

use std::f64::consts::PI;
use std::marker::PhantomData;
use std::ops::Range;

use clocked::{Circuit, Clock, Lanes, Reset, Scalar, Tick, Together};

use crate::math::{LANES, Lane, lanes, power, rotation, sin_cos};
use crate::scale::Strung;

/// What a mode is: a pair that turns and shrinks, and that the bridge kicks before each turn. `½(v² + s²)` is its energy
/// in joules. Its input is the kick, and its output its displacement `s`.
///
/// The bank is the product of these: at `f32` this is one mode, and at `Lanes` a group, which is eight.
#[derive(Clone, Copy, Debug)]
pub struct Mode<C, X = f32> {
    pub v: X,
    pub s: X,
    /// `d cos ω` and `d sin ω`.
    pub turn: (X, X),
    clock: PhantomData<fn() -> C>,
}

impl<C, X> Mode<C, X> {
    #[must_use]
    pub fn new(turn: (X, X), v: X, s: X) -> Self {
        Self {
            v,
            s,
            turn,
            clock: PhantomData,
        }
    }
}

impl<C: Clock, X: Scalar> Circuit for Mode<C, X> {
    type Clock = C;
    type In<'t> = f32;
    type Out = X;
    #[inline]
    fn step(&mut self, _: Tick<C>, kick: f32) -> X {
        let (cos, sin) = self.turn;
        let s = self.s - X::from(kick);
        (self.v, self.s) = (self.v * cos - s * sin, self.v * sin + s * cos);
        self.s
    }
}

impl<C, X: Scalar> Reset for Mode<C, X> {
    fn reset(&mut self) {
        (self.v, self.s) = (X::from(0.0), X::from(0.0));
    }
}

/// What a string says of its eight modes. It is read when the string bends and when its damper moves. Angles and losses are
/// for one sample.
#[derive(Clone)]
struct Nature {
    /// The square of the angle: the part that the tension gives, and the part of the stiffness.
    tension: Lane,
    stiffness: Lane,
    loss: Lane,
    damper: Lane,
    /// 1, or 0 for a lane after the string's last partial, whose factors are 0.
    exists: Lane,
    /// Where `cos` and `sin` arrive.
    end: [Lane; 2],
}

/// The most that a mode loses in one sample. No mode falls from [`FLOOR`] to a subnormal number within [`LOOK`] samples.
const MOST_LOSS: f32 = 1.0 / 16.0;
/// What is smaller becomes zero when a string is looked at.
pub(crate) const FLOOR: f32 = 1.0e-18;
/// How often a string is looked at, in samples.
pub const LOOK: u32 = 512;
/// How long a slow change goes in a straight line, in samples.
pub const PIECE: u32 = 32;
/// A partial that a bend takes beyond the first of these parts of half the sample rate begins to fade, and at the second it is gone.
const FADES: (f32, f32) = (0.84, 0.95);

/// What of a key's strings a hand changes slowly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// In semitones.
    pub bend: f32,
    /// How much of the damper lies on the strings.
    pub damper: f32,
    /// The place of the finger, as a part of the length.
    pub place: f32,
}

/// Whether the factors of the rotations move.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Factors {
    Still,
    Moving,
}

/// One string of a key.
#[derive(Clone)]
pub struct Course {
    pub groups: Range<usize>,
    /// The lanes of its groups that are modes. Those after them stay still.
    pub partials: usize,
    /// Its entry in the vector `u` of the bridge, one for all its partials.
    pub bridge: f32,
    /// What the hammer's impulse becomes, before the shape of each partial.
    touch: f64,
}

pub struct Bank<C> {
    groups: Vec<Mode<C, Lanes>>,
    natures: Vec<Nature>,
    /// How far `cos` and `sin` go in one sample while they move.
    slopes: Vec<(Lanes, Lanes)>,
    /// What an impulse of a finger adds to `v`, and what `v` adds to the string's speed at the finger.
    touches: Vec<Lane>,
}

impl<C: Clock> Bank<C> {
    pub fn new() -> Self {
        Self {
            groups: Vec::new(),
            natures: Vec::new(),
            slopes: Vec::new(),
            touches: Vec::new(),
        }
    }

    /// Adds the strings of one key.
    pub fn add(&mut self, strung: &Strung, rate: f64) -> Vec<Course> {
        strung
            .wires
            .iter()
            .map(|wire| {
                let from = self.groups.len();
                let stiffness = strung.stiffness;
                let root =
                    strung.pitch * power(2.0, wire.cents / 1200.0) / (1.0 + stiffness).sqrt();
                let angle = 2.0 * PI * root / rate;
                let partials = strung.partials(rate);
                for group in 0..partials.div_ceil(LANES) {
                    let of = |f: &dyn Fn(f64) -> f64| {
                        lanes(|lane| {
                            let n = group * LANES + lane + 1;
                            if n <= partials {
                                f(n as f64) as f32
                            } else {
                                0.0
                            }
                        })
                    };
                    self.natures.push(Nature {
                        tension: of(&|n| n * n * angle * angle),
                        stiffness: of(&|n| n * n * angle * angle * stiffness * n * n),
                        loss: of(&|n| {
                            let wave = n * PI / strung.length;
                            (strung.loss + strung.loss_curve * wave * wave) / rate
                        }),
                        // The felt is wide, so it leaves no partial quite alone.
                        damper: of(&|n| {
                            let shape = 1.0 - 0.8 * sin_cos(2.0 * PI * n * strung.struck).1;
                            strung.damper / rate * shape
                        }),
                        exists: of(&|_| 1.0),
                        end: [[0.0; LANES]; 2],
                    });
                    self.slopes.push(Default::default());
                    self.touches.push([0.0; LANES]);
                    self.groups.push(Mode::new(
                        Default::default(),
                        Lanes::default(),
                        Lanes::default(),
                    ));
                }
                Course {
                    groups: from..self.groups.len(),
                    partials,
                    bridge: (wire.bridged * (2.0 * strung.bridge / rate).sqrt()) as f32,
                    touch: wire.struck / (strung.mass / 2.0).sqrt(),
                }
            })
            .collect()
    }

    /// One sample of one string: the bridge's kick, a turn, and the sum of the displacements after it.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    #[inline]
    pub fn turn(
        &mut self,
        tick: Tick<C>,
        groups: Range<usize>,
        kick: f32,
        factors: Factors,
    ) -> f32 {
        match factors {
            Factors::Still => {}
            Factors::Moving => self.slide(groups.clone()),
        }
        Together(&mut self.groups[groups]).step(tick, kick)
    }

    /// Moves the factors one sample along the way that they were sent.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    #[inline]
    pub fn slide(&mut self, groups: Range<usize>) {
        let modes = &mut self.groups[groups.clone()];
        for (mode, &(cos, sin)) in modes.iter_mut().zip(&self.slopes[groups]) {
            mode.turn = (mode.turn.0 + cos, mode.turn.1 + sin);
        }
    }

    /// Sends the factors towards what `pose` makes them, to arrive in [`PIECE`] samples. A straight line between two rotations
    /// that shrink stays in the unit disc, so nothing grows on the way.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    pub fn aim(&mut self, groups: Range<usize>, pose: Pose) {
        let pulled = power(2.0, f64::from(pose.bend) / 6.0) as f32;
        let slopes = self.slopes[groups.clone()].iter_mut();
        for ((group, nature), slopes) in self.groups[groups.clone()]
            .iter()
            .zip(&mut self.natures[groups])
            .zip(slopes)
        {
            let (mut angle, mut loss) = ([0.0; LANES], [0.0; LANES]);
            for i in 0..LANES {
                let turn = (nature.tension[i] * pulled + nature.stiffness[i]).sqrt()
                    / std::f32::consts::PI;
                let fade = ((turn - FADES.0) / (FADES.1 - FADES.0)).clamp(0.0, 1.0);
                angle[i] = turn.min(1.0) * std::f32::consts::PI;
                loss[i] = (nature.loss[i] + nature.damper[i] * pose.damper + fade * MOST_LOSS)
                    .min(MOST_LOSS);
            }
            let [mut cos, mut sin] = rotation(&angle, &loss);
            for i in 0..LANES {
                cos[i] *= nature.exists[i];
                sin[i] *= nature.exists[i];
            }
            let slope = |to: &Lane, at: &Lane| lanes(|i| (to[i] - at[i]) / PIECE as f32);
            *slopes = (
                Lanes(slope(&cos, &group.turn.0.0)),
                Lanes(slope(&sin, &group.turn.1.0)),
            );
            nature.end = [cos, sin];
        }
    }

    /// The factors where they were sent, with no rounding left over from the way.
    pub fn arrive(&mut self, groups: Range<usize>) {
        for (group, nature) in self.groups[groups.clone()]
            .iter_mut()
            .zip(&self.natures[groups])
        {
            let [cos, sin] = nature.end;
            group.turn = (Lanes(cos), Lanes(sin));
        }
    }

    /// Puts the finger at `place`, and answers how much speed a unit of impulse gives the string there.
    pub fn touch(&mut self, courses: &[Course], place: f32) -> f64 {
        let (sin, cos) = sin_cos(PI * f64::from(place));
        let mut give = 0.0;
        for course in courses {
            // `(−1)ⁿ sin(nπx)`: the sign is that of the bridge's end, which `bridge` leaves out.
            let mut shape = (0.0, 1.0);
            for (touch, nature) in self.touches[course.groups.clone()]
                .iter_mut()
                .zip(&self.natures[course.groups.clone()])
            {
                *touch = lanes(|lane| {
                    shape = (
                        -(shape.0 * cos + shape.1 * sin),
                        -(shape.1 * cos - shape.0 * sin),
                    );
                    (course.touch * shape.0) as f32 * nature.exists[lane]
                });
                give += touch
                    .iter()
                    .map(|&a| f64::from(a) * f64::from(a))
                    .sum::<f64>();
            }
        }
        give
    }

    /// The factors of a group's rotations where they are now, and its touches.
    pub fn group(&self, at: usize) -> (Lane, Lane, Lane) {
        let (Lanes(cos), Lanes(sin)) = self.groups[at].turn;
        (cos, sin, self.touches[at])
    }

    /// How far `cos` and `sin` of a group go in one sample while they move.
    pub fn slopes(&self, at: usize) -> (Lane, Lane) {
        let (Lanes(cos), Lanes(sin)) = self.slopes[at];
        (cos, sin)
    }

    /// The speed of the string at the finger, in metres a second.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    pub fn speed(&self, groups: Range<usize>) -> f64 {
        let total: f32 = self.groups[groups.clone()]
            .iter()
            .zip(&self.touches[groups])
            .map(|(group, &touch)| Lanes(touch) * group.v)
            .sum();
        f64::from(total)
    }

    /// Gives the string an impulse at the finger, in newton seconds.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    pub fn push(&mut self, groups: Range<usize>, impulse: f64) {
        let impulse = impulse as f32;
        for (group, touch) in self.groups[groups.clone()]
            .iter_mut()
            .zip(&self.touches[groups])
        {
            for (v, touch) in group.v.0.iter_mut().zip(touch) {
                *v += touch * impulse;
            }
        }
    }

    /// Makes what is far below hearing zero, and answers the greatest `|v|` or `|s|`.
    pub fn trim(&mut self, groups: Range<usize>) -> f32 {
        trim(&mut self.groups[groups])
    }

    pub fn silence(&mut self, groups: Range<usize>) {
        self.groups[groups].iter_mut().for_each(Reset::reset);
    }

    /// The sum of the squares of each `v` and `s` of these groups, added in the order of [`Bank::speed`].
    #[cfg(test)]
    pub(crate) fn squares(&self, groups: Range<usize>) -> f32 {
        self.groups[groups]
            .iter()
            .map(|group| group.v * group.v + group.s * group.s)
            .sum()
    }

    /// In joules.
    pub fn energy(&self) -> f64 {
        let square = |x: &Lane| x.iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>();
        self.groups
            .iter()
            .map(|group| square(&group.v.0) + square(&group.s.0))
            .sum::<f64>()
            * 0.5
    }
}

/// Makes what is smaller than [`FLOOR`] zero, and answers the greatest `|v|` or `|s|`.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
pub fn trim<'a, C: 'a>(groups: impl IntoIterator<Item = &'a mut Mode<C, Lanes>>) -> f32 {
    let mut most = [0.0_f32; LANES];
    for group in groups {
        for lane in [&mut group.v.0, &mut group.s.0] {
            for i in 0..LANES {
                let size = lane[i].abs();
                lane[i] = if size < FLOOR { 0.0 } else { lane[i] };
                most[i] = if size > most[i] { size } else { most[i] };
            }
        }
    }
    most.into_iter().fold(0.0, f32::max)
}
