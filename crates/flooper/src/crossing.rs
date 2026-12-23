//! What crosses between a page and its audio thread, as bytes: a decision one way, a reading the other.

use port::Crosses;

use crate::log::{Press, Pressed, Sample};
use crate::sound::{Lost, Reading};

/// The sample, and the press as its number.
type Decided = (u64, u8);

impl Crosses for Pressed {
    const LEN: usize = Decided::LEN;

    fn depart(&self, out: &mut [u8]) {
        let press: u8 = match self.press {
            Press::Record => 0,
            Press::Stop => 1,
            Press::Overdub => 2,
            Press::Play => 3,
        };
        (self.at.0, press).depart(out);
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        let (at, press) = Decided::arrive(bytes)?;
        let press = match press {
            0 => Press::Record,
            1 => Press::Stop,
            2 => Press::Overdub,
            3 => Press::Play,
            _ => return None,
        };
        let at = Sample(at);
        Some(Pressed { at, press })
    }
}

/// The sample and the level, how late the last decision was, and what was lost: silent, then forgotten.
type Read = ((u64, f32), (u64, (u64, u64)));

impl Crosses for Reading {
    const LEN: usize = Read::LEN;

    fn depart(&self, out: &mut [u8]) {
        let Reading {
            at,
            level,
            late,
            lost: Lost { silent, forgotten },
        } = *self;
        ((at.0, level), (late, (silent, forgotten))).depart(out);
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        let ((at, level), (late, (silent, forgotten))) = Read::arrive(bytes)?;
        Some(Reading {
            at: Sample(at),
            level,
            late,
            lost: Lost { silent, forgotten },
        })
    }
}
