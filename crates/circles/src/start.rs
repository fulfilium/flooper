//! What the page can begin with, so that nobody has to record thirty circles to see them. Each is a log of presses on
//! samples before the clock began, and the same fold reads it.

use std::num::NonZeroU32;

use crate::length::{Cycle, LONGEST, Length};
use crate::set::{Circles, Deed, Loudness, Nth, Press, Pressed};
use crate::{RATE, Sample};

/// The samples of tape that there are for all circles: twenty minutes.
const ROOM: Sample = 20 * LONGEST;

/// The cycle of what was recorded before: four beats at 120 to the minute.
const TURN: Sample = 2 * RATE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Nothing,
    Two,
    Five,
    Twelve,
    Thirty,
    /// Five circles, and little room for more.
    AlmostFull,
}

impl Start {
    /// Each at its own number, which is how the page names one to the audio thread.
    pub const ALL: [Start; 6] = [
        Start::Nothing,
        Start::Two,
        Start::Five,
        Start::Twelve,
        Start::Thirty,
        Start::AlmostFull,
    ];

    fn circles(self) -> u8 {
        match self {
            Start::Nothing => 0,
            Start::Two => 2,
            Start::Five | Start::AlmostFull => 5,
            Start::Twelve => 12,
            Start::Thirty => 30,
        }
    }

    /// The lengths, over and over.
    fn length(n: u8) -> Length {
        const TWO: Length = Length::Turns(NonZeroU32::new(2).unwrap());
        const FOUR: Length = Length::Turns(NonZeroU32::new(4).unwrap());
        match n % 8 {
            1 | 7 => TWO,
            2 => FOUR,
            4 => Length::Half,
            5 => Length::Quarter,
            6 => Length::Third,
            _ => Length::TURN,
        }
    }

    #[must_use]
    pub fn circles_then(self) -> Circles {
        let mut circles = Circles::new(ROOM);
        let mut at = -40 * LONGEST;
        let mut press = |at, press| circles.press(Pressed { at, press });
        for n in 0..self.circles() {
            let len = Self::length(n).samples(Cycle::nearest(TURN));
            press(at, Press::New);
            press(at + len, Press::Finish);
            // The next one begins at a turn.
            at += (len + TURN - 1) / TURN * TURN;
        }
        // A layer on the first. Of many circles most are off, and not all are as loud.
        if self.circles() > 2 {
            press(at, Press::One(Nth(0), Deed::Layer));
            press(at + TURN, Press::Finish);
        }
        at += TURN;
        press(at, Press::Stop);
        for n in 0..self.circles() {
            if n >= 4 && n % 5 != 0 {
                press(at, Press::One(Nth(n), Deed::Switch));
            }
            if let (1, Some(loudness)) = (n % 3, Loudness::new(6 + n % 7)) {
                press(at, Press::One(Nth(n), Deed::Loudness(loudness)));
            }
        }
        if self == Start::AlmostFull {
            // One more turn, and then not a quarter of one.
            circles.room = ROOM - circles.left() + TURN + TURN / 8;
        }
        circles
    }
}
