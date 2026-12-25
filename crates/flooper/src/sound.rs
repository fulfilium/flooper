//! The audio clock's machines. [`Sound`] follows the decisions: each is taken as of its own sample, whenever it arrives.
//! One that comes early waits; for one that comes late, what was written since its sample is taken back, bit for bit, and
//! written again as the decision says. It allocates nothing and takes no lock.

use std::marker::PhantomData;
use std::num::NonZeroUsize;

use clocked::{Clock, Latest, Machine, Pipe, Queue, Read, Readout, Reset, Tick, Ticks, Write};
use strings::{Rate, Strings};

use crate::clicks::{Clicks, Found};
use crate::keyboard::{Played, Sent, WAITING};
use crate::leak::{Leak, Room};
use crate::log::{Both, Instrument, Loop, Phase, Pressed, Sample, TAPE};
use crate::loud::{Loud, VOLUME};
use crate::tape::{Layer, RAMP, Tape, float, part};

/// The meter's level falls by this factor each sample.
pub const DECAY: f32 = 0.9995;

/// What the audio thread is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Decided(Pressed),
    /// From now on the person plays this, and the hands on the keyboards are heard with the strings alone.
    Plays(Instrument),
    /// Play the clicks, and say how late they come back.
    Click,
}

/// The orders that may wait for the audio thread, and the microphone's samples.
pub const PRESSES: usize = 64;
pub const MIC: usize = 2048;

/// A peak meter: it hears a sample and passes it on; its level, the loudest recent sample falling away, is a reading.
pub struct Meter<C> {
    peak: f32,
    clock: PhantomData<fn() -> C>,
}

impl<C> Meter<C> {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            peak: 0.0,
            clock: PhantomData,
        }
    }
}

impl<C> Default for Meter<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: Clock> Machine for Meter<C> {
    type Clock = C;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<C>, x: f32) -> f32 {
        // It ends at a true zero. Without the least number taken off, it would stay at one that is far smaller, and slow to compute with.
        self.peak = x.abs().max(self.peak * DECAY - f32::MIN_POSITIVE);
        x
    }
}

impl<C: Clock> Readout for Meter<C> {
    type Reading = f32;
    fn reading(&self) -> f32 {
        self.peak
    }
}

impl<C> Reset for Meter<C> {
    fn reset(&mut self) {
        self.peak = 0.0;
    }
}

/// What the looper shows of itself: the sample it was read at, and how it goes. Where the loop is, the log says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub at: Sample,
    /// How loud the microphone is, and how loud the strings are.
    pub level: Both<f32>,
    /// How many samples after its own the last decision took effect.
    pub late: u64,
    pub lost: Lost,
    pub room: Room,
    pub clicked: Clicked,
}

/// How often the clicks were played to their end, and what they found the last time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clicked {
    pub times: u32,
    pub found: Found,
}

/// The samples that the audio thread could not keep, counted since the start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lost {
    /// Not delivered by the microphone, and heard as silence.
    pub silent: u64,
    /// Between a decision and the earliest sample that [`PAST`] still had when it arrived.
    pub forgotten: u64,
}

impl Reading {
    pub const REST: Reading = Reading {
        at: Sample(0),
        level: Both {
            microphone: 0.0,
            strings: 0.0,
        },
        late: 0,
        lost: Lost {
            silent: 0,
            forgotten: 0,
        },
        room: Room::Apart,
        clicked: Clicked {
            times: 0,
            found: Found::Unheard,
        },
    };

    /// Whether the audio thread was told of a decision too late to keep all of the microphone, since the reading `before`.
    #[must_use]
    pub fn fell_behind(self, before: Reading) -> bool {
        self.lost.forgotten > before.lost.forgotten
    }
}

/// Where a loop that plays from `from` is at `at`.
// The remainder is below `len`.
#[allow(clippy::cast_possible_truncation)]
#[must_use]
pub fn position(from: Sample, len: NonZeroUsize, at: Sample) -> usize {
    (at.since(from) % len.get() as u64) as usize
}

/// How far round the loop that place is, from 0 to 1.
// A loop is far below 2^52 samples.
#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn turned(from: Sample, len: NonZeroUsize, at: Sample) -> f64 {
    position(from, len, at) as f64 / len.get() as f64
}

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

/// The audio clock's root: the loop, the strings, the meters, and the ends of the buffers it crosses by.
pub struct Sound<C: Clock> {
    phase: Phase,
    tape: Tape,
    gate: Gate,
    plays: Instrument,
    strings: Pipe<Played<C>, Loud<C>>,
    meters: Both<Meter<C>>,
    clicks: Clicks<C>,
    clicked: Clicked,
    leak: Leak<C>,
    late: u64,
    lost: Lost,
    presses: Read<C, Queue<Order, PRESSES>>,
    mic: Read<C, Queue<f32, MIC>>,
    shown: Write<C, Latest<Reading>>,
}

/// The ends a [`Sound`] is made from.
pub struct Ends<C: Clock> {
    pub presses: Read<C, Queue<Order, PRESSES>>,
    pub mic: Read<C, Queue<f32, MIC>>,
    /// What the keyboards say.
    pub told: Read<C, Queue<Sent, WAITING>>,
    pub shown: Write<C, Latest<Reading>>,
}

