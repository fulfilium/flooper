//! The ring of a circle: how loud it is at each place of its round, and a hand that goes round. The view says what stands for a
//! while, and a frame draws it at the sample that is heard then. How loud the tape is, all rings read from one list.

use std::convert::Infallible;

use circles::Sample;
use circles::circle::Take;
use circles::start::Start;
use circles::tape::SHARE;
use flooper::ring::{BARS, Bars, Inks, WIDE, draw, raise};
use scene::{Affine, Scene};
use serde::{Deserialize, Serialize};
use viewtree::node::Never;

/// How loud each [`SHARE`] of the tape is.
pub struct Levels {
    start: usize,
    /// Of what was played before the clock began, which ends at it.
    before: Vec<f32>,
    /// Of what the audio thread said since.
    after: Vec<f32>,
}

/// The number of the share that a sample is in.
fn share(n: Sample) -> Sample {
    n.div_euclid(SHARE)
}

fn index(n: Sample) -> Option<usize> {
    usize::try_from(n).ok()
}

impl Levels {
    #[must_use]
    pub fn new(start: usize) -> Levels {
        let band = Start::ALL.get(start).map(|start| start.made().1);
        let band = band.unwrap_or_default();
        let since = band.since();
        let first = share(since);
        let mut before = vec![0.0_f32; index(-first).unwrap_or(0)];
        band.loud(since, 0, SHARE, |n, level| {
            if let Some(held) = index(share(n) - first).and_then(|at| before.get_mut(at)) {
                *held = held.max(level);
            }
        });
        Levels {
            start,
            before,
            after: vec![],
        }
    }

    /// Those of the sound that began with the start of this number.
    pub fn of(&mut self, start: usize) -> &mut Levels {
        if self.start != start {
            *self = Levels::new(start);
        }
        self
    }

    /// The audio thread says how loud the tape is from share `first` on. A clock that begins anew says it from the first on.
    pub fn told(&mut self, first: usize, levels: &[f32]) {
        self.after.truncate(first);
        self.after.extend(levels);
    }

    fn at(&self, share: Sample) -> f32 {
        let held = match index(share) {
            Some(after) => self.after.get(after),
            None => {
                index(-share).and_then(|back| self.before.get(self.before.len().checked_sub(back)?))
            }
        };
        held.copied().unwrap_or(0.0)
    }
}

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

    /// How far round the hand is at `n`; nothing where nothing moves.
    // A hand is where a pixel is.
    #[allow(clippy::cast_precision_loss)]
    fn hand(self, n: Sample) -> Option<f64> {
        match self {
            Turn::Stands { .. } => None,
            Turn::Goes { origin, len } => Some((n - origin).rem_euclid(len) as f64 / len as f64),
            Turn::Grows { .. } => Some(0.0),
        }
    }
}

/// A piece of the tape on the ring: from a sample to another, its place, and how loud it is in the circle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece(Sample, Sample, Sample, f32);

impl Piece {
    #[must_use]
    pub fn of(take: Take, loud: f32) -> Piece {
        Piece(take.since, take.until, take.place, loud)
    }
}

/// The last of what is drawn on a ring, which has a colour of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Last {
    Nothing,
    Kept(Vec<Piece>),
    /// It is recorded now, from this sample on, to this place.
    Comes {
        since: Sample,
        place: Sample,
    },
}

/// What the view gives to the script for a canvas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ring {
    pub start: usize,
    pub turn: Turn,
    /// How loud the circle is.
    pub loud: f32,
    pub under: Vec<Piece>,
    pub last: Last,
}

/// What is recorded is seen also where nothing was played.
const LEAST: f32 = 0.0015;

impl Ring {
    /// How loud a piece is in each part of a ring of `len` samples.
    fn bars(&self, pieces: &[Piece], len: Sample, least: f32, levels: &Levels) -> Bars {
        let mut bars = [0.0; BARS];
        for &Piece(since, until, place, loud) in pieces {
            for at in share(since)..=share(until - 1) {
                let from = (at * SHARE).max(since);
                let to = ((at + 1) * SHARE).min(until) - 1;
                let level = (levels.at(at) * loud * self.loud).max(least);
                let [from, to] = [from, to].map(|n| (place + n - since).rem_euclid(len));
                let [from, to, len] = [from, to, len].map(Sample::unsigned_abs);
                raise(&mut bars, from, to, len, level);
            }
        }
        bars
    }

    /// Its fills when `n` is heard, on a square as wide as this.
    #[must_use]
    pub fn fills(&self, n: Sample, wide: f32, inks: Inks, levels: &Levels) -> Vec<u32> {
        let len = self.turn.len(n);
        let under = self.bars(&self.under, len, 0.0, levels);
        let last = match &self.last {
            Last::Nothing => self.bars(&[], len, 0.0, levels),
            Last::Kept(pieces) => self.bars(pieces, len, 0.0, levels),
            &Last::Comes { since, place } => {
                let comes = (n > since).then_some(Piece(since, n, place, 1.0));
                self.bars(comes.as_slice(), len, LEAST, levels)
            }
        };
        let mut scene: Scene<Never, Infallible> = Scene::with_capacity(2 * BARS, 0);
        let middle =
            Affine::scale(wide / WIDE, wide / WIDE).then(Affine::translate(wide / 2.0, wide / 2.0));
        draw(&mut scene, middle, inks, &(under, last), self.turn.hand(n));
        scene.fills()
    }
}
