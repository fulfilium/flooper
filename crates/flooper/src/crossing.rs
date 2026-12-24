//! What crosses between a page and its audio thread, as bytes: an order one way, a reading the other.

use std::num::NonZeroUsize;

use clocked::Crosses;

use crate::clicks::Found;
use crate::leak::Room;
use crate::log::{Last, Late, Loop, Press, Pressed, Sample, TAPE};
use crate::sound::{Clicked, Lost, Order, Reading};

/// The sample, the press as its number or one more for the clicks, and the lateness.
type Told = ((u64, u8), u32);

/// The number of [`Order::Click`].
#[allow(clippy::cast_possible_truncation)]
const CLICK: u8 = Press::ALL.len() as u8;

impl Crosses for Order {
    const LEN: usize = Told::LEN;

    fn depart(&self, out: &mut [u8]) {
        let told: Told = match *self {
            Order::Click => ((0, CLICK), 0),
            Order::Decided(Pressed { at, press, late }) => ((at.0, press as u8), late.samples()),
        };
        told.depart(out);
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        let ((at, number), late) = Told::arrive(bytes)?;
        if number == CLICK {
            return Some(Order::Click);
        }
        let press = *Press::ALL.get(usize::from(number))?;
        Some(Order::Decided(Pressed {
            at: Sample(at),
            press,
            late: Late::clamped(late),
        }))
    }
}

impl Last {
    const ALL: [Last; 3] = [Last::First, Last::Layer, Last::Undone];
}

/// The length, what the last recording is, and how late that is.
type Lies = (u32, (u8, u32));

impl Crosses for Loop {
    const LEN: usize = Lies::LEN;

    // A tape has far fewer samples than a `u32` counts.
    #[allow(clippy::cast_possible_truncation)]
    fn depart(&self, out: &mut [u8]) {
        let Loop { len, last, late } = *self;
        (len.get() as u32, (last as u8, late.samples())).depart(out);
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        let (len, (last, late)) = Lies::arrive(bytes)?;
        Some(Loop {
            len: NonZeroUsize::new(len as usize).filter(|len| len.get() <= TAPE)?,
            last: *Last::ALL.get(usize::from(last))?,
            late: Late::clamped(late),
        })
    }
}

/// The sample and the level; how late the last decision was, and what was lost: silent, then forgotten; whether the
/// microphone hears the loop, how often the clicks were played, and what they found.
type Read = (((u64, f32), (u64, (u64, u64))), (u8, (u32, u32)));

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
        (((at.0, level), (late, lost)), (room as u8, (times, found))).depart(out);
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        let (((at, level), (late, (silent, forgotten))), (room, (times, found))) =
            Read::arrive(bytes)?;
        let found = if found == UNHEARD {
            Found::Unheard
        } else {
            Found::Heard(Late::clamped(found))
        };
        Some(Reading {
            at: Sample(at),
            level,
            late,
            lost: Lost { silent, forgotten },
            room: if room == 0 { Room::Apart } else { Room::Leaks },
            clicked: Clicked { times, found },
        })
    }
}
