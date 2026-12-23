//! The audio clock's machines. [`Sound`] pops what crossed to it (a press, a microphone sample), applies a press by
//! [`State::press`] and tells the writer, then makes the sample from the state, the loop's samples and the clock. It
//! allocates nothing, takes no lock and hashes nothing; a loop that ends is copied into a spare box and sent to the
//! writer, which hashes it.

use std::marker::PhantomData;
use std::num::NonZeroUsize;

use clocked::{
    Full, Latest, Machine, Periodic, Prev, Queue, Read, Readout, Reset, Tick, Ticks, Write,
};
use scene::Time;

use crate::log::{Decision, Entry, Phase, Press, Sample, State, TAPE};

const SLEW: f32 = 0.001;
/// The meter's level falls by this factor each sample.
pub const DECAY: f32 = 0.9995;

/// The presses that may wait for the audio thread, the microphone's samples, the spare tapes, and the messages to the
/// writer.
pub const PRESSES: usize = 64;
pub const MIC: usize = 2048;
pub const SPARES: usize = 2;
pub const TOLD: usize = 64;

/// A tape of silence. Its samples are written, not mapped lazily, so that no page of it is first touched on the audio
/// thread.
#[must_use]
pub fn tape() -> Box<[f32]> {
    std::iter::repeat_n(0.0, TAPE).collect()
}

/// A gain that slews to its target, so a change does not click: a one-pole smoother, fed back through a delay.
pub struct Ramp<C> {
    now: Prev<f32>,
    clock: PhantomData<fn() -> C>,
}

impl<C> Ramp<C> {
    #[must_use]
    pub const fn unity() -> Self {
        Self {
            now: Prev::new(1.0),
            clock: PhantomData,
        }
    }
}

/// The smoother's step: from the last gain toward `to`.
#[must_use]
pub fn slew(now: f32, to: f32) -> f32 {
    now + SLEW * (to - now)
}

impl<C: Periodic> Machine for Ramp<C> {
    type Clock = C;
    type In<'t> = (f32, f32);
    type Out = f32;
    fn step(&mut self, _: Tick<C>, (x, to): (f32, f32)) -> f32 {
        self.now.feed(|now| {
            let now = slew(now, to);
            (x * now, now)
        })
    }
}

impl<C> Reset for Ramp<C> {
    fn reset(&mut self) {
        *self = Self::unity();
    }
}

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

impl<C: Periodic> Machine for Meter<C> {
    type Clock = C;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<C>, x: f32) -> f32 {
        self.peak = x.abs().max(self.peak * DECAY);
        x
    }
}

impl<C: Periodic> Readout for Meter<C> {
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

/// What the looper shows: the state, how loud it is, the sample it was read at, and what went wrong.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub state: State,
    pub level: f32,
    pub at: Sample,
    pub trouble: Trouble,
}

/// What the audio thread could not do, counted since the start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trouble {
    /// Samples the microphone had not delivered, heard as silence.
    pub silent: u32,
    /// Messages to the writer that did not fit, or loops sealed with no spare tape: decisions the log lacks.
    pub unlogged: u32,
}

/// The reading, and the time of the tick it was read at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub at: Time,
    pub reading: Reading,
}

impl Seen {
    pub const REST: Seen = Seen {
        at: Time::ZERO,
        reading: Reading {
            state: State::REST,
            level: 0.0,
            at: Sample(0),
            trouble: Trouble {
                silent: 0,
                unlogged: 0,
            },
        },
    };
}

/// A loop that ended, copied into a spare tape: the first `len` samples are the loop's.
pub struct Seal {
    pub at: Sample,
    pub len: NonZeroUsize,
    pub tape: Box<[f32]>,
}

/// What the audio thread tells the writer, in the order it happened.
pub enum Told {
    Decided(Entry),
    Sealed(Seal),
}

/// The sample of `phase` at `at`, from the loop's samples and the microphone: the microphone is heard through, and a
/// loop that sounds is heard with it.
#[must_use]
pub fn hear(phase: Phase, tape: &[f32], at: Sample, mic: f32) -> f32 {
    match phase {
        Phase::Empty | Phase::Stopped { .. } | Phase::Recording { .. } => mic,
        Phase::Playing { from, len } | Phase::Overdubbing { from, len } => {
            mic + tape[position(from, len, at)]
        }
    }
}

/// Where a loop that plays from `from` is at `at`.
// The remainder is below `len`.
#[allow(clippy::cast_possible_truncation)]
#[must_use]
pub fn position(from: Sample, len: NonZeroUsize, at: Sample) -> usize {
    (at.since(from) % len.get() as u64) as usize
}

