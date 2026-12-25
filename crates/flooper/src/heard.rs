//! The one map from the moments of the thread that draws to the samples that are heard. A press is stamped by it and the
//! hand is drawn by it, so at a press the hand points at the press's stamp.

use std::collections::VecDeque;

use clocked::Clock;
use scene::Time;

use crate::log::{Rate, Sample};

/// The clock of the thread that draws: a tick at each frame, and at each key or click.
pub struct Frame;
impl Clock for Frame {}

/// The clock of the sound that a run makes. It begins at the run's sample 0, and stands still while the driver is held up.
pub struct Speaker;
impl Clock for Speaker {}

/// What a driver says of its clock: a moment with the time of the sound that left the speaker then, and how far the sound
/// is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Said {
    pub heard: (Time<Frame>, Time<Speaker>),
    pub made: Time<Speaker>,
}

/// How far back a moment may lie and still be mapped as it was when it was the latest: an event is told of after it
/// happened. In seconds.
const KEPT: f64 = 1.0;

/// Room for the moments of [`KEPT`], for a host that asks up to a thousand times in a second. It allocates nothing then.
const ROOM: usize = 1_024;

/// The map. What the driver says may jump, back as well as forward. A later moment never gets an earlier sample, and a
/// moment that is asked twice gets one answer, for as long as it is less than [`KEPT`] before the latest. No sample is
/// heard before it is made.
pub struct Heard {
    rate: Rate,
    /// The moments asked so far, in order, each with its answer. The map is the line between two of them.
    knots: VecDeque<(Time<Frame>, Time<Speaker>)>,
}

impl Heard {
    #[must_use]
    pub fn new(rate: Rate) -> Self {
        Self {
            rate,
            knots: VecDeque::with_capacity(ROOM),
        }
    }

    /// The sample heard at `moment`, when the driver says `said`.
    pub fn at(&mut self, said: Said, moment: Time<Frame>) -> Sample {
        let now = earlier(later(moment.across(said.heard), Time::ZERO), said.made);
        let after = self.knots.partition_point(|&(at, _)| at < moment);
        let heard = match (
            after.checked_sub(1).map(|n| self.knots[n]),
            self.knots.get(after),
        ) {
            (before, None) => {
                let heard = before.map_or(now, |(_, last)| later(now, last));
                self.knots.push_back((moment, heard));
                while self.knots.get(1).is_some_and(|&(at, _)| moment - at > KEPT) {
                    self.knots.pop_front();
                }
                heard
            }
            (None, Some(&first)) => moment.across(first),
            (Some((a, x)), Some(&(b, y))) => x + (y - x) * ((moment - a) / (b - a)),
        };
        self.rate.sample(heard)
    }
}

fn earlier<C>(a: Time<C>, b: Time<C>) -> Time<C> {
    if b < a { b } else { a }
}

fn later<C>(a: Time<C>, b: Time<C>) -> Time<C> {
    if b > a { b } else { a }
}
