//! What a circle is made of, and what it gives at a sample.

use flooper::tape::{RAMP, part};

use crate::Sample;
use crate::length::{Cycle, Length};
use crate::set::Nth;
use crate::tape::{PAGE, Played};

/// A tenth of the loudness that a circle was recorded with, to one and a half of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loudness(u8);

impl Loudness {
    pub const LOUDEST: Loudness = Loudness(15);
    pub const AS_PLAYED: Loudness = Loudness(10);

    #[must_use]
    pub fn new(tenths: u8) -> Option<Loudness> {
        (1..=Self::LOUDEST.0)
            .contains(&tenths)
            .then_some(Loudness(tenths))
    }

    #[must_use]
    pub fn tenths(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn louder(self) -> Option<Loudness> {
        Self::new(self.0 + 1)
    }

    #[must_use]
    pub fn softer(self) -> Option<Loudness> {
        Self::new(self.0 - 1)
    }

    /// What a sample is multiplied by.
    #[must_use]
    pub fn share(self) -> f32 {
        f32::from(self.0) * f32::from(self.0) / 100.0
    }

    // What an ear takes for half as loud is a quarter of the samples. The product is at most nine quarters of `x`.
    #[allow(clippy::cast_possible_truncation)]
    pub(crate) fn of(self, x: i32) -> i32 {
        let square = i64::from(self.0) * i64::from(self.0);
        (i64::from(x) * square / 100) as i32
    }
}

/// How loud a circle is heard at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Silent,
    At(Loudness),
}

impl Level {
    pub(crate) fn of(self, x: i32) -> i32 {
        match self {
            Level::Silent => 0,
            Level::At(loudness) => loudness.of(x),
        }
    }
}

/// How far a ramp is, so many samples after it began.
// It is between 0 and `RAMP`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn ramp(samples: Sample) -> u16 {
    samples.clamp(0, Sample::from(RAMP)) as u16
}

/// What is heard of `first` and of all that it changed to since, each with how many samples ago: each change adds as
/// much of its difference as its ramp has risen. The page's player and the steps of a part both change by this. It is
/// linear in the samples, so the change of a sum is the sum of the changes, and what is recorded of presses is what
/// was heard of them.
pub(crate) fn changed(first: i32, then: impl Iterator<Item = (Sample, i32)>) -> i32 {
    let (mut before, mut heard) = (first, first);
    for (since, after) in then {
        heard = heard.wrapping_add(part(after.wrapping_sub(before), ramp(since)));
        before = after;
    }
    heard
}

/// An interval of what was played, and the place of its first sample in the circle. The first recording of a circle, each
/// layer and the time in which circles were pressed are this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Take {
    pub since: Sample,
    pub until: Sample,
    pub place: Sample,
}

impl Take {
    /// How much of what was played at `n` is kept, in [`RAMP`] steps. The ramp that ends a take is the one that begins it
    /// again a turn later, so the seam needs no other rule.
    fn keeps(&self, n: Sample) -> u16 {
        ramp(n - self.since) - ramp(n - self.until)
    }

    /// The samples of tape that it takes, in whole pages.
    pub(crate) fn tape(&self) -> Sample {
        let page = |n: Sample| n.div_euclid(PAGE);
        (page(self.until + Sample::from(RAMP)) - page(self.since) + 1) * PAGE
    }

    /// What it gives at `place` of a circle of `len` samples: all that `source` had there before `now`.
    pub(crate) fn at(
        &self,
        place: Sample,
        len: Sample,
        now: Sample,
        source: impl Fn(Sample) -> i32,
    ) -> i32 {
        let first = self.since + (place - self.place).rem_euclid(len);
        let ends = (self.until + Sample::from(RAMP)).min(now);
        let mut sum = 0_i32;
        let mut n = first;
        while n < ends {
            sum = sum.wrapping_add(part(source(n), self.keeps(n)));
            n += len;
        }
        sum
    }
}

/// How loud a circle inside another was, over the recording that has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Steps {
    pub first: Level,
    /// From so many samples after the recording began, each later than the one before it.
    pub then: Vec<(Sample, Level)>,
}

impl Steps {
    #[must_use]
    pub fn at(&self, since: Sample) -> Level {
        let changes = self.then.iter().take_while(|(from, _)| *from <= since);
        changes.last().map_or(self.first, |(_, level)| *level)
    }

    /// `x` at the level of that moment, changing as the page changed it.
    fn of(&self, since: Sample, x: i32) -> i32 {
        let then = self.then.iter().take_while(|(from, _)| *from <= since);
        let then = then.map(|(from, level)| (since - from, level.of(x)));
        changed(self.first.of(x), then)
    }
}

/// Whether a part is heard as it was tapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mute {
    AsTapped,
    Silent,
}

impl Mute {
    pub(crate) fn other(self) -> Mute {
        match self {
            Mute::AsTapped => Mute::Silent,
            Mute::Silent => Mute::AsTapped,
        }
    }
}

