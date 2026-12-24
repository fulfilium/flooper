//! The one map from the moments of the thread that draws to the samples that are heard. A press is stamped by it and the
//! hand is drawn by it, so at a press the hand points at the press's stamp.

use std::collections::VecDeque;

use crate::log::{Rate, Sample};

/// A moment of the clock that draws, in milliseconds.
pub type Moment = f64;

/// What a driver says of its clock: at `moment`, the sample `heard` left the speaker, and it has made `made` samples.
/// Either may lie between two samples. A clock that is held up makes none, while the moments go on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Said {
    pub heard: f64,
    pub moment: Moment,
    pub made: f64,
}

/// How far back a moment may lie and still be mapped as it was when it was the latest: an event is told of after it
/// happened.
const KEPT: Moment = 1_000.0;

/// Room for the moments of [`KEPT`], for a host that asks up to a thousand times in a second. It allocates nothing then.
const ROOM: usize = 1_024;

/// The map. What the driver says may jump, back as well as forward. A later moment never gets an earlier sample, and a
/// moment that is asked twice gets one answer, for as long as it is less than [`KEPT`] before the latest. No sample is
/// heard before it is made.
pub struct Heard {
    rate: Rate,
    /// The moments asked so far, in order, each with its answer. The map is the line between two of them.
    knots: VecDeque<(Moment, f64)>,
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
    // Never below 0, and a sound of 2^53 samples lasts six thousand years.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn at(&mut self, said: Said, moment: Moment) -> Sample {
        let line = |(at, heard): (Moment, f64)| {
            (heard + (moment - at) * f64::from(self.rate.hertz()) / 1e3).max(0.0)
        };
        let now = line((said.moment, said.heard)).min(said.made);
        let after = self.knots.partition_point(|&(at, _)| at < moment);
        let heard = match (
            after.checked_sub(1).map(|n| self.knots[n]),
            self.knots.get(after),
        ) {
            (before, None) => {
                let heard = before.map_or(now, |(_, last)| now.max(last));
                self.knots.push_back((moment, heard));
                while self.knots.get(1).is_some_and(|&(at, _)| at < moment - KEPT) {
                    self.knots.pop_front();
                }
                heard
            }
            (None, Some(&first)) => line(first),
            (Some((a, x)), Some(&(b, y))) => x + (y - x) * ((moment - a) / (b - a)),
        };
        Sample(heard as u64)
    }
}
