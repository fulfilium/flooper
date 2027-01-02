//! The two pictures: the ring of the circle that is open, and the small one of each circle on the shelf. The view says what
//! stands for a while, and a frame draws it at the sample that is heard then.

use std::convert::Infallible;

use circles::Sample;
use circles::band::Band;
use circles::length::Length;
use circles::set::{Circle, Loudness, Take};
use flooper::ring::{BARS, Bars, Inks, WIDE, draw, raise, spoke};
use scene::{Affine, Scene};
use serde::{Deserialize, Serialize};
use viewtree::node::Never;

/// The [`BARS`] of a ring, as the samples of a circle are divided by it.
#[allow(clippy::cast_possible_wrap)]
const PARTS: Sample = BARS as Sample;

type Drawing = Scene<Never, Infallible>;

/// What goes round.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Turn {
    Stands {
        len: Sample,
    },
    Goes {
        origin: Sample,
        len: Sample,
    },
    /// The first circle while it is recorded: it is as long as what was played, so it closes up as the person plays.
    Grows {
        from: Sample,
    },
}

impl Turn {
    fn len(self, n: Sample) -> Sample {
        match self {
            Turn::Stands { len } | Turn::Goes { len, .. } => len,
            Turn::Grows { from } => (n - from).max(1),
        }
    }

    /// The place of sample `at` of the clock, when `n` is heard.
    fn place(self, at: Sample, n: Sample) -> Sample {
        match self {
            Turn::Stands { .. } => 0,
            Turn::Goes { origin, len } => (at - origin).rem_euclid(len),
            Turn::Grows { from } => (at - from).rem_euclid(self.len(n)),
        }
    }

    /// How far round it is at `n`; nothing where nothing moves.
    // A hand is where a pixel is.
    #[allow(clippy::cast_precision_loss)]
    fn hand(self, n: Sample) -> Option<f64> {
        match self {
            Turn::Stands { .. } => None,
            Turn::Goes { len, .. } => Some(self.place(n, n) as f64 / len as f64),
            Turn::Grows { .. } => Some(0.0),
        }
    }
}

