//! The audio clock's root. [`Parts`] is the whole sound: its parts, and what each of them hears. It allocates nothing and
//! takes no lock.

use std::marker::PhantomData;
use std::num::NonZeroUsize;

use clocked::{
    Arrivals, Clock, Latest, Machine, Pipe, Queue, Read, Readout, Reset, Tick, Ticks, Wiring, Write,
};
use clocked_derive::Part;
use strings::{Rate, Strings};

use crate::clicks::{Clicks, Found};
use crate::keyboard::{Played, Sent, WAITING};
use crate::leak::{Leak, Room};
use crate::log::{Both, Instrument, Loop, Phase, Pressed, Sample};
use crate::looped::Looped;
use crate::loud::{Loud, VOLUME};
use crate::tape::{PAST, Tape, float};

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

impl Order {
    /// Whether it acts at `t`. A decision that comes early waits for its sample.
    // The signature is the one that `Arrivals` asks for.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn due<C>(&self, t: Tick<C>) -> bool {
        match self {
            Order::Plays(_) | Order::Click => true,
            Order::Decided(pressed) => pressed.at.0 <= t.n(),
        }
    }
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
    pub late: Lateness,
    pub lost: Lost,
    pub room: Room,
    pub clicked: Clicked,
}

/// How late decisions have taken effect, and how late one may be, all in samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lateness {
    /// How many samples after its own the last decision took effect.
    pub last: u64,
    /// The greatest of those since the start.
    pub most: u64,
    /// A decision that is no later than this loses nothing: it is [`PAST`].
    pub limit: u64,
}

impl Lateness {
    /// Before any decision.
    pub const NONE: Lateness = Lateness {
        last: 0,
        most: 0,
        limit: PAST as u64,
    };

    /// After a decision that took effect `late` samples after its own.
    #[must_use]
    pub fn then(self, late: u64) -> Lateness {
        Lateness {
            last: late,
            most: self.most.max(late),
            ..self
        }
    }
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
    /// What decisions came too late for, each counted as `tape.rs` says: samples that [`PAST`] no longer had, and that
    /// the decision would have changed.
    pub forgotten: u64,
}

impl Reading {
    pub const REST: Reading = Reading {
        at: Sample(0),
        level: Both {
            microphone: 0.0,
            strings: 0.0,
        },
        late: Lateness::NONE,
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

/// The microphone's samples as they are delivered, and silence, counted, for each that is not.
pub struct Delivered<C> {
    silent: u64,
    clock: PhantomData<fn() -> C>,
}

impl<C> Default for Delivered<C> {
    fn default() -> Self {
        Self {
            silent: 0,
            clock: PhantomData,
        }
    }
}

impl<C: Clock> Machine for Delivered<C> {
    type Clock = C;
    type In<'t> = Option<f32>;
    type Out = f32;
    fn step(&mut self, _: Tick<C>, sample: Option<f32>) -> f32 {
        sample.unwrap_or_else(|| {
            self.silent += 1;
            0.0
        })
    }
}

/// What the person plays, by the last order that said it. It is the microphone at first.
pub struct Chosen<C> {
    plays: Instrument,
    clock: PhantomData<fn() -> C>,
}

impl<C> Default for Chosen<C> {
    fn default() -> Self {
        Self {
            plays: Instrument::Microphone,
            clock: PhantomData,
        }
    }
}

impl<C: Clock> Machine for Chosen<C> {
    type Clock = C;
    type In<'t> = &'t [Order];
    type Out = Instrument;
    fn step(&mut self, _: Tick<C>, orders: &[Order]) -> Instrument {
        for order in orders {
            match *order {
                Order::Plays(plays) => self.plays = plays,
                Order::Decided(_) | Order::Click => {}
            }
        }
        self.plays
    }
}

/// The whole sound. Each part says what it hears: the orders that are due, and parts above it.
#[derive(Part)]
#[part(clock = C, every_tick, input(orders: &'tick [Order]),
    out = |looped, strings, clicks| -> f32 { looped + strings + clicks })]
pub struct Parts<C: Clock> {
    #[part(from())]
    delivered: Pipe<Read<C, Queue<f32, MIC>>, Delivered<C>>,
    #[part(from(orders))]
    chosen: Chosen<C>,
    #[part(from(chosen))]
    ears: Pipe<Played<C>, Loud<C>>,
    #[part(from(delivered))]
    microphone: Meter<C>,
    /// The tape has one ear.
    #[part(from(|ears| f32::midpoint(ears[0], ears[1])))]
    strings: Meter<C>,
    #[part(from(orders, microphone, strings))]
    looped: Looped<C>,
    #[part(from(looped, microphone))]
    leak: Leak<C>,
    #[part(from(orders, microphone))]
    clicks: Clicks<C>,
}

/// The audio clock's root: the parts, and the ends of the buffers they cross by.
pub struct Sound<C: Clock> {
    parts: Arrivals<C, Order, PRESSES, Parts<C>>,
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
        let parts = Parts {
            delivered: Pipe(ends.mic, Delivered::default()),
            chosen: Chosen::default(),
            ears: Pipe(
                Played::new(Strings::new(rate), ends.told),
                Loud::new(rate, VOLUME),
            ),
            microphone: Meter::new(),
            strings: Meter::new(),
            looped: Looped::default(),
            leak: Leak::new(),
            clicks: Clicks::new(),
        };
        Self {
            parts: Arrivals::new(ends.presses, Order::due, parts),
            shown: ends.shown,
        }
    }

    fn looped(&self) -> &Looped<C> {
        &self.parts.machine.looped
    }

    /// Where the loop is at `now`, by the decisions that have arrived.
    #[must_use]
    pub fn phase(&self, now: Sample) -> Phase {
        self.looped().phase(now)
    }

    /// The samples of `looped`, as it lies on the tape.
    #[must_use]
    pub fn samples(&self, looped: Loop) -> Vec<f32> {
        (0..looped.len.get())
            .map(|place| float(self.tape().read(looped, place)))
            .collect()
    }

    #[must_use]
    pub fn tape(&self) -> &Tape {
        self.looped().tape()
    }

    pub fn tape_mut(&mut self) -> &mut Tape {
        self.parts.machine.looped.tape_mut()
    }

    /// Stands on `looped`, stopped, whose pieces were laid on the tape of a looper that has recorded nothing.
    pub fn reopen(&mut self, looped: Loop) {
        self.parts.machine.looped.reopen(looped);
    }

    fn reading(&self, t: Tick<C>) -> Reading {
        let Parts {
            delivered: Pipe(_, delivered),
            chosen: _,
            ears: _,
            microphone,
            strings,
            looped,
            leak,
            clicks,
        } = &self.parts.machine;
        Reading {
            at: Sample(t.n()),
            level: Both {
                microphone: microphone.reading(),
                strings: strings.reading(),
            },
            late: looped.late(),
            lost: Lost {
                silent: delivered.silent,
                forgotten: looped.forgotten(),
            },
            room: leak.room(),
            clicked: clicks.clicked(),
        }
    }
}

impl<C: Clock> Machine for Sound<C> {
    type Clock = C;
    type In<'t> = ();
    type Out = f32;
    fn step(&mut self, t: Tick<C>, (): ()) -> f32 {
        self.parts.step(t, ())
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

    fn wiring(&self) -> Wiring {
        self.parts.wiring()
    }
}