/// A circle inside another: the circle that was there, and how loud it was while the other was recorded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inner {
    /// The number that it had, which no other circle gets while it is held.
    pub nth: Nth,
    pub made: Made,
    /// Its place when the recording began.
    pub phase: Sample,
    pub steps: Steps,
    pub mute: Mute,
    /// How it was on the page when the recording ended.
    pub was: Level,
}

impl Inner {
    /// How loud it is where it is heard: as it was last.
    #[must_use]
    pub fn loudness(&self) -> Loudness {
        let steps = self.steps.then.iter().map(|(_, level)| *level);
        let levels = [self.was, self.steps.first].into_iter().chain(steps);
        let heard = levels.rev().find_map(|level| match level {
            Level::Silent => None,
            Level::At(loudness) => Some(loudness),
        });
        heard.unwrap_or(Loudness::AS_PLAYED)
    }

    /// What it gives when `since` samples of the recording have passed, at `now`. Where the taps are recorded again it
    /// is as loud as it is tapped to be.
    fn sample(
        &self,
        now: Sample,
        since: Sample,
        cycle: Cycle,
        played: &impl Played,
        tapped: Option<Level>,
    ) -> i32 {
        match (tapped, self.mute) {
            (Some(Level::Silent), _) | (None, Mute::Silent) => return 0,
            (Some(Level::At(_)), _) | (None, Mute::AsTapped) => {}
        }
        let place = (self.phase + since).rem_euclid(self.made.length.samples(cycle));
        let x = self.made.sum(place, cycle, now, played);
        tapped.map_or_else(|| self.steps.of(since, x), |level| level.of(x))
    }
}

/// The numbers of circles inside another.
#[must_use]
pub fn nths(inner: &[Inner]) -> Vec<Nth> {
    inner.iter().map(|inner| inner.nth).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// What the hands played.
    Played(Take),
    /// The circles that were pressed in that time.
    Circles(Take, Vec<Inner>),
}

impl Part {
    fn at(
        &self,
        place: Sample,
        len: Sample,
        cycle: Cycle,
        now: Sample,
        played: &impl Played,
    ) -> i32 {
        match self {
            Part::Played(take) => take.at(place, len, now, |n| played.at(n)),
            Part::Circles(take, inner) => {
                circles(take, inner, None, place, len, cycle, now, played)
            }
        }
    }

    fn takes(&self, keep: &mut dyn FnMut(Take)) {
        match self {
            Part::Played(take) => keep(*take),
            Part::Circles(_, inner) => {
                for inner in inner {
                    inner.made.takes(keep);
                }
            }
        }
    }

    fn held(&self, keep: &mut dyn FnMut(Nth)) {
        match self {
            Part::Played(_) => {}
            Part::Circles(_, inner) => {
                for inner in inner {
                    keep(inner.nth);
                    inner.made.held(keep);
                }
            }
        }
    }
}

/// What circles inside another give, as loud as their steps say or as they are tapped.
#[allow(clippy::too_many_arguments)]
fn circles(
    take: &Take,
    inner: &[Inner],
    tapped: Option<&[Level]>,
    place: Sample,
    len: Sample,
    cycle: Cycle,
    now: Sample,
    played: &impl Played,
) -> i32 {
    take.at(place, len, now, |n| {
        inner.iter().enumerate().fold(0_i32, |sum, (i, inner)| {
            let tapped = tapped.and_then(|tapped| tapped.get(i)).copied();
            sum.wrapping_add(inner.sample(n, n - take.since, cycle, played, tapped))
        })
    })
}

impl Inner {
    /// Calls `keep` with each stretch of tape that sounds of it in a circle of `len` samples which has it from `take`
    /// on, as its steps say: the stretch at its place in that circle, and how loud.
    pub fn stretches(
        &self,
        take: &Take,
        len: Sample,
        cycle: Cycle,
        keep: &mut dyn FnMut(Take, f32),
    ) {
        let period = self.made.length.samples(cycle);
        let time = (take.until - take.since).min(len);
        let first = (0, self.steps.first);
        let steps: Vec<(Sample, Level)> = std::iter::once(first)
            .chain(self.steps.then.iter().copied())
            .collect();
        let ends = steps.iter().skip(1).map(|(from, _)| *from).chain([time]);
        for (&(from, level), to) in steps.iter().zip(ends) {
            let Level::At(loudness) = level else { continue };
            self.made.stretches(cycle, &mut |of, loud| {
                let n = of.until - of.since;
                // When it comes round, counted from the beginning of the recording, from before it on.
                let mut round =
                    (of.place - self.phase).rem_euclid(period) - (n / period + 1) * period;
                while round < to {
                    let (begins, ends) = (round.max(from), (round + n).min(to));
                    if begins < ends {
                        let stretch = Take {
                            since: of.since + begins - round,
                            until: of.since + ends - round,
                            place: (take.place + begins).rem_euclid(len),
                        };
                        keep(stretch, loud * loudness.share());
                    }
                    round += period;
                }
            });
        }
    }
}

