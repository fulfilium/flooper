//! How late this device is, measured: five clicks go out, and the shift at which the microphone matches them is
//! [`Late`]. The clicks change their sign, and what the microphone gives after each is added up with that sign, so what
//! is no click cancels.

use std::marker::PhantomData;

use clocked::wiring::Answers;
use clocked::{Clock, Delay, Machine, Tick, Wiring};

use crate::log::Late;
use crate::sound::{Clicked, Order, Reading};

/// The longest shift that is looked for.
const WINDOW: usize = Late::MOST as usize;

/// From one click to the next: the window, and a rest in which the room falls silent.
const APART: usize = WINDOW + 4_000;

/// The sign of each click.
const SIGNS: [f32; 5] = [1.0, 1.0, -1.0, 1.0, -1.0];

/// Half of a click, in samples: up for this long, then down.
const HALF: usize = 24;

/// How loud a click is.
const LOUD: f32 = 0.7;

/// How many times a match has to stand out over the root mean square of all of them.
const CLEAR: f32 = 8.0;

/// What the clicks found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// The microphone gave nothing that is like the clicks.
    Unheard,
    Heard(Late),
}

/// The best match so far, and the sum of the squares of all.
#[derive(Clone, Copy)]
struct Best {
    score: f32,
    shift: usize,
    squares: f32,
}

const NONE: Best = Best {
    score: 0.0,
    shift: 0,
    squares: 0.0,
};

/// The measurement, on the audio clock. It hears the orders and the microphone, and gives the clicks. [`Order::Click`] starts it, and it
/// ends by itself.
pub struct Clicks<C> {
    /// The samples since it was started.
    at: Option<usize>,
    /// What the microphone gave at each shift from a click, added up.
    heard: Box<[f32]>,
    best: Best,
    clicked: Clicked,
    clock: PhantomData<fn() -> C>,
}

impl<C> Clicks<C> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            at: None,
            heard: std::iter::repeat_n(0.0, WINDOW + 2 * HALF).collect(),
            best: NONE,
            clicked: Reading::REST.clicked,
            clock: PhantomData,
        }
    }

    /// How often the clicks were played to their end, and what they found.
    #[must_use]
    pub fn clicked(&self) -> Clicked {
        self.clicked
    }

    fn start(&mut self) {
        self.at = Some(0);
        self.best = NONE;
    }

    /// The match of the click with what was heard from `shift` on.
    fn score(&self, shift: usize) -> f32 {
        let (up, down) = self.heard[shift..shift + 2 * HALF].split_at(HALF);
        (up.iter().sum::<f32>() - down.iter().sum::<f32>()).abs()
    }

    // A window is far below 2^24 samples.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn found(&self) -> Found {
        let usual = (self.best.squares / WINDOW as f32).sqrt();
        if self.best.score > CLEAR * usual {
            Found::Heard(Late::clamped(self.best.shift as u32))
        } else {
            Found::Unheard
        }
    }
}

impl<C> Default for Clicks<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: Clock> Machine for Clicks<C> {
    type Clock = C;
    type In<'t> = (&'t [Order], f32);
    type Out = f32;
    fn step(&mut self, _: Tick<C>, (orders, mic): (&[Order], f32)) -> f32 {
        for order in orders {
            match order {
                Order::Click => self.start(),
                Order::Decided(_) | Order::Plays(_) => {}
            }
        }
        let Some(at) = self.at else {
            return 0.0;
        };
        let (click, shift) = (at / APART, at % APART);
        let Some(sign) = SIGNS.get(click) else {
            self.at = None;
            self.clicked = Clicked {
                times: self.clicked.times + 1,
                found: self.found(),
            };
            return 0.0;
        };
        self.at = Some(at + 1);
        if let Some(heard) = self.heard.get_mut(shift) {
            *heard = if click == 0 { 0.0 } else { *heard } + sign * mic;
            // In the last window each sum is whole as soon as it is written, so its matches are looked at one by one.
            if click == SIGNS.len() - 1
                && let Some(shift) = (shift + 1).checked_sub(2 * HALF)
            {
                let score = self.score(shift);
                self.best.squares += score * score;
                if score > self.best.score {
                    (self.best.score, self.best.shift) = (score, shift);
                }
            }
        }
        match shift / HALF {
            0 => sign * LOUD,
            1 => -sign * LOUD,
            _ => 0.0,
        }
    }

    /// What the microphone gives is measured, and does not change the clicks.
    fn wiring(&self) -> Wiring {
        Wiring::part::<Self>(Answers::Each(vec![Delay::After(0), Delay::Never]))
    }
}
