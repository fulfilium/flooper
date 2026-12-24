//! Struck strings, computed: a list of events in, two channels of samples out. `docs/strings.md` says what they mean.
//!
//! All strings of the 88 keys are one bank of modes that share a bridge. No key is a voice: a note is energy in strings
//! that are always there. The samples are a function of the events and the rate, the same bits on each machine.

// A partial, a sample and a joule go between the two float types, on purpose and at each step.
#![allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]

mod bank;
mod body;
mod contact;
mod event;
pub mod hard;
mod key;
mod math;
mod page;
mod scale;
#[cfg(test)]
mod tests;

use std::marker::PhantomData;

use clocked::{Clock, Machine, Prev, Readout, Reset, Runner, Tick};

pub use bank::Mode;
pub use event::{Bend, Event, Finger, Hammer, Key, Place, Share, Speed, Touch};
pub use page::Page;

use bank::{Bank, LOOK};
use body::Body;
use key::{Hand, Held, Level, Unison, Whole};

/// How many samples a second has: enough for the third partial of all but the highest keys, and no more than cards give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate(u32);

impl Rate {
    #[must_use]
    pub fn new(hertz: u32) -> Option<Self> {
        (32_000..=192_000).contains(&hertz).then_some(Self(hertz))
    }

    #[must_use]
    pub fn get(self) -> u32 {
        self.0
    }
}

/// A set of keys, by their places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Keys(u128);

impl Keys {
    const NONE: Self = Self(0);

    fn has(self, at: usize) -> bool {
        self.0 >> at & 1 == 1
    }

    fn add(&mut self, at: usize) {
        self.0 |= 1 << at;
    }

    fn remove(&mut self, at: usize) {
        self.0 &= !(1 << at);
    }

    /// In order.
    fn places(self) -> impl Iterator<Item = usize> {
        let mut left = self.0;
        std::iter::from_fn(move || {
            let first = left.trailing_zeros() as usize;
            left &= left.wrapping_sub(1);
            (first < Key::COUNT).then_some(first)
        })
    }
}

/// The board, which rings on when the strings have stopped.
#[derive(Clone, Copy, Debug)]
enum Board {
    Rests,
    /// The samples to its next look.
    Rings(u32),
}

/// The board is still when none of its modes is greater: a hundred decibels under a soft note.
const STILL: f32 = 1.0e-7;

/// The instrument, on the clock of the sound. Its input at a sample is what the hands do there, in order.
pub struct Strings<C> {
    second: f64,
    bank: Bank,
    keys: Vec<Unison>,
    /// The keys whose strings are computed. The others are silent.
    awake: Keys,
    hands: [Hand; Finger::COUNT],
    whole: Whole,
    /// What the strings did to the bridge at the last sample.
    force: Prev<f32>,
    board: Board,
    body: Body,
    clock: PhantomData<fn() -> C>,
}

/// What the instrument shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// The modes that each sample computes now.
    pub modes: usize,
    /// The energy in all strings, in joules.
    pub energy: f64,
}

impl<C> Strings<C> {
    #[must_use]
    pub fn new(rate: Rate) -> Self {
        let hertz = f64::from(rate.0);
        let mut bank = Bank::default();
        let keys = Key::all()
            .map(|key| Unison::new(key, &mut bank, hertz))
            .collect();
        Self {
            second: 1.0 / hertz,
            bank,
            keys,
            awake: Keys::NONE,
            hands: [Hand::REST; Finger::COUNT],
            whole: Whole::REST,
            force: Prev::new(0.0),
            board: Board::Rests,
            body: Body::new(hertz),
            clock: PhantomData,
        }
    }

    fn hear(&mut self, event: Event) {
        let whole = self.whole;
        match event {
            Event::Down {
                key,
                finger,
                hammer,
            } => {
                let hand = self.hands[finger.index()];
                let strings = &mut self.keys[key.index()];
                strings.down(finger, hand, whole);
                if let Hammer::Flies(speed) = hammer {
                    strings.strike(speed);
                }
            }
            Event::Up {
                key,
                finger,
                slowness,
            } => {
                let strings = &mut self.keys[key.index()];
                if strings.held() == Held::By(finger) {
                    strings.up(slowness, whole);
                }
            }
            Event::LetGo(finger) => {
                for strings in &mut self.keys {
                    if strings.held() == Held::By(finger) {
                        strings.up(Share::NONE, whole);
                    }
                }
            }
            Event::Bend { finger, by } => self.hand(finger, |hand| hand.bend = by),
            Event::Press { finger, depth } => self.hand(finger, |hand| hand.depth = depth),
            Event::Slide { finger, to } => self.hand(finger, |hand| hand.touch = to),
            Event::BendAll(bend) => self.all(Whole { bend, ..whole }),
            Event::Pedal(pedal) => self.all(Whole { pedal, ..whole }),
        }
        self.rouse();
    }

