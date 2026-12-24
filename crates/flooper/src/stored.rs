//! The decisions as the Prodrome's events: the schema a [`Log`](crate::log::Log)'s store holds, and the print of
//! each decision.
//!
//! An event prints as its decision's constructor with the fields `session`, `at`, `actor`, `number`, then the
//! decision's own. Every decision writes the schema's one register, so each rests on the one before it and the store's
//! fold is the decisions in the order they were made.

use std::convert::Infallible;
use std::num::NonZeroU32;

use chrono::{DateTime, Datelike, Timelike};
use prodrome::event::Actor;
use prodrome::fold::sole::{One, Only, Whole};
use prodrome::literal::codec::{Constructor, Fields, Literal, no_arm};
use prodrome::literal::{Datetime, ProdromeError, Value};
use prodrome::schema::headed::{Body, Event};

use crate::log::{Decision, Late, Opened, Press, Pressed, Rate, Sample, Wall};

/// The one entity the store is about: the looper's session.
pub const SESSION: &str = "session";

/// The only writer of the log.
pub const ACTOR: &str = "flooper";

/// The clock of a run: its samples in a second, and the wall time of its sample 0 in milliseconds from 1970.
const OPEN: Constructor = (
    "Open",
    &["session", "at", "actor", "number", "rate", "began"],
);
const RECORD: Constructor = (
    "Record",
    &["session", "at", "actor", "number", "sample", "late"],
);
const STOP: Constructor = (
    "Stop",
    &["session", "at", "actor", "number", "sample", "late"],
);
const OVERDUB: Constructor = (
    "Overdub",
    &["session", "at", "actor", "number", "sample", "late"],
);
const PLAY: Constructor = (
    "Play",
    &["session", "at", "actor", "number", "sample", "late"],
);

const CLEAR: Constructor = (
    "Clear",
    &["session", "at", "actor", "number", "sample", "late"],
);
const PUT_BACK: Constructor = (
    "PutBack",
    &["session", "at", "actor", "number", "sample", "late"],
);

/// What the store holds for one decision, and how many decisions came before it. Two decisions at one sample can print
/// alike, and the store keeps one event for a print, so the number keeps each its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numbered {
    pub number: u64,
    pub decision: Decision,
}

/// The Prodrome's event of a decision.
pub type Stored = Event<Numbered>;

/// The event that records `decision` as number `number`. Its instant is the wall time at which its run began; how far
/// into the run a press was is its sample.
#[must_use]
pub fn stored(number: u64, began: Wall, decision: Decision) -> Stored {
    let actor = Actor::new(ACTOR).expect("the actor's name is lowercase letters");
    Event::of(
        SESSION.to_owned(),
        instant(began),
        actor,
        Numbered { number, decision },
    )
}

/// The last millisecond of the Prodrome's calendar: 9999-12-31 at 23:59:59.999.
const LAST: u64 = 253_402_300_799_999;

/// The wall time as the Prodrome writes it. Later than [`LAST`], the instant stops; [`OPEN`] keeps the exact time.
fn instant(Wall(millis): Wall) -> Datetime {
    let millis = i64::try_from(millis.min(LAST)).expect("under 2.6e14");
    let when = DateTime::from_timestamp_millis(millis).expect("a date of the calendar");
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

    const EVENTS: &'static [Constructor] = &[OPEN, RECORD, STOP, OVERDUB, PLAY, CLEAR, PUT_BACK];

    fn writes(&self) -> impl Iterator<Item = Only> {
        [Only].into_iter()
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        let (constructor, own) = match self.decision {
            Decision::Opened(Opened { rate, began }) => {
                (OPEN, vec![rate.hertz().to_value(), began.0.to_value()])
            }
            Decision::Pressed(Pressed { at, press, late }) => {
                let constructor = match press {
                    Press::Record => RECORD,
                    Press::Stop => STOP,
                    Press::Overdub => OVERDUB,
                    Press::Play => PLAY,
                    Press::Clear => CLEAR,
                    Press::PutBack => PUT_BACK,
                };
                (
                    constructor,
                    vec![at.0.to_value(), late.samples().to_value()],
                )
            }
        };
        let leading = [self.number.to_value()];
        (constructor, leading.into_iter().chain(own).collect())
    }

    fn parse(fields: &mut Fields) -> Result<Stored, ProdromeError> {
        let pressed = |fields: &mut Fields, press| {
            let at = Sample(fields.get("sample")?);
            let late = Late::clamped(fields.get("late")?);
            Ok::<_, ProdromeError>(Decision::Pressed(Pressed { at, press, late }))
        };
        let decision = match fields.name() {
            "Open" => Decision::Opened(Opened {
                rate: NonZeroU32::new(fields.get("rate")?)
                    .map(Rate)
                    .ok_or_else(|| ProdromeError::invalid("Open.rate is zero"))?,
                began: Wall(fields.get("began")?),
            }),
            "Record" => pressed(fields, Press::Record)?,
            "Stop" => pressed(fields, Press::Stop)?,
            "Overdub" => pressed(fields, Press::Overdub)?,
            "Play" => pressed(fields, Press::Play)?,
            "Clear" => pressed(fields, Press::Clear)?,
            "PutBack" => pressed(fields, Press::PutBack)?,
            other => return Err(no_arm(Self::NAME, other)),
        };
        Ok(Event::of(
            fields.get("session")?,
            fields.get("at")?,
            fields.get("actor")?,
            Numbered {
                number: fields.get("number")?,
                decision,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use prodrome::event::{canonical, parse_event};
    use prodrome::schema::headed::Constructors;
    use proptest::prelude::*;

    use super::*;

    fn decisions() -> impl Strategy<Value = Decision> {
        let opened = (any::<NonZeroU32>(), any::<u64>()).prop_map(|(rate, began)| {
            Decision::Opened(Opened {
                rate: Rate(rate),
                began: Wall(began),
            })
        });
        let taken = (
            any::<u64>(),
            proptest::sample::select(Press::ALL.to_vec()),
            any::<u32>(),
        )
            .prop_map(|(at, press, late)| {
                Decision::Pressed(Pressed {
                    at: Sample(at),
                    press,
                    late: Late::clamped(late),
                })
            });
        prop_oneof![opened, taken]
    }

    proptest! {
        /// Each decision's print parses back to it, whatever the sample, the rate and the clock on the wall.
        #[test]
        fn a_print_parses_back_to_its_decision(number: u64, began: u64, decision in decisions()) {
            let event = stored(number, Wall(began), decision);
            let back: Stored = parse_event(&Constructors::<Numbered>::default(), &canonical(&event))
                .expect("the print parses");
            prop_assert_eq!(back, event);
        }
    }
}
