//! What of the microphone is kept, where in the loop, and how much of it: the intervals that a session records, as edges.
//! The weight of a sample is the sum of a ramp up at each start and a ramp down at each end. Two intervals that touch have
//! together the weight of their union, so the seam of a loop needs no rule of its own.

use std::num::NonZeroUsize;

use crate::log::{Late, Phase, Pressed, SHORTEST, Sample, TAPE};
use crate::sound::PAST;

/// The samples in which a ramp goes from nothing to all. Each weight is a multiple of its inverse, a power of two, so
/// sums of weights are exact.
pub const RAMP: u16 = 256;

/// The edges that can still matter: a sample that is written again is at most [`PAST`] behind the thread and
/// [`Late::MOST`] behind the microphone, and an interval is no shorter than [`SHORTEST`].
#[allow(clippy::cast_possible_truncation)]
const EDGES: usize = 2 * ((PAST + Late::MOST as usize + RAMP as usize) / SHORTEST as usize + 2);

/// Edges in the order of time: a start, its end, the next start.
#[derive(Clone, Copy)]
struct Edges {
    at: [Sample; EDGES],
    held: usize,
}

impl Edges {
    fn new() -> Self {
        Edges {
            at: [Sample(0); EDGES],
            held: 0,
        }
    }

    fn push(&mut self, edge: Sample) {
        self.at[self.held] = edge;
        self.held += 1;
    }

    /// Drops the intervals whose ramps were over at `gone`.
    fn forget(&mut self, gone: u64) {
        while let [_, end, ..] = self.at[..self.held]
            && end.0 + u64::from(RAMP) <= gone
        {
            self.at.copy_within(2..self.held, 0);
            self.held -= 2;
        }
    }

    /// How much of the sample `n` is kept.
    // A ramp has far fewer steps than a `u16` counts.
    #[allow(clippy::cast_possible_truncation)]
    fn weight(&self, n: Sample) -> f32 {
        let ramp = |edge: Sample| f32::from(n.since(edge).min(u64::from(RAMP)) as u16);
        let mut weight = 0.0;
        for (edge, sign) in self.at[..self.held]
            .iter()
            .zip([1.0, -1.0].into_iter().cycle())
        {
            weight += sign * ramp(*edge);
        }
        weight / f32::from(RAMP)
    }
}

/// What a write does to the place it is at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// It takes the place of what was there: the first turn of a loop.
    Over(f32),
    /// It is added to what was there.
    Onto(f32),
}

/// The intervals recorded onto one loop, all counted from its start.
#[derive(Clone, Copy)]
pub struct Taking {
    from: Sample,
    len: NonZeroUsize,
    /// The end of the first turn, when the first turn is being recorded; else `from`.
    first: Sample,
    late: Late,
    edges: Edges,
}

/// The sample since which `phase` keeps what it hears.
#[must_use]
pub fn since(phase: Phase) -> Option<Sample> {
    match phase {
        Phase::Recording { from } => Some(from),
        Phase::Overdubbing { since, .. } => Some(since),
        Phase::Empty(_) | Phase::Stopped { .. } | Phase::Playing { .. } => None,
    }
}

impl Taking {
    /// A recording that begins at `from`. It fills the tape unless it is ended before.
    fn recording(from: Sample, late: Late) -> Taking {
        let end = Sample(from.0 + TAPE as u64);
        let mut edges = Edges::new();
        edges.push(from);
        edges.push(end);
        Taking {
            from,
            len: Phase::FULL,
            first: end,
            late,
            edges,
        }
    }

    /// Where the microphone's sample at `n` goes, and how.
    // A place is below the length of the tape.
    #[allow(clippy::cast_possible_truncation)]
    #[must_use]
    pub fn place(&self, n: Sample) -> Option<(usize, Way)> {
        let heard = Sample(n.0.checked_sub(u64::from(self.late.samples()))?);
        if heard < self.from {
            return None;
        }
        let place = (heard.since(self.from) % self.len.get() as u64) as usize;
        let weight = self.edges.weight(heard);
        if heard < self.first {
            Some((place, Way::Over(weight)))
        } else {
            (weight > 0.0).then_some((place, Way::Onto(weight)))
        }
    }

    /// The first of the thread's samples that is written in another way when `self` follows `before` by a decision at `at`.
    /// More on the same loop changes what was heard from `at` on. A new loop ends the one before it at once.
    #[must_use]
    pub fn follows(&self, before: Option<&Taking>, at: Sample) -> Sample {
        if before.is_some_and(|before| (before.from, before.late) != (self.from, self.late)) {
            at
        } else {
            Sample(at.0 + u64::from(self.late.samples()))
        }
    }

    /// What is taken after `pressed` has begun or ended an interval, by turning `before` into `after`; `now` is the thread's sample.
    #[must_use]
    pub fn turn(
        taking: Option<Taking>,
        before: Phase,
        after: Phase,
        pressed: Pressed,
        now: Sample,
    ) -> Option<Taking> {
        let Pressed { at, late, .. } = pressed;
        let ended = taking.map(|mut taking| {
            if since(before).is_some() {
                if let Phase::Recording { .. } = before {
                    taking.edges.held -= 1;
                    taking.first = at;
                    taking.len = after.len().unwrap_or(taking.len);
                }
                taking.edges.push(at);
            }
            taking
                .edges
                .forget(now.0.saturating_sub(PAST as u64 + u64::from(Late::MOST)));
            taking
        });
        match after {
            Phase::Recording { from } => Some(Taking::recording(from, late)),
            Phase::Overdubbing { from, len, since } => {
                let turns = |taking: &Taking| from.since(taking.from) % len.get() as u64 == 0;
                let same = ended.filter(|taking| taking.late == late && turns(taking));
                let mut taking = same.unwrap_or(Taking {
                    from,
                    len,
                    first: from,
                    late,
                    edges: Edges::new(),
                });
                taking.edges.push(since);
                Some(taking)
            }
            Phase::Empty(_) | Phase::Stopped { .. } | Phase::Playing { .. } => ended,
        }
    }
}