/// What is recorded now: how loud it is at some samples, `apart` from each other at the most. Some are still to come.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coming {
    pub onto: Onto,
    pub apart: Sample,
    pub loud: Vec<(Sample, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Onto {
    New,
    Layer,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ring {
    pub turn: Turn,
    /// The bars of all the layers but the last, and of the last. There are [`BARS`], or none where nothing is recorded yet.
    pub under: Vec<f32>,
    pub last: Vec<f32>,
    pub coming: Option<Coming>,
}

/// How loud a take is in each part of its circle of `len` samples.
fn bars(takes: impl Iterator<Item = Take>, len: Sample, band: &Band, share: f32) -> Bars {
    let mut bars = [0.0; BARS];
    let apart = len / PARTS;
    for take in takes {
        band.loud(take.since, take.until, apart, |n, level| {
            let place = (take.place + n - take.since).rem_euclid(len);
            lift(&mut bars, place, apart, len, level * share);
        });
    }
    bars
}

/// A sound is as loud as `level` from `place` on, for `apart` samples.
fn lift(bars: &mut Bars, place: Sample, apart: Sample, len: Sample, level: f32) {
    let [place, after, len] = [place, (place + apart) % len, len].map(Sample::unsigned_abs);
    raise(bars, place, after, len, level);
}

impl Ring {
    /// The ring of a circle that is kept.
    #[must_use]
    pub fn of(circle: &Circle, turn: Turn, now: Sample, ahead: Sample, band: &Band) -> Ring {
        let share = circle.loudness.share();
        let (under, last) = circle.takes();
        // A take can be there before it was played to its end.
        let played = |take: &Take| Take {
            until: take.until.min(now),
            ..*take
        };
        let ring = Ring {
            turn,
            under: bars(under.map(played), turn.len(0), band, share).to_vec(),
            last: bars(last.into_iter().map(played), turn.len(0), band, share).to_vec(),
            coming: None,
        };
        let until = circle.first.until;
        if until > now {
            ring.with(Onto::New, now, until.min(now + ahead), band)
        } else {
            ring
        }
    }

    /// A ring with nothing on it.
    #[must_use]
    pub fn bare(turn: Turn) -> Ring {
        Ring {
            turn,
            under: vec![],
            last: vec![],
            coming: None,
        }
    }

    /// The same while something is recorded onto it from `since` on, up to `until`, which is a little later than now.
    #[must_use]
    pub fn with(mut self, onto: Onto, since: Sample, until: Sample, band: &Band) -> Ring {
        match onto {
            Onto::New => {}
            // The layer that was the last is one of the others now.
            Onto::Layer => {
                let last = std::mem::take(&mut self.last);
                for (under, last) in self.under.iter_mut().zip(last) {
                    *under = under.max(last);
                }
            }
        }
        // A minute has no more of them than a second has.
        let apart = ((until - since) / 360).max(480);
        let mut loud = vec![];
        band.loud(since, until, apart, |n, level| loud.push((n, level)));
        Ring {
            coming: Some(Coming { onto, apart, loud }),
            ..self
        }
    }
}

fn middle(wide: f32, own: f32) -> Affine {
    let half = wide / 2.0;
    Affine::scale(wide / own, wide / own).then(Affine::translate(half, half))
}

/// The picture of a ring when `n` is heard.
fn ring(ring: &Ring, n: Sample, wide: f32, inks: Inks) -> Vec<u32> {
    let read = |from: &[f32]| std::array::from_fn(|at| from.get(at).copied().unwrap_or(0.0));
    let (mut under, mut last): (Bars, Bars) = (read(&ring.under), read(&ring.last));
    let len = ring.turn.len(n);
    if let Some(Coming { onto, apart, loud }) = &ring.coming {
        let onto = match onto {
            Onto::New => &mut under,
            Onto::Layer => &mut last,
        };
        for &(at, level) in loud.iter().filter(|(at, _)| *at <= n) {
            let lasts = (*apart).min(n - at).min(len - 1);
            lift(onto, ring.turn.place(at, n), lasts, len, level);
        }
    }
    let mut scene = Drawing::with_capacity(2 * BARS + 3, 0);
    draw(
        &mut scene,
        middle(wide, WIDE),
        inks,
        &(under, last),
        ring.turn.hand(n),
    );
    scene.fills()
}

/// The middle of a small picture: what is heard.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Middle {
    On,
    Off,
    /// It will be another thing at `at`, which is less than `over` from the press.
    Waits {
        at: Sample,
        over: Sample,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Small {
    pub turn: Turn,
    /// The cycles that go into one turn of it, and 1 for a part of a cycle.
    pub cycles: u32,
    /// How wide it is, of the width that it can have. What goes round more often is smaller.
    pub reach: f32,
    pub middle: Middle,
    pub loudness: f32,
}

impl Small {
    #[must_use]
    pub fn of(circle: &Circle, turn: Turn, middle: Middle) -> Small {
        let (cycles, reach) = match circle.length {
            Length::Quarter => (1, 0.66),
            Length::Third => (1, 0.75),
            Length::Half => (1, 0.86),
            Length::Turns(turns) => (turns.get(), 1.0),
        };
        Small {
            turn,
            cycles,
            reach,
            middle,
            loudness: f32::from(circle.loudness.tenths()) / f32::from(Loudness::LOUDEST.tenths()),
        }
    }
}

/// How wide a small picture is in its own measure.
const SMALL: f32 = 64.0;

/// The steps that an arc is drawn in.
const STEPS: u16 = 96;

/// The most cycles that are seen apart.
const APART: u32 = 16;

/// A round thing in the middle.
fn round(place: Affine, radius: f32, rgba: u32) -> scene::Item<Never, Infallible> {
    spoke(place, 0.0, (-radius, radius), 2.0 * radius, radius, rgba)
}

/// This part of a ring from the top on, with a gap between two cycles.
// There are few cycles.
#[allow(clippy::cast_precision_loss)]
fn arc(
    scene: &mut Drawing,
    place: Affine,
    part: f32,
    cycles: u32,
    (from, to): (f32, f32),
    rgba: u32,
) {
    let cycles = if cycles > APART { 1.0 } else { cycles as f32 };
    let gap = if cycles > 1.0 { 0.022 * cycles } else { 0.0 };
    let step = std::f32::consts::TAU * to / f32::from(STEPS) + 0.3;
    for at in 0..STEPS {
        let turns = (f32::from(at) + 0.5) / f32::from(STEPS);
        let within = (turns * cycles).fract();
        if turns <= part && within >= gap && within <= 1.0 - gap {
            let step = spoke(place, turns, (from, to), step, 0.0, rgba);
            scene.items.push(step);
        }
    }
}

/// The small picture when `n` is heard.
// A hand is where a pixel is.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn small(small: &Small, n: Sample, wide: f32, inks: Inks) -> Vec<u32> {
    let place = middle(wide, SMALL / small.reach);
    let mut scene = Drawing::with_capacity(2 * usize::from(STEPS) + 4, 0);
    arc(&mut scene, place, 1.0, small.cycles, (26.5, 29.0), inks.bar);
    let radius = 6.0 + 13.0 * small.loudness;
    let hole = |rgba| round(place, radius - 2.5, rgba);
    match small.middle {
        Middle::On => scene.items.push(round(place, radius, inks.bar)),
        Middle::Off => scene
            .items
            .extend([round(place, radius, inks.bar), hole(inks.ground)]),
        Middle::Waits { at, over } => {
            let left = (at - n).max(0) as f32 / over.max(1) as f32;
            arc(&mut scene, place, left, 1, (21.5, 25.0), inks.layer);
            // Half of it is there: a smaller one in the ring.
            scene.items.extend([
                round(place, radius, inks.layer),
                hole(inks.ground),
                round(place, radius * 0.5, inks.layer),
            ]);
        }
    }
    if let Some(hand) = small.turn.hand(n) {
        let hand = hand as f32;
        scene.items.extend([
            spoke(place, hand, (22.0, 32.0), 9.0, 4.5, inks.ground),
            spoke(place, hand, (23.5, 31.5), 6.0, 3.0, inks.hand),
        ]);
    }
    scene.fills()
}

/// What the view gives to the script for a canvas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Picture {
    Ring(Ring),
    Small(Small),
}

impl Picture {
    /// Its fills when `n` is heard, on a square as wide as this.
    #[must_use]
    pub fn fills(&self, n: Sample, wide: f32, inks: Inks) -> Vec<u32> {
        match self {
            Picture::Ring(drawn) => ring(drawn, n, wide, inks),
            Picture::Small(drawn) => small(drawn, n, wide, inks),
        }
    }
}