    fn hand(&mut self, finger: Finger, change: impl FnOnce(&mut Hand)) {
        let hand = &mut self.hands[finger.index()];
        change(hand);
        for strings in &mut self.keys {
            if strings.held() == Held::By(finger) {
                strings.hear(*hand, self.whole);
            }
        }
    }

    fn all(&mut self, whole: Whole) {
        self.whole = whole;
        self.keys.iter_mut().for_each(|strings| strings.lift(whole));
    }

    /// Wakes the strings that a hand feeds, and while anything sounds, those that answer.
    fn rouse(&mut self) {
        let sounds = self
            .keys
            .iter()
            .any(|strings| strings.level() == Level::Sounds);
        for (at, strings) in self.keys.iter_mut().enumerate() {
            if !self.awake.has(at) && (strings.fed() || sounds && strings.answers()) {
                strings.wake(at, &mut self.bank);
                self.awake.add(at);
            }
        }
        if sounds && matches!(self.board, Board::Rests) {
            self.board = Board::Rings(LOOK);
        }
    }
}

/// Whether strings that are quiet can be left out: damped ones at once, and those that answer when nothing sounds.
fn rests(keys: &[Unison], awake: Keys, at: usize) -> bool {
    !keys[at].answers()
        || awake
            .places()
            .all(|other| keys[other].level() == Level::Quiet)
}

impl<C: Clock> Machine for Strings<C> {
    type Clock = C;
    type In<'t> = &'t [Event];
    type Out = [f32; 2];

    fn step(&mut self, _: Tick<C>, events: &[Event]) -> [f32; 2] {
        for &event in events {
            self.hear(event);
        }
        let Board::Rings(left) = self.board else {
            return [0.0; 2];
        };
        let (force, lean) = self.force.feed(|before| {
            let (mut force, mut lean) = (0.0, 0.0);
            for at in self.awake.places() {
                let one = self.keys[at].step(&mut self.bank, before, self.second);
                if self.keys[at].looked(&mut self.bank) == Some(Level::Quiet)
                    && rests(&self.keys, self.awake, at)
                {
                    self.keys[at].sleep(&mut self.bank);
                    self.awake.remove(at);
                    continue;
                }
                force += one;
                lean += one * (at as f32 / 43.5 - 1.0);
            }
            ((force, lean), force)
        });
        self.board = match left - 1 {
            0 if self.body.trim() < STILL && self.awake == Keys::NONE => {
                self.body.silence();
                Board::Rests
            }
            0 => Board::Rings(LOOK),
            left => Board::Rings(left),
        };
        self.body.step(force, lean)
    }
}

impl<C: Clock> Readout for Strings<C> {
    type Reading = Reading;
    fn reading(&self) -> Reading {
        Reading {
            modes: self.awake.places().map(|at| self.keys[at].modes()).sum(),
            energy: self.bank.energy(),
        }
    }
}

impl<C> Reset for Strings<C> {
    fn reset(&mut self) {
        for strings in &mut self.keys {
            strings.reset(&mut self.bank);
        }
        self.awake = Keys::NONE;
        self.hands = [Hand::REST; Finger::COUNT];
        self.whole = Whole::REST;
        self.force.reset();
        self.board = Board::Rests;
        self.body.silence();
    }
}

/// A performance: what happens, and at which sample, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Performance(Vec<(usize, Event)>);

impl Performance {
    /// What happens at one sample happens in the order in which it is given.
    #[must_use]
    pub fn new(mut events: Vec<(usize, Event)>) -> Self {
        events.sort_by_key(|&(at, _)| at);
        Self(events)
    }

    #[must_use]
    pub fn events(&self) -> &[(usize, Event)] {
        &self.0
    }
}

/// A clock with no sound card, for a performance that is computed as fast as it goes.
pub struct Offline;
impl Clock for Offline {}

/// Steps a performance a block at a time.
pub struct Player<'p> {
    pub strings: Strings<Offline>,
    runner: Runner<Offline>,
    at: usize,
    left: &'p [(usize, Event)],
    events: Vec<Event>,
}

impl<'p> Player<'p> {
    #[must_use]
    pub fn new(rate: Rate, performance: &'p Performance) -> Self {
        Self {
            strings: Strings::new(rate),
            runner: Runner::new(Offline),
            at: 0,
            left: &performance.0,
            events: performance.0.iter().map(|&(_, event)| event).collect(),
        }
    }

    /// The next samples, as many as `out` holds.
    pub fn block(&mut self, out: &mut [[f32; 2]]) {
        for out in out {
            let here = self
                .left
                .iter()
                .take_while(|&&(at, _)| at == self.at)
                .count();
            let from = self.events.len() - self.left.len();
            *out = self
                .runner
                .step(&mut self.strings, &self.events[from..from + here]);
            self.left = &self.left[here..];
            self.at += 1;
        }
    }
}