impl<C: Clock> Sound<C> {
    #[must_use]
    pub fn new(rate: Rate, ends: Ends<C>) -> Self {
        Self {
            phase: Phase::REST,
            tape: Tape::default(),
            gate: Gate::SHUT,
            plays: Instrument::Microphone,
            strings: Pipe(
                Played::new(Strings::new(rate), ends.told),
                Loud::new(rate, VOLUME),
            ),
            meters: Both::default(),
            clicks: Clicks::new(),
            clicked: Reading::REST.clicked,
            leak: Leak::new(),
            late: 0,
            lost: Lost::default(),
            presses: ends.presses,
            mic: ends.mic,
            shown: ends.shown,
        }
    }

    /// Where the loop is at `now`, by the decisions that have arrived.
    #[must_use]
    pub fn phase(&self, now: Sample) -> Phase {
        self.phase.by(now)
    }

    /// The samples of `looped`, as it lies on the tape.
    #[must_use]
    pub fn samples(&self, looped: Loop) -> Vec<f32> {
        (0..looped.len.get())
            .map(|place| float(self.tape.read(looped, place)))
            .collect()
    }

    #[must_use]
    pub fn tape(&self) -> &Tape {
        &self.tape
    }

    pub fn tape_mut(&mut self) -> &mut Tape {
        &mut self.tape
    }

    /// Stands on `looped`, stopped, whose pieces were laid on the tape of a looper that has recorded nothing.
    pub fn reopen(&mut self, looped: Loop) {
        self.phase = Phase::Stopped(looped);
    }

    /// Takes every order whose sample is not after `now`.
    fn follow(&mut self, t: Tick<C>, now: Sample) {
        let due = |order: &Order| match order {
            Order::Plays(_) | Order::Click => true,
            Order::Decided(pressed) => pressed.at <= now,
        };
        while let Some(order) = self.presses.pop_if(t, due) {
            match order {
                Order::Plays(plays) => self.plays = plays,
                Order::Click => self.clicks.start(),
                Order::Decided(pressed) => self.turn(pressed, now),
            }
        }
    }

    fn turn(&mut self, pressed: Pressed, now: Sample) {
        let at = pressed.at;
        let (before, after) = (self.phase.by(at), self.phase.press(pressed));
        self.gate.fade(&self.tape, now);
        if let (Phase::Recording { .. } | Phase::Overdubbing { .. }, Some(looped)) =
            (before, after.looped())
        {
            self.lost.forgotten += self.tape.end(at, looped.len, now);
        }
        self.lost.forgotten += match after {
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
            Phase::Empty(_) | Phase::Stopped(_) | Phase::Playing { .. } => 0,
        };
        self.phase = after;
        self.gate.sounds = after.by(now).sounds();
        self.late = now.since(at);
    }

    fn reading(&self, t: Tick<C>) -> Reading {
        Reading {
            at: Sample(t.n()),
            level: Both {
                microphone: self.meters.microphone.reading(),
                strings: self.meters.strings.reading(),
            },
            late: self.late,
            lost: self.lost,
            room: self.leak.room(),
            clicked: self.clicked,
        }
    }
}

/// The decisions that are due; then what sounds; then what is kept, so that a layer is not heard as it is played.
impl<C: Clock> Machine for Sound<C> {
    type Clock = C;
    type In<'t> = ();
    type Out = f32;
    fn step(&mut self, t: Tick<C>, (): ()) -> f32 {
        let at = Sample(t.n());
        self.follow(t, at);
        let mic = self.mic.pop(t).unwrap_or_else(|| {
            self.lost.silent += 1;
            0.0
        });
        // The tape has one ear.
        let [left, right] = self.strings.step(t, self.plays);
        let strings = f32::midpoint(left, right);
        self.meters.microphone.step(t, mic);
        self.meters.strings.step(t, strings);
        let sounds = self.phase.by(at).sounds();
        if self.gate.sounds != sounds {
            self.gate.fade(&self.tape, at);
            self.gate.sounds = sounds;
        }
        let loop_ = self.gate.hear(&self.tape, at);
        let heard = Both {
            microphone: mic,
            strings,
        };
        self.tape.write(at, heard);
        self.leak.step(t, (loop_, mic));
        let (click, found) = self.clicks.step(t, mic);
        if let Some(found) = found {
            let times = self.clicked.times + 1;
            self.clicked = Clicked { times, found };
        }
        loop_ + strings + click
    }

    /// The block's ticks, then the reading out once, at its last tick.
    fn run<'t>(&mut self, ticks: Ticks<C>, input: &[()], output: &mut [f32])
    where
        Self::In<'t>: Copy,
    {
        let mut last = None;
        for (t, (), out) in ticks.each(input, output) {
            *out = self.step(t, ());
            last = Some(t);
        }
        if let Some(t) = last {
            let reading = self.reading(t);
            self.shown.put(t, reading);
        }
    }
}
