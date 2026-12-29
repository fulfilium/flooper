//! The loop as one part of the sound: where it is, its tapes, and what a person hears of it. It follows the decisions: each is
//! taken as of its own sample, whenever it arrives. For one that comes late, what was written since its sample is taken back, bit
//! for bit, and written again as the decision says. That needs what the part heard since then, and nothing of any other part.

use std::marker::PhantomData;

use clocked::wiring::Answers;
use clocked::{Circuit, Clock, Delay, Tick, Wiring};

use crate::log::{Both, Loop, Phase, Pressed, Sample, Source, TAPE};
use crate::sound::{Lateness, Order, position};
use crate::tape::{Layer, RAMP, Tape, float, hull, part};

/// What a person hears: the loop while it sounds. Each change of it is a fade over [`RAMP`] samples from what would have
/// sounded, since a loop that starts, stops or loses a layer in its middle clicks.
struct Gate {
    /// The loop that sounds, and the sample from which it plays.
    sounds: Option<(Sample, Loop)>,
    /// What would have sounded without the last change.
    old: [i32; RAMP as usize],
    /// The steps of the fade that are made.
    made: u16,
}

impl Gate {
    const SHUT: Gate = Gate {
        sounds: None,
        old: [0; RAMP as usize],
        made: RAMP,
    };

    /// What sounds at `at`, when `made` steps of the fade are made.
    fn at(&self, tape: &Tape, at: Sample, made: u16) -> i32 {
        let new = self.sounds.map_or(0, |(from, looped)| {
            tape.read(looped, position(from, looped.len, at))
        });
        match self.old.get(usize::from(made)) {
            Some(old) => old.wrapping_add(part(new.wrapping_sub(*old), made + 1)),
            None => new,
        }
    }

    /// Begins a fade at `now`, before what sounds changes.
    // `cold` keeps what is rare out of the code of each sample, which is 4% slower with it.
    #[cold]
    fn fade(&mut self, tape: &Tape, now: Sample) {
        let mut old = [0; RAMP as usize];
        for (step, old) in (0..RAMP).zip(&mut old) {
            *old = self.at(tape, Sample(now.0 + u64::from(step)), self.made + step);
        }
        (self.old, self.made) = (old, 0);
    }

    fn hear(&mut self, tape: &Tape, at: Sample) -> f32 {
        let heard = self.at(tape, at, self.made);
        self.made = (self.made + 1).min(RAMP);
        float(heard)
    }
}

/// The loop. It hears the orders that are due, the microphone and the strings, and gives what sounds of it. What it hears is
/// written after what sounds is read, so that a layer is not heard as it is played.
pub struct Looped<C> {
    phase: Phase,
    tape: Tape,
    gate: Gate,
    late: Lateness,
    forgotten: u64,
    clock: PhantomData<fn() -> C>,
}

impl<C> Default for Looped<C> {
    fn default() -> Self {
        Self {
            phase: Phase::REST,
            tape: Tape::default(),
            gate: Gate::SHUT,
            late: Lateness::NONE,
            forgotten: 0,
            clock: PhantomData,
        }
    }
}

impl<C> Looped<C> {
    /// Where the loop is at `now`, by the decisions that have arrived.
    #[must_use]
    pub fn phase(&self, now: Sample) -> Phase {
        self.phase.by(now)
    }

    #[must_use]
    pub fn tape(&self) -> &Tape {
        &self.tape
    }

    pub fn tape_mut(&mut self) -> &mut Tape {
        &mut self.tape
    }

    /// How late the decisions have taken effect.
    #[must_use]
    pub fn late(&self) -> Lateness {
        self.late
    }

    /// What decisions came too late for, counted since the start: for each, the samples from the first to the last that
    /// it would have changed and could not.
    #[must_use]
    pub fn forgotten(&self) -> u64 {
        self.forgotten
    }

