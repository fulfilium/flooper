//! The audio clock's machines. [`Sound`] follows the decisions: each is taken as of its own sample, whenever it arrives.
//! One that comes early waits; for one that comes late, the tape goes back to its sample, bit for bit, and what was
//! heard since is written again as the decision says. It allocates nothing and takes no lock.

use std::marker::PhantomData;

use clocked::{Clock, Latest, Machine, Queue, Read, Readout, Reset, Tick, Ticks, Write};

use crate::log::{Phase, Pressed, Sample, TAPE};

/// The meter's level falls by this factor each sample.
pub const DECAY: f32 = 0.9995;

/// The presses that may wait for the audio thread, and the microphone's samples.
pub const PRESSES: usize = 64;
pub const MIC: usize = 2048;

/// The samples behind the clock that a late decision can still change.
pub const PAST: usize = 48_000;

/// Memory of `len` zeros. They are written, not mapped lazily, so that no page of it is first touched on the audio
/// thread.
fn silence<T: Copy>(zero: T, len: usize) -> Box<[T]> {
    std::iter::repeat_n(zero, len).collect()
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

impl<C: Clock> Machine for Meter<C> {
    type Clock = C;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<C>, x: f32) -> f32 {
        self.peak = x.abs().max(self.peak * DECAY);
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
    /// How loud the microphone is.
    pub level: f32,
    /// How many samples after its own the last decision took effect.
    pub late: u64,
    pub lost: Lost,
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
        level: 0.0,
        late: 0,
        lost: Lost {
            silent: 0,
            forgotten: 0,
        },
    };
}

/// Where a loop that plays from `from` is at `at`.
// The remainder is below `len`.
#[allow(clippy::cast_possible_truncation)]
#[must_use]
pub fn position(from: Sample, len: std::num::NonZeroUsize, at: Sample) -> usize {
    (at.since(from) % len.get() as u64) as usize
}

/// What a write does to the place it is at.
enum Way {
    Over,
    Onto,
}

/// Where a recording or an overdub keeps the microphone at `at`, and how.
// A recording is below `TAPE` samples long: see `Phase::by`.
#[allow(clippy::cast_possible_truncation)]
fn kept(phase: Phase, at: Sample) -> Option<(usize, Way)> {
    match phase.by(at) {
        Phase::Empty | Phase::Stopped { .. } | Phase::Playing { .. } => None,
        Phase::Recording { from } => Some((at.since(from) as usize, Way::Over)),
        Phase::Overdubbing { from, len } => Some((position(from, len, at), Way::Onto)),
    }
}

/// What sounds at `at`: the loop while it sounds, and nothing while it does not. A person hears what they play without
/// us.
#[must_use]
pub fn hear(phase: Phase, tape: &[f32], at: Sample) -> f32 {
    match phase.by(at) {
        Phase::Empty | Phase::Stopped { .. } | Phase::Recording { .. } => 0.0,
        Phase::Playing { from, len } | Phase::Overdubbing { from, len } => {
            tape[position(from, len, at)]
        }
    }
}

/// One sample of the past: what the microphone gave, and what stood on the tape where it was kept.
#[derive(Clone, Copy)]
struct Moment {
    mic: f32,
    under: f32,
}

/// The loop's samples, and the last [`PAST`] samples of what was written on them.
struct Tape {
    samples: Box<[f32]>,
    past: Box<[Moment]>,
}

impl Tape {
    fn new() -> Self {
        let rest = Moment {
            mic: 0.0,
            under: 0.0,
        };
        Self {
            samples: silence(0.0, TAPE),
            past: silence(rest, PAST),
        }
    }

    // The remainder is below `PAST`.
    #[allow(clippy::cast_possible_truncation)]
    fn moment(&mut self, at: Sample) -> &mut Moment {
        &mut self.past[(at.0 % PAST as u64) as usize]
    }

    /// Writes `mic` at `at` as `phase` keeps it, and remembers what it replaced.
    fn write(&mut self, phase: Phase, at: Sample, mic: f32) {
        let mut under = 0.0;
        if let Some((place, way)) = kept(phase, at) {
            under = self.samples[place];
            self.samples[place] = match way {
                Way::Over => mic,
                Way::Onto => under + mic,
            };
        }
        *self.moment(at) = Moment { mic, under };
    }

    /// Takes back what `before` wrote from `at` up to `now`, and writes it again as `after` does. Answers the samples
    /// from `at` on that are too long ago for either.
    fn turn(&mut self, before: Phase, after: Phase, at: Sample, now: Sample) -> u64 {
        let first = at.0.max(now.0.saturating_sub(PAST as u64));
        for n in (first..now.0).rev().map(Sample) {
            if let Some((place, _)) = kept(before, n) {
                self.samples[place] = self.moment(n).under;
            }
        }
        let forgotten = first - at.0;
        if let Phase::Recording { .. } = after {
            let start = usize::try_from(forgotten).map_or(TAPE, |forgotten| forgotten.min(TAPE));
            self.samples[..start].fill(0.0);
        }
        for n in (first..now.0).map(Sample) {
            let mic = self.moment(n).mic;
            self.write(after, n, mic);
        }
        forgotten
    }
}

/// The audio clock's root: the loop, the microphone's meter, and the ends of the buffers it crosses by.
pub struct Sound<C: Clock> {
    phase: Phase,
    tape: Tape,
    /// The decision taken from the queue before its sample.
    next: Option<Pressed>,
    meter: Meter<C>,
    late: u64,
    lost: Lost,
    presses: Read<C, Queue<Pressed, PRESSES>>,
    mic: Read<C, Queue<f32, MIC>>,
    shown: Write<C, Latest<Reading>>,
}

/// The ends a [`Sound`] is made from.
pub struct Ends<C: Clock> {
    pub presses: Read<C, Queue<Pressed, PRESSES>>,
    pub mic: Read<C, Queue<f32, MIC>>,
    pub shown: Write<C, Latest<Reading>>,
}

impl<C: Clock> Sound<C> {
    #[must_use]
    pub fn new(ends: Ends<C>) -> Self {
        Self {
            phase: Phase::Empty,
            tape: Tape::new(),
            next: None,
            meter: Meter::new(),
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

    /// The loop's samples: the first `len` of the phase are its own.
    #[must_use]
    pub fn tape(&self) -> &[f32] {
        &self.tape.samples
    }

    /// Takes every decision whose sample is not after `now`.
    fn follow(&mut self, t: Tick<C>, now: Sample) {
        while let Some(pressed) = self.next.take().or_else(|| self.presses.pop(t)) {
            let Pressed { at, press } = pressed;
            if at > now {
                self.next = Some(pressed);
                return;
            }
            let after = self.phase.press(at, press);
            self.lost.forgotten += self.tape.turn(self.phase, after, at, now);
            self.phase = after;
            self.late = now.since(at);
        }
    }

    fn reading(&self, t: Tick<C>) -> Reading {
        Reading {
            at: Sample(t.n()),
            level: self.meter.reading(),
            late: self.late,
            lost: self.lost,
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
        self.meter.step(t, mic);
        let out = hear(self.phase, &self.tape.samples, at);
        self.tape.write(self.phase, at, mic);
        out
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
