//! A hand's side of the string: a hammer with its felt, and a bow. Each finds its impulse from the string's speed at one place
//! before it and after it, so that what one side loses is what the other one gets.

use crate::event::{Share, Speed};
use crate::math::power;
use crate::scale::Strung;

/// What a hammer is made of.
#[derive(Clone, Copy)]
pub struct Head {
    pub mass: f64,
    /// `√(K (p + 1) / 2)` and `(p − 1) / 2` of a felt with the force `K δᵖ`.
    pub root: f64,
    pub half: f64,
}

/// A hammer on its way to the string, in contact, or falling back.
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    /// Towards the string.
    speed: f64,
    /// How far the felt is pressed in; below zero, how far it is from the string.
    pressed: f64,
    /// The square root of twice the energy in the felt.
    wound: f64,
}

/// What the felt loses against what it gives back, for each metre a second.
const FELT_LOSS: f64 = 0.15;
/// A hammer that is this far from the string is caught.
const CAUGHT: f64 = -0.002;
/// The weight of a hammer pulls it back.
const FALL: f64 = 9.81;

impl Head {
    pub fn new(strung: &Strung) -> Self {
        Self {
            mass: strung.hammer_mass,
            root: (strung.felt * (strung.exponent + 1.0) / 2.0).sqrt(),
            half: (strung.exponent - 1.0) / 2.0,
        }
    }
}

impl Flight {
    pub fn new(speed: Speed) -> Self {
        Self {
            speed: f64::from(speed.get()),
            pressed: 0.0,
            wound: 0.0,
        }
    }

    /// One sample of `second` seconds against a string that moves at `string`, and that an impulse of one moves by `give`.
    /// Answers the impulse on the string, and the hammer, unless it was caught.
    ///
    /// The felt's energy is `½ wound²`, and `wound` grows by `root δʰ` for each metre. So the force, the mean of `wound`
    /// before and after times the same factor, does exactly the work that the felt takes: nothing is made, however hard the
    /// felt and however long the sample.
    pub fn step(mut self, head: &Head, string: f64, give: f64, second: f64) -> (f64, Option<Self>) {
        self.speed -= FALL * second;
        let closing = self.speed - string;
        let moved = 1.0 / head.mass + give;
        // Where the felt is in the middle of the sample, as well as that is known before the force.
        let middle = self.pressed + 0.5 * second * closing;
        let stiff = if middle > 0.0 {
            head.root * power(middle, head.half)
        } else {
            0.0
        };
        // force = stiff (wound + ½ stiff second mean) + lost mean, where mean = closing − ½ moved second force
        let slope = 0.5 * stiff * stiff * second + FELT_LOSS * stiff * self.wound;
        let force = (stiff * self.wound + slope * closing) / (1.0 + 0.5 * moved * second * slope);
        let impulse = force.max(0.0) * second;
        let mean = closing - 0.5 * moved * impulse;
        self.wound = if middle > 0.0 {
            (self.wound + stiff * second * mean).max(0.0)
        } else {
            0.0
        };
        self.pressed += second * mean;
        self.speed -= impulse / head.mass;
        (impulse, (self.pressed > CAUGHT).then_some(self))
    }
}

/// A finger that is pressed deeper draws a bow of felt over the string.
#[derive(Clone, Copy, Debug)]
pub struct Bow {
    /// In newtons and metres a second.
    weight: f64,
    speed: f64,
}

/// The friction of a bow that sticks and of one that slides fast, for a weight of one, and the speed between the two.
const STICKS: f64 = 0.8;
const SLIDES: f64 = 0.3;
const BETWEEN: f64 = 0.1;
/// Of a finger that presses as deep as it can.
const HEAVIEST: f64 = 3.0;
const FASTEST: f64 = 0.4;

impl Bow {
    pub fn new(depth: Share) -> Self {
        let depth = f64::from(depth.get());
        Self {
            weight: HEAVIEST * depth,
            speed: FASTEST * depth,
        }
    }

    /// The impulse of one sample on a string that moves at `string`, and that an impulse of one moves by `give`.
    ///
    /// The bow holds the string, unless that takes more than it can hold. Then it slides, and the friction is the one that
    /// belongs to the speed after the impulse, the root of a square equation. Either way the impulse points to the bow's own
    /// speed and does not pass it.
    pub fn step(self, string: f64, give: f64, second: f64) -> f64 {
        let apart = self.speed - string;
        let grip = second * self.weight;
        let holds = apart / give;
        if holds.abs() <= grip * STICKS {
            return holds;
        }
        let (slow, more) = (grip * SLIDES, grip * (STICKS - SLIDES) * BETWEEN);
        let width = BETWEEN + apart.abs();
        let sum = width + slow * give;
        let root = (sum * sum - 4.0 * give * (slow * width + more))
            .max(0.0)
            .sqrt();
        let slides = 0.5 * (sum - root) / give;
        slides.copysign(apart)
    }
}
