//! The decisions as the Prodrome's events: the schema a [`Log`](crate::log::Log)'s store holds, and the print of
//! each decision.
//!
//! An event prints as its decision's constructor with the fields `session`, `at`, `actor`, `number`, `sample`, then
//! the decision's own. Every decision writes the schema's one register, so each rests on the one before it and the
//! store's fold is the decisions in the order the writer received them.

use std::convert::Infallible;
use std::num::NonZeroUsize;

use chrono::{DateTime, Datelike, TimeDelta, Timelike};
use prodrome::event::Actor;
use prodrome::fold::sole::{One, Only, Whole};
use prodrome::literal::codec::{Constructor, Fields, Literal, no_arm};
use prodrome::literal::{Datetime, ProdromeError, Value};
use prodrome::schema::headed::{Body, Event};

use crate::clocks::RATE;
use crate::log::{Decision, Entry, Press, Sample};

/// The one entity the store is about: the looper's session.
pub const SESSION: &str = "session";

/// The only writer of the log.
pub const ACTOR: &str = "flooper";

const RECORD: Constructor = ("Record", &["session", "at", "actor", "number", "sample"]);
const STOP: Constructor = ("Stop", &["session", "at", "actor", "number", "sample"]);
const OVERDUB: Constructor = ("Overdub", &["session", "at", "actor", "number", "sample"]);
const PLAY: Constructor = ("Play", &["session", "at", "actor", "number", "sample"]);
/// The target gain as the bits of its `f32`, so that every gain prints and reads back exactly.
const GAIN: Constructor = (
    "Gain",
    &["session", "at", "actor", "number", "sample", "bits"],
);
const LENGTH: Constructor = (
    "Length",
    &["session", "at", "actor", "number", "sample", "len", "audio"],
);

/// What the store holds for one decision: the entry, and how many decisions came before it. Two decisions at one
/// sample can print alike, and the store keeps one event for a print, so the number keeps each its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numbered {
    pub number: u64,
    pub entry: Entry,
}

/// The Prodrome's event of a decision.
pub type Stored = Event<Numbered>;

/// The event that records `entry` as decision number `number`.
#[must_use]
pub fn stored(number: u64, entry: Entry) -> Stored {
    let actor = Actor::new(ACTOR).expect("the actor's name is lowercase letters");
    Event::of(
        SESSION.to_owned(),
        instant(entry.at),
        actor,
        Numbered { number, entry },
    )
}

/// The last sample whose instant is a date of the calendar: 9999-12-31 at 23:59:59.
const LAST: u64 = 253_402_300_799 * RATE as u64;

/// Sample `at` of the audio clock as the instant that far from 1970. Later than [`LAST`], the instant stops; the
/// sample field of the print keeps the exact time.
fn instant(at: Sample) -> Datetime {
    let at = at.0.min(LAST);
    let rate = u64::from(RATE);
    let since = TimeDelta::seconds(i64::try_from(at / rate).expect("under 2.6e11 seconds"))
        + TimeDelta::microseconds(i64::try_from(at % rate * 1_000_000 / rate).expect("under 1e6"));
    let when = DateTime::UNIX_EPOCH.naive_utc() + since;
    Datetime::new(
        when.year(),
        when.month(),
        when.day(),
        when.hour(),
        when.minute(),
        when.second(),
        when.nanosecond() / 1_000,
    )
    .expect("every instant from 1970 to 9999 is a datetime")
}

impl Body for Numbered {
    type Key = String;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Stored>>;
    type Refusal = Infallible;

    const NAME: &'static str = "Decision";

    const EVENTS: &'static [Constructor] = &[RECORD, STOP, OVERDUB, PLAY, GAIN, LENGTH];

    fn writes(&self) -> impl Iterator<Item = Only> {
        [Only].into_iter()
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        let (constructor, own) = match self.entry.decision {
            Decision::Press(Press::Record) => (RECORD, Vec::new()),
            Decision::Press(Press::Stop) => (STOP, Vec::new()),
            Decision::Press(Press::Overdub) => (OVERDUB, Vec::new()),
            Decision::Press(Press::Play) => (PLAY, Vec::new()),
            Decision::Press(Press::Gain(gain)) => (GAIN, vec![gain.to_bits().to_value()]),
            Decision::Length { len, audio } => {
                (LENGTH, vec![len.get().to_value(), audio.to_value()])
            }
        };
        let leading = [self.number.to_value(), self.entry.at.0.to_value()];
        (constructor, leading.into_iter().chain(own).collect())
    }

    fn parse(fields: &mut Fields) -> Result<Stored, ProdromeError> {
        let decision = match fields.name() {
            "Record" => Decision::Press(Press::Record),
            "Stop" => Decision::Press(Press::Stop),
            "Overdub" => Decision::Press(Press::Overdub),
            "Play" => Decision::Press(Press::Play),
            "Gain" => Decision::Press(Press::Gain(f32::from_bits(fields.get("bits")?))),
            "Length" => Decision::Length {
                len: NonZeroUsize::new(fields.get("len")?)
                    .ok_or_else(|| ProdromeError::invalid("Length.len is zero"))?,
                audio: fields.get("audio")?,
            },
            other => return Err(no_arm(Self::NAME, other)),
        };
        Ok(Event::of(
            fields.get("session")?,
            fields.get("at")?,
            fields.get("actor")?,
            Numbered {
                number: fields.get("number")?,
                entry: Entry {
                    at: Sample(fields.get("sample")?),
                    decision,
                },
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use prodrome::event::{canonical, parse_event};
    use prodrome::schema::headed::Constructors;

    use super::*;

    /// Each decision's print parses back to it, whatever the sample, even one past the calendar.
    #[test]
    fn a_print_parses_back_to_its_decision() {
        let audio = crate::blob::name_of(&[0.5; 4]);
        let len = NonZeroUsize::new(7).expect("a length");
        let decisions = [
            Decision::Press(Press::Record),
            Decision::Press(Press::Stop),
            Decision::Press(Press::Overdub),
            Decision::Press(Press::Play),
            Decision::Press(Press::Gain(0.3)),
            Decision::Length { len, audio },
        ];
        for at in [0, 48_000, 123_457, u64::MAX] {
            for decision in decisions {
                let event = stored(
                    3,
                    Entry {
                        at: Sample(at),
                        decision,
                    },
                );
                let back: Stored =
                    parse_event(&Constructors::<Numbered>::default(), &canonical(&event))
                        .expect("the print parses");
                assert_eq!(back, event);
            }
        }
    }
}