impl Part {
    /// The same of a part of a circle.
    pub fn stretches(&self, len: Sample, cycle: Cycle, keep: &mut dyn FnMut(Take, f32)) {
        match self {
            Part::Played(take) => keep(*take, 1.0),
            Part::Circles(take, inner) => {
                for inner in inner {
                    match inner.mute {
                        Mute::AsTapped => inner.stretches(take, len, cycle, keep),
                        Mute::Silent => {}
                    }
                }
            }
        }
    }
}

/// Which taps are put away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Away {
    /// The ones from before, and Undo brings them.
    Old,
    /// The ones that were tapped last, and Redo brings them.
    New,
}

/// What was added last, which alone can be taken away and put back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Last {
    Nothing,
    Kept(Part),
    Undone(Part),
    /// The circles of it were tapped again: the taps that are heard, and the ones that are put away.
    Tapped(Away, Part, Part),
}

/// A circle without its loudness: what is in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub length: Length,
    /// What the hands played when it was recorded first, and after it all parts but the last.
    pub first: Take,
    pub under: Vec<Part>,
    pub last: Last,
}

impl Made {
    /// All parts beside the first take that are heard.
    pub fn parts(&self) -> impl Iterator<Item = &Part> {
        let last = match &self.last {
            Last::Kept(part) | Last::Tapped(_, part, _) => Some(part),
            Last::Nothing | Last::Undone(_) => None,
        };
        self.under.iter().chain(last)
    }

    /// Calls `keep` with each stretch of tape that sounds in it, at its place, and how loud.
    pub fn stretches(&self, cycle: Cycle, keep: &mut dyn FnMut(Take, f32)) {
        keep(self.first, 1.0);
        let len = self.length.samples(cycle);
        for part in self.parts() {
            part.stretches(len, cycle, keep);
        }
    }

    /// The circles that are heard inside it, and the time in which they were pressed.
    #[must_use]
    pub fn inner(&self) -> Option<(&Take, &[Inner])> {
        self.parts().find_map(|part| match part {
            Part::Circles(take, inner) => Some((take, inner.as_slice())),
            Part::Played(_) => None,
        })
    }

    pub(crate) fn inner_mut(&mut self) -> Option<&mut Vec<Inner>> {
        let last = match &mut self.last {
            Last::Kept(part) | Last::Tapped(_, part, _) => Some(part),
            Last::Nothing | Last::Undone(_) => None,
        };
        self.under
            .iter_mut()
            .chain(last)
            .find_map(|part| match part {
                Part::Circles(_, inner) => Some(inner),
                Part::Played(_) => None,
            })
    }

    /// What it is when it goes inside another: what can be put back or brought back stays outside.
    #[must_use]
    pub(crate) fn heard_only(&self) -> Made {
        Made {
            length: self.length,
            first: self.first,
            under: self.parts().cloned().collect(),
            last: Last::Nothing,
        }
    }

    /// The sum of its parts at `place`, at `now`.
    pub(crate) fn sum(
        &self,
        place: Sample,
        cycle: Cycle,
        now: Sample,
        played: &impl Played,
    ) -> i32 {
        let len = self.length.samples(cycle);
        let first = self.first.at(place, len, now, |n| played.at(n));
        self.parts().fold(first, |sum, more| {
            sum.wrapping_add(more.at(place, len, cycle, now, played))
        })
    }

    /// The same where its circles are as loud as they are tapped to be, over a whole turn.
    pub(crate) fn sum_tapped(
        &self,
        tapped: &[Level],
        place: Sample,
        cycle: Cycle,
        now: Sample,
        played: &impl Played,
    ) -> i32 {
        let len = self.length.samples(cycle);
        let first = self.first.at(place, len, now, |n| played.at(n));
        self.parts().fold(first, |sum, more| {
            sum.wrapping_add(match more {
                Part::Played(_) => more.at(place, len, cycle, now, played),
                Part::Circles(take, inner) => {
                    let until = take.since + len;
                    let take = Take { until, ..*take };
                    circles(&take, inner, Some(tapped), place, len, cycle, now, played)
                }
            })
        })
    }

    /// Calls `keep` with each take of tape that it holds, with those that can be put back.
    pub(crate) fn takes(&self, keep: &mut dyn FnMut(Take)) {
        keep(self.first);
        self.all(|part| part.takes(keep));
    }

    /// Calls `keep` with the number of each circle that it holds.
    pub(crate) fn held(&self, keep: &mut dyn FnMut(Nth)) {
        self.all(|part| part.held(keep));
    }

    fn all(&self, mut keep: impl FnMut(&Part)) {
        let (last, other) = match &self.last {
            Last::Kept(part) | Last::Undone(part) => (Some(part), None),
            Last::Tapped(_, part, other) => (Some(part), Some(other)),
            Last::Nothing => (None, None),
        };
        for part in self.under.iter().chain(last).chain(other) {
            keep(part);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Circle {
    pub made: Made,
    pub loudness: Loudness,
}

impl Circle {
    pub(crate) fn new(length: Length, first: Take, last: Last) -> Circle {
        Circle {
            made: Made {
                length,
                first,
                under: vec![],
                last,
            },
            loudness: Loudness::AS_PLAYED,
        }
    }
}
