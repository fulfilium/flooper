//! What crosses between a page and its audio thread, as bytes: an order or what a keyboard says one way, a reading the other.

use std::num::NonZeroUsize;

use clocked::Crosses;
use mpe::{Message, Parser};

use crate::clicks::Found;
use crate::keyboard::{Line, Told, What};
use crate::leak::Room;
use crate::log::{Both, Instrument, Last, Late, Loop, Press, Pressed, Sample, Source, TAPE};
use crate::sound::{Clicked, Lateness, Lost, Order, Reading};

/// In the place of the lateness that a microphone has.
const NONE: u32 = u32::MAX;

impl Crosses for Source {
    const LEN: usize = u32::LEN;

    fn depart(&self, out: &mut [u8]) {
        match *self {
            Source::Microphone(late) => late.samples(),
            Source::Strings => NONE,
        }
        .depart(out);
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        u32::arrive(bytes).map(|late| match late {
            NONE => Source::Strings,
            late => Source::Microphone(Late::clamped(late)),
        })
    }
}

/// An order: the sample, the press as its number or one of the two after them, and what the person plays.
type Ordered = ((u64, u8), Source);

/// The number of [`Order::Click`].
#[allow(clippy::cast_possible_truncation)]
const CLICK: u8 = Press::ALL.len() as u8;

/// That of [`Order::Plays`].
const PLAYS: u8 = CLICK + 1;

impl Crosses for Order {
    const LEN: usize = Ordered::LEN;

    fn depart(&self, out: &mut [u8]) {
        let told: Ordered = match *self {
            Order::Plays(Instrument::Microphone) => ((0, PLAYS), Source::Microphone(Late::NONE)),
            Order::Plays(Instrument::Strings) => ((0, PLAYS), Source::Strings),
            // It has no sample and no source, and these are not read.
            Order::Click => ((0, CLICK), Source::Strings),
            Order::Decided(Pressed { at, press, source }) => ((at.0, press as u8), source),
        };
        told.depart(out);
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        let ((at, number), source) = Ordered::arrive(bytes)?;
        Some(match (number, source) {
            (CLICK, _) => Order::Click,
            (PLAYS, Source::Microphone(_)) => Order::Plays(Instrument::Microphone),
            (PLAYS, Source::Strings) => Order::Plays(Instrument::Strings),
            (press, source) => Order::Decided(Pressed {
                at: Sample(at),
                press: *Press::ALL.get(usize::from(press))?,
                source,
            }),
        })
    }
}

impl Last {
    const ALL: [Last; 3] = [Last::First, Last::Layer, Last::Undone];
}

/// The length, what the last recording is, and what it is made of.
type Lies = (u32, (u8, Source));

impl Crosses for Loop {
    const LEN: usize = Lies::LEN;

    // A tape has far fewer samples than a `u32` counts.
    #[allow(clippy::cast_possible_truncation)]
    fn depart(&self, out: &mut [u8]) {
        let Loop { len, last, source } = *self;
        (len.get() as u32, (last as u8, source)).depart(out);
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        let (len, (last, source)) = Lies::arrive(bytes)?;
        Some(Loop {
            len: NonZeroUsize::new(len as usize).filter(|len| len.get() <= TAPE)?,
            last: *Last::ALL.get(usize::from(last))?,
            source,
        })
    }
}

/// The sample and the levels, the microphone's first; how late the last decision was, the greatest such, and the limit, and what
/// was lost: silent, then forgotten; whether the microphone hears the loop, how often the clicks were played, and what they found.
type Read = (
    ((u64, (f32, f32)), ((u64, (u64, u64)), (u64, u64))),
    (u8, (u32, u32)),
);

/// The clicks' number where they were not heard.
const UNHEARD: u32 = u32::MAX;

impl Crosses for Reading {
    const LEN: usize = Read::LEN;

    fn depart(&self, out: &mut [u8]) {
        let Reading {
            at,
            level,
            late,
            lost: Lost { silent, forgotten },
            room,
            clicked: Clicked { times, found },
        } = *self;
        let found = match found {
            Found::Unheard => UNHEARD,
            Found::Heard(late) => late.samples(),
        };
        let lost = (silent, forgotten);
        let late = (late.last, (late.most, late.limit));
        (
            ((at.0, (level.microphone, level.strings)), (late, lost)),
            (room as u8, (times, found)),
        )
            .depart(out);
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        let (((at, (microphone, strings)), (late, (silent, forgotten))), (room, (times, found))) =
            Read::arrive(bytes)?;
        let (last, (most, limit)) = late;
        let found = if found == UNHEARD {
            Found::Unheard
        } else {
            Found::Heard(Late::clamped(found))
        };
        Some(Reading {
            at: Sample(at),
            level: Both {
                microphone,
                strings,
            },
            late: Lateness { last, most, limit },
            lost: Lost { silent, forgotten },
            room: if room == 0 { Room::Apart } else { Room::Leaks },
            clicked: Clicked { times, found },
        })
    }
}

/// In the place of a message's first byte, which is 128 at least.
const LEAVES: u8 = 0;
const RESTS: u8 = 1;

impl Crosses for Told {
    const LEN: usize = 4;

    fn depart(&self, out: &mut [u8]) {
        out[0] = self.line.number();
        out[1..].copy_from_slice(&match self.what {
            What::Says(message) => message.bytes(),
            What::Leaves => [LEAVES; 3],
            What::Rests => [RESTS; 3],
        });
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        let &[line, ref said @ ..] = bytes else {
            return None;
        };
        let what = if said == [LEAVES; 3] {
            What::Leaves
        } else if said == [RESTS; 3] {
            What::Rests
        } else {
            let mut parser = Parser::default();
            let message: Message = said.iter().find_map(|&byte| parser.read(byte))?;
            What::Says(message)
        };
        Some(Self {
            line: Line::new(line)?,
            what,
        })
    }
}
