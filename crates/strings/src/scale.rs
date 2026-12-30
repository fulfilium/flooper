//! The strings, hammers and dampers of the 88 keys, from published measurements. `docs/strings.md` names the sources.

use crate::event::Key;
use crate::math::{exp, ln, power};

/// Three keys that were measured, C2, C4 and C7, and what lies between and beyond them by the same steps.
struct Measured([f64; 3]);

impl Measured {
    const KEYS: [f64; 3] = [36.0, 60.0, 96.0];

    fn at(&self, key: f64) -> f64 {
        let ([low, middle, high], [c2, c4, c7]) = (Self::KEYS, self.0);
        let (from, to, a, b) = if key < middle {
            (low, middle, c2, c4)
        } else {
            (middle, high, c4, c7)
        };
        a * power(b / a, (key - from) / (to - from))
    }
}

/// Of a string, in metres.
const LENGTH: Measured = Measured([1.23, 0.63, 0.10]);
/// Of the felt of a whole hammer: the published values are for one string of 2, 3 and 3.
const FELT: Measured = Measured([8.0e8, 1.35e10, 3.0e12]);
const EXPONENT: Measured = Measured([2.3, 2.5, 3.0]);
/// Of a whole hammer, in kilograms.
const HAMMER: Measured = Measured([9.0e-3, 6.6e-3, 4.1e-3]);
/// The part of the length at which the hammer strikes.
const STRUCK: Measured = Measured([0.135, 0.125, 0.09]);
/// Of the bridge, in kilograms a second.
const BRIDGE: f64 = 3800.0;
/// The part of a wave that a damper takes at each turn.
const DAMPER: f64 = 0.1;
/// The highest key with a damper.
const DAMPED: f64 = 89.0;

impl Key {
    /// Whether a damper lies on this key's strings when nothing holds it: the highest keys have none.
    #[must_use]
    pub fn damped(self) -> bool {
        strung(self).damper > 0.0
    }
}

/// No partial after the third is higher, in hertz.
const HIGHEST: f64 = 10_000.0;

/// One string of a key.
pub struct Wire {
    pub cents: f64,
    /// The part of the hammer's force that it gets.
    pub struck: f64,
    /// How well it moves the bridge, against a string that moves straight at it.
    pub bridged: f64,
}

/// What the maker put under one key. Rates are of the amplitude, in one second.
pub struct Strung {
    pub wires: Vec<Wire>,
    /// Of the first partial, in hertz.
    pub pitch: f64,
    pub stiffness: f64,
    /// Of one string.
    pub mass: f64,
    /// Loss inside the string, for each partial and for the square of its wave number.
    pub loss: f64,
    pub loss_curve: f64,
    /// Loss into the bridge.
    pub bridge: f64,
    /// Loss into the damper that lies on it.
    pub damper: f64,
    pub length: f64,
    pub struck: f64,
    pub hammer_mass: f64,
    pub felt: f64,
    pub exponent: f64,
}

impl Strung {
    /// How many partials are kept: those that a strong strike makes heard, and three at least where three fit.
    pub fn partials(&self, rate: f64) -> usize {
        let height = |n: usize| {
            let n = n as f64;
            self.pitch * n * ((1.0 + self.stiffness * n * n) / (1.0 + self.stiffness)).sqrt()
        };
        let kept = |n| height(n) < 0.42 * rate && (n <= 3 || height(n) < HIGHEST);
        let mut partials = 0;
        while kept(partials + 1) {
            partials += 1;
        }
        partials
    }
}

fn stiffness(key: f64) -> f64 {
    3.5e-4 * exp(0.0885 * (key - 60.0)) + 1.3e-4 * exp(-0.0737 * (key - 21.0))
}

/// How much an octave around `key` is wider than two, in cents for each of its semitones, so that partial `2p` of its lower
/// key is partial `p` of its upper one.
fn stretch(key: f64) -> f64 {
    let p2 = if key > 60.0 { 1.0 } else { 9.0 };
    let (low, high) = (stiffness(key - 6.0), stiffness(key + 6.0));
    let square = (1.0 + 4.0 * p2 * low) * (1.0 + high) / ((1.0 + p2 * high) * (1.0 + low));
    50.0 * ln(square) / std::f64::consts::LN_2
}

/// The pitch of a key whose octaves do not beat, with A4 at 440 Hz.
fn pitch(number: u8) -> f64 {
    let between =
        |from: u8, to: u8| -> f64 { (from..to).map(|k| stretch(f64::from(k) + 0.5)).sum() };
    let cents = between(69, number) - between(number, 69);
    440.0 * power(2.0, (f64::from(number) - 69.0) / 12.0 + cents / 1200.0)
}

/// A number in `[-1, 1]` that has no pattern from one key to the next.
pub fn scatter(key: usize, which: usize) -> f64 {
    let n = (key as u64 * 131 + which as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    f64::from(((n ^ n >> 29).wrapping_mul(0xBF58_476D_1CE4_E5B9) >> 40) as u32) / f64::from(1 << 23)
        - 1.0
}

/// The tension of one string, in newtons, and the strings. A tuner leaves the strings of a key about a cent apart, and no
/// hammer meets them quite alike.
fn wires(key: Key) -> (f64, Vec<Wire>) {
    let wire = |cents, struck, bridged| Wire {
        cents,
        struck,
        bridged,
    };
    let (a, b) = (scatter(key.index(), 0), scatter(key.index(), 1));
    match key.number() {
        // The one string twice: up and down, and from side to side, where the bridge hardly gives way.
        ..=30 => (
            1100.0,
            vec![wire(0.0, 0.94, 1.0), wire(0.2 + 0.1 * a, 0.06, 0.4)],
        ),
        31..=48 => (
            870.0,
            vec![
                wire(-0.5 - 0.1 * a, 0.54 + 0.02 * b, 1.0),
                wire(0.5 + 0.1 * a, 0.46 - 0.02 * b, 1.0),
            ],
        ),
        _ => (
            680.0,
            vec![
                wire(-0.7 - 0.1 * a, 0.37 + 0.02 * b, 1.0),
                wire(0.0, 0.34, 1.0),
                wire(0.6 + 0.1 * b, 0.29 - 0.02 * b, 1.0),
            ],
        ),
    }
}

pub fn strung(key: Key) -> Strung {
    let number = f64::from(key.number());
    let (pitch, length, stiffness) = (pitch(key.number()), LENGTH.at(number), stiffness(number));
    let (tension, wires) = wires(key);
    let speed = 2.0 * length * pitch / (1.0 + stiffness).sqrt();
    Strung {
        wires,
        pitch,
        stiffness,
        mass: tension / (speed * speed) * length,
        loss: 0.2 + 9.0e-4 * pitch,
        loss_curve: 1.0e-5 + 1.0e-6 * pitch,
        bridge: 2.0 * pitch * tension / speed / BRIDGE,
        damper: if number <= DAMPED {
            2.0 * pitch * DAMPER
        } else {
            0.0
        },
        length,
        struck: STRUCK.at(number),
        hammer_mass: HAMMER.at(number),
        felt: FELT.at(number),
        exponent: EXPONENT.at(number),
    }
}
