//! The cycle, and the lengths that are together with it: its whole turns, and a half, a third and a quarter of one.

use std::num::NonZeroU32;

use crate::{RATE, Sample};

/// The samples of a grain, in which a cycle is counted. Each part of a cycle is a whole number of samples, because 48 is
/// divided by 2, 3 and 4.
pub const GRAIN: Sample = 48;

/// The shortest circle and the longest: a tenth of a second and a minute.
pub const SHORTEST: Sample = RATE / 10;
pub const LONGEST: Sample = 60 * RATE;
const _: () = assert!(SHORTEST % GRAIN == 0 && LONGEST % GRAIN == 0);

/// The grains of the shortest.
const LEAST: NonZeroU32 = NonZeroU32::new(100).unwrap();
const _: () = assert!(LEAST.get() as Sample * GRAIN == SHORTEST);

/// The most by which a press that ends a recording can miss the end.
const LATE: Sample = RATE / 4;

/// The length of the first circle, in grains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cycle(NonZeroU32);

impl Cycle {
    /// The nearest to a recording of `samples`.
    #[must_use]
    pub fn nearest(samples: Sample) -> Cycle {
        let more = (samples - SHORTEST).clamp(0, LONGEST - SHORTEST);
        // It is at most the grains of a minute.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let grains = ((more + GRAIN / 2) / GRAIN) as u32;
        Cycle(LEAST.saturating_add(grains))
    }

    #[must_use]
    pub fn samples(self) -> Sample {
        Sample::from(self.0.get()) * GRAIN
    }
}

/// A length, as the cycle measures it, from short to long.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Length {
    Quarter,
    Third,
    Half,
    Turns(NonZeroU32),
}

impl Length {
    pub const TURN: Length = Length::Turns(NonZeroU32::MIN);

    #[must_use]
    pub fn samples(self, cycle: Cycle) -> Sample {
        let cycle = cycle.samples();
        match self {
            Length::Quarter => cycle / 4,
            Length::Third => cycle / 3,
            Length::Half => cycle / 2,
            Length::Turns(turns) => cycle * Sample::from(turns.get()),
        }
    }

    fn longer(self) -> Length {
        match self {
            Length::Quarter => Length::Third,
            Length::Third => Length::Half,
            Length::Half => Length::TURN,
            Length::Turns(turns) => Length::Turns(turns.saturating_add(1)),
        }
    }

    /// The lengths that a circle can have, where there is room for so many samples.
    fn ladder(cycle: Cycle, room: Sample) -> impl Iterator<Item = Length> {
        std::iter::successors(Some(Length::Quarter), |length| Some(length.longer()))
            .skip_while(move |length| length.samples(cycle) < SHORTEST)
            .take_while(move |length| length.samples(cycle) <= room.min(LONGEST))
    }

    /// The longest that there is room for; nothing where there is room for none.
    #[must_use]
    pub fn longest(cycle: Cycle, room: Sample) -> Option<Length> {
        Length::ladder(cycle, room).last()
    }

    /// By how much a press before or after the end still means the end.
    fn slack(self, cycle: Cycle) -> Sample {
        let least = self.samples(cycle).min(cycle.samples());
        (least / 8).min(LATE)
    }

    /// How much of a recording of `samples` is played, where this is what it becomes: all of the length also where it was
    /// ended a little early, so that the seam has no hole.
    #[must_use]
    pub fn played(self, cycle: Cycle, samples: Sample) -> Sample {
        let len = self.samples(cycle);
        if samples + self.slack(cycle) >= len {
            len
        } else {
            samples
        }
    }

    /// What a recording of `samples` becomes: the shortest length that loses no more of it than the slack.
    #[must_use]
    pub fn of(cycle: Cycle, samples: Sample, longest: Length) -> Length {
        Length::ladder(cycle, longest.samples(cycle))
            .find(|length| samples <= length.samples(cycle) + length.slack(cycle))
            .unwrap_or(longest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_of_every_cycle_are_exact() {
        for samples in [0, 1, SHORTEST, 100_003, 1_000_001, LONGEST, LONGEST * 2] {
            let cycle = Cycle::nearest(samples);
            assert_eq!(2 * Length::Half.samples(cycle), cycle.samples());
            assert_eq!(3 * Length::Third.samples(cycle), cycle.samples());
            assert_eq!(4 * Length::Quarter.samples(cycle), cycle.samples());
            let moved = (cycle.samples() - samples.clamp(SHORTEST, LONGEST)).abs();
            assert!(moved <= GRAIN / 2, "{samples} moved by {moved}");
        }
    }

    #[test]
    fn a_recording_snaps_to_the_length_that_keeps_it() {
        let cycle = Cycle::nearest(2 * RATE);
        let turns = |turns| NonZeroU32::new(turns).map_or(Length::Half, Length::Turns);
        let snaps = |samples| Length::of(cycle, samples, turns(4));
        assert_eq!(snaps(1), Length::Quarter);
        assert_eq!(snaps(24_000 + 3_000), Length::Quarter);
        assert_eq!(snaps(24_000 + 3_001), Length::Third);
        assert_eq!(snaps(48_000 - 9_000), Length::Half);
        assert_eq!(snaps(96_000 + 12_000), Length::TURN);
        assert_eq!(snaps(96_000 + 12_001), turns(2));
        // Nothing is longer than what there is room for.
        assert_eq!(snaps(LONGEST), turns(4));
    }

    #[test]
    fn a_recording_that_ends_early_is_played_to_where_it_was_ended() {
        let cycle = Cycle::nearest(2 * RATE);
        let played = |samples| Length::TURN.played(cycle, samples);
        assert_eq!(played(83_999), 83_999);
        assert_eq!(played(84_000), 96_000);
        assert_eq!(played(97_000), 96_000);
    }

    #[test]
    fn a_short_cycle_has_no_parts_and_a_small_room_has_no_length() {
        let short = Cycle::nearest(SHORTEST);
        assert_eq!(
            Length::ladder(short, LONGEST).next(),
            Some(Length::TURN),
            "a part of it would be too short"
        );
        assert_eq!(Length::longest(short, SHORTEST - 1), None);
        let minute = Cycle::nearest(LONGEST);
        assert_eq!(Length::longest(minute, 2 * LONGEST), Some(Length::TURN));
    }
}