    /// Stands on `looped`, stopped, whose pieces were laid on the tape of a looper that has recorded nothing.
    pub fn reopen(&mut self, looped: Loop) {
        self.phase = Phase::Stopped(looped);
    }

    #[cold]
    fn turn(&mut self, pressed: Pressed, now: Sample) {
        let at = pressed.at;
        let (before, after) = (self.phase.by(at), self.phase.press(pressed));
        self.gate.fade(&self.tape, now);
        let ended = match (before, after.looped()) {
            (Phase::Recording { .. } | Phase::Overdubbing { .. }, Some(looped)) => {
                self.tape.end(at, looped.len, now)
            }
            (Phase::Recording { .. } | Phase::Overdubbing { .. }, None)
            | (Phase::Empty(_) | Phase::Stopped(_) | Phase::Playing { .. }, _) => 0..0,
        };
        let begun = match after {
            Phase::Recording { from, source } => {
                let layer = Layer {
                    from,
                    len: Phase::FULL,
                    since: from,
                    until: Some(Sample(from.0 + TAPE as u64)),
                    source,
                };
                self.tape.begin(layer, None, now)
            }
            Phase::Overdubbing {
                from,
                len,
                since,
                source,
            } => {
                let layer = Layer {
                    from,
                    len,
                    since,
                    until: None,
                    source,
                };
                let onto = before.ended(at).map(|(_, looped)| looped);
                self.tape.begin(layer, onto, now)
            }
            Phase::Empty(_) | Phase::Stopped(_) | Phase::Playing { .. } => 0..0,
        };
        // One range for one decision, so that no sample is counted twice.
        let lost = hull(ended, begun);
        self.forgotten += lost.end.saturating_sub(lost.start);
        self.phase = after;
        self.gate.sounds = after.by(now).sounds();
        self.late = self.late.then(now.since(at));
    }

    /// How long what comes in is on its way to what sounds, by the decisions that have arrived: a turn, less what it came in
    /// late by. What is not recorded never sounds. This leaves out both ends of a recording, where a late microphone is still
    /// to come in.
    fn turns(&self) -> Both<Delay> {
        let (len, source) = match (self.phase, self.gate.sounds) {
            (Phase::Recording { source, .. }, None) => (Phase::FULL, source),
            (Phase::Overdubbing { len, source, .. }, _) => (len, source),
            // A recording that sounds has filled the tape.
            (Phase::Recording { .. }, Some(_))
            | (Phase::Empty(_) | Phase::Stopped(_) | Phase::Playing { .. }, _) => {
                return Both {
                    microphone: Delay::Never,
                    strings: Delay::Never,
                };
            }
        };
        let late = source.late().samples() as usize % len;
        let turn = Delay::After((len.get() - late) as u64);
        match source {
            Source::Microphone(_) => Both {
                microphone: turn,
                strings: Delay::Never,
            },
            Source::Strings => Both {
                microphone: Delay::Never,
                strings: turn,
            },
        }
    }
}

impl<C: Clock> Circuit for Looped<C> {
    type Clock = C;
    type In<'t> = (&'t [Order], f32, f32);
    type Out = f32;
    #[inline]
    fn step(&mut self, t: Tick<C>, (orders, microphone, strings): Self::In<'_>) -> f32 {
        let at = Sample(t.n());
        for order in orders {
            match *order {
                Order::Decided(pressed) => self.turn(pressed, at),
                Order::Plays(_) | Order::Click => {}
            }
        }
        let sounds = self.phase.by(at).sounds();
        if self.gate.sounds != sounds {
            self.gate.fade(&self.tape, at);
            self.gate.sounds = sounds;
        }
        let looped = self.gate.hear(&self.tape, at);
        let heard = Both {
            microphone,
            strings,
        };
        self.tape.write(at, heard);
        looped
    }

    fn wiring(&self) -> Wiring {
        let Both {
            microphone,
            strings,
        } = self.turns();
        Wiring::part::<Self>(Answers::Each(vec![Delay::After(0), microphone, strings]))
    }
}
