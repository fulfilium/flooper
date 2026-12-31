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
mod places;
mod scale;
#[cfg(test)]
mod tests;
pub mod written;

use clocked::{Circuit, Clock, Prev, Readout, Reset, Runner, Tick, Timed};

pub use bank::Mode;
pub use event::{Bend, Event, Finger, Hammer, Key, Place, Share, Speed};
pub use page::Page;

use bank::{Bank, LOOK};
use body::Body;
use key::{Hands, Level, Unison};
use places::Places;

/// How many samples a second has: any number at which a card or a headset is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate(u32);

impl Rate {
    #[must_use]
    pub const fn new(hertz: u32) -> Option<Self> {
        if 8_000 <= hertz && hertz <= 768_000 {
            Some(Self(hertz))
        } else {
            None
        }
    }

    #[must_use]
    pub fn get(self) -> u32 {
        self.0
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
    bank: Bank<C>,
    keys: Vec<Unison>,
    /// The keys whose strings are computed. The others are silent.
    awake: Places,
    hands: Hands,
    /// What the strings did to the bridge at the last sample.
    force: Prev<f32>,
    board: Board,
    body: Body<C>,
}

/// What the instrument shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// The modes that each sample computes now.
    pub modes: usize,
    /// The energy in all strings, in joules.
    pub energy: f64,
}

impl<C: Clock> Strings<C> {
    #[must_use]
    pub fn new(rate: Rate) -> Self {
        let hertz = f64::from(rate.0);
        let mut bank = Bank::new();
        let keys = Key::all()
            .map(|key| Unison::new(key, &mut bank, hertz))
            .collect();
        Self {
            second: 1.0 / hertz,
            bank,
            keys,
            awake: Places::NONE,
            hands: Hands::REST,
            force: Prev::new(0.0),
            board: Board::Rests,
            body: Body::new(hertz),
        }
    }

    fn hear(&mut self, event: Event) {
        if let Some((at, speed)) = self.hands.hear(event, &mut self.keys) {
            self.keys[at].strike(speed);
        }
        self.rouse();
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
fn rests(keys: &[Unison], awake: Places, at: usize) -> bool {
    !keys[at].answers()
        || awake
            .places()
            .all(|other| keys[other].level() == Level::Quiet)
}

impl<C: Clock> Circuit for Strings<C> {
    type Clock = C;
    type In<'t> = &'t [Event];
    type Out = [f32; 2];

    fn step(&mut self, tick: Tick<C>, events: &[Event]) -> [f32; 2] {
        for &event in events {
            self.hear(event);
        }
        let Board::Rings(left) = self.board else {
            return [0.0; 2];
        };
        let (force, lean) = self.force.feed(|before| {
            let (mut force, mut lean) = (0.0, 0.0);
            for at in self.awake.places() {
                let one = self.keys[at].step(tick, &mut self.bank, before, self.second);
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
            0 if self.body.trim() < STILL && self.awake == Places::NONE => {
                self.body.silence();
                Board::Rests
            }
            0 => Board::Rings(LOOK),
            left => Board::Rings(left),
        };
        self.body.step(tick, force, lean)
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

impl<C: Clock> Reset for Strings<C> {
    fn reset(&mut self) {
        for strings in &mut self.keys {
            strings.reset(&mut self.bank);
        }
        self.awake = Places::NONE;
        self.hands = Hands::REST;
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
pub struct Player {
    pub strings: Strings<Offline>,
    runner: Runner<Offline>,
    events: Timed<Event>,
}

impl Player {
    #[must_use]
    pub fn new(rate: Rate, performance: &Performance) -> Self {
        let events = performance.0.iter();
        Self {
            strings: Strings::new(rate),
            runner: Runner::new(Offline),
            events: events.map(|&(at, event)| (at as u64, event)).collect(),
        }
    }

    /// The next samples, as many as `out` holds.
    pub fn block(&mut self, out: &mut [[f32; 2]]) {
        self.runner.run_timed(&mut self.strings, &self.events, out);
    }
}