/// What a recording or an overdub keeps of the microphone at `at`.
// A recording stops at `TAPE` samples, so its index is below `TAPE`.
#[allow(clippy::cast_possible_truncation)]
fn keep(phase: Phase, tape: &mut [f32], at: Sample, mic: f32) {
    match phase {
        Phase::Empty | Phase::Stopped { .. } | Phase::Playing { .. } => {}
        Phase::Recording { from } => tape[at.since(from) as usize] = mic,
        Phase::Overdubbing { from, len } => tape[position(from, len, at)] += mic,
    }
}

/// The loop that a press from `before` to `after` seals: the one whose recording or overdub it ends.
fn sealed(before: Phase, after: Phase) -> Option<NonZeroUsize> {
    match before {
        Phase::Recording { .. } | Phase::Overdubbing { .. } => after.len(),
        Phase::Empty | Phase::Stopped { .. } | Phase::Playing { .. } => None,
    }
}

/// The audio clock's root: the loop, its gain and its meter, and the ends of the buffers it crosses by.
pub struct Sound<C: Periodic> {
    state: State,
    tape: Box<[f32]>,
    gain: Ramp<C>,
    meter: Meter<C>,
    trouble: Trouble,
    presses: Read<C, Queue<Press, PRESSES>>,
    mic: Read<C, Queue<f32, MIC>>,
    spares: Read<C, Queue<Box<[f32]>, SPARES>>,
    told: Write<C, Queue<Told, TOLD>>,
    shown: Write<C, Latest<Seen>>,
}

/// The ends a [`Sound`] is made from.
pub struct Ends<C: Periodic> {
    pub presses: Read<C, Queue<Press, PRESSES>>,
    pub mic: Read<C, Queue<f32, MIC>>,
    pub spares: Read<C, Queue<Box<[f32]>, SPARES>>,
    pub told: Write<C, Queue<Told, TOLD>>,
    pub shown: Write<C, Latest<Seen>>,
}

impl<C: Periodic> Sound<C> {
    #[must_use]
    pub fn new(ends: Ends<C>) -> Self {
        Self {
            state: State::REST,
            tape: tape(),
            gain: Ramp::unity(),
            meter: Meter::new(),
            trouble: Trouble::default(),
            presses: ends.presses,
            mic: ends.mic,
            spares: ends.spares,
            told: ends.told,
            shown: ends.shown,
        }
    }

    #[must_use]
    pub fn state(&self) -> State {
        self.state
    }

    /// The loop's samples: the first `len` of the state's phase are its own.
    #[must_use]
    pub fn tape(&self) -> &[f32] {
        &self.tape
    }

    /// Applies `press` at `t`; if it changed the state, tells the writer, and sends the loop it sealed.
    fn decide(&mut self, t: Tick<C>, press: Press) {
        let at = Sample(t.n());
        let before = self.state;
        let after = before.press(at, press);
        if after == before {
            return;
        }
        self.state = after;
        self.tell(
            t,
            Told::Decided(Entry {
                at,
                decision: Decision::Press(press),
            }),
        );
        if let Some(len) = sealed(before.phase, after.phase) {
            self.seal(t, at, len);
        }
    }

    fn seal(&mut self, t: Tick<C>, at: Sample, len: NonZeroUsize) {
        if let Some(mut tape) = self.spares.pop(t) {
            tape[..len.get()].copy_from_slice(&self.tape[..len.get()]);
            self.tell(t, Told::Sealed(Seal { at, len, tape }));
        } else {
            self.trouble.unlogged += 1;
        }
    }

    fn tell(&mut self, t: Tick<C>, told: Told) {
        if let Err(Full(_)) = self.told.push(t, told) {
            self.trouble.unlogged += 1;
        }
    }

    fn reading(&self, t: Tick<C>) -> Seen {
        Seen {
            at: Time::of(t),
            reading: Reading {
                state: self.state,
                level: self.meter.reading(),
                at: Sample(t.n()),
                trouble: self.trouble,
            },
        }
    }
}

/// A tape that fills stops; then a press decides; then the sample is made from the state and the clock.
impl<C: Periodic> Machine for Sound<C> {
    type Clock = C;
    type In<'t> = ();
    type Out = f32;
    fn step(&mut self, t: Tick<C>, (): ()) -> f32 {
        let at = Sample(t.n());
        if let Phase::Recording { from } = self.state.phase
            && at.since(from) == TAPE as u64
        {
            self.decide(t, Press::Stop);
        }
        if let Some(press) = self.presses.pop(t) {
            self.decide(t, press);
        }
        let mic = self.mic.pop(t).unwrap_or_else(|| {
            self.trouble.silent += 1;
            0.0
        });
        let heard = hear(self.state.phase, &self.tape, at, mic);
        keep(self.state.phase, &mut self.tape, at, mic);
        let out = self.gain.step(t, (heard, self.state.gain));
        self.meter.step(t, out)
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
            let seen = self.reading(t);
            self.shown.put(t, seen);
        }
    }
}
