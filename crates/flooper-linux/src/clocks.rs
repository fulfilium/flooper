//! The clocks of the program, and how the sound card met its deadlines. Each clock is a type; two clocks at one rate
//! are still two.

use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use clocked::{Clock, Periodic};
pub use flooper::heard::Frame;
use flooper::log::Rate;

/// The typesetter's clock: a tick each time it may typeset one layer.
pub struct Typing;
impl Clock for Typing {}

/// The microphone stream's clock: the sound card's input callback, which is not the output callback's clock.
pub struct Capture;
impl Clock for Capture {}

/// The keyboards' clock: a tick for each of their messages.
pub struct Hands;
impl Clock for Hands {}

/// The clock of the output callback itself: a tick for each block. The samples in it are ticks of [`Card`].
pub struct Blocks;
impl Clock for Blocks {}

/// The audio clock at 48 kHz: the sound card's output callback, or a test or a measurement that stands in for it.
pub struct Card;
impl Clock for Card {}
impl Periodic for Card {
    const RATE: u32 = 48_000;
}

/// The card's rate, as a run of the log has it.
pub const RATE: Rate = Rate(NonZeroU32::new(Card::RATE).unwrap());

/// And as the strings have it.
pub const STRUNG: strings::Rate = strings::Rate::new(Card::RATE).unwrap();

/// How the blocks of one run met their deadlines. A block misses when it took longer to make than it lasts, or when
/// the device says it ran dry.
#[derive(Default)]
pub struct Deadlines {
    blocks: AtomicU64,
    missed: AtomicU32,
    worst_ns: AtomicU64,
}

impl Deadlines {
    #[must_use]
    pub fn blocks(&self) -> u64 {
        self.blocks.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn missed(&self) -> u32 {
        self.missed.load(Ordering::Relaxed)
    }

    /// The longest a block took to make.
    #[must_use]
    pub fn worst(&self) -> Duration {
        Duration::from_nanos(self.worst_ns.load(Ordering::Relaxed))
    }

    /// A device's report that it ran dry.
    pub fn ran_dry(&self) {
        self.missed.fetch_add(1, Ordering::Relaxed);
    }

    /// Makes a block of `len` samples with `block`, and counts it against the time the block lasts.
    pub fn timed<T>(&self, len: usize, block: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let made = block();
        let took = start.elapsed();
        #[allow(clippy::cast_precision_loss)]
        let lasts = Duration::from_secs_f64(len as f64 / f64::from(Card::RATE));
        let ns = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        self.blocks.fetch_add(1, Ordering::Relaxed);
        self.worst_ns.fetch_max(ns, Ordering::Relaxed);
        if took > lasts {
            self.missed.fetch_add(1, Ordering::Relaxed);
        }
        made
    }
}
