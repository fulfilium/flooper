//! The clocks of the program, and the sound card's driver. Each is a type; two clocks at one rate are still two.

use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use clocked::{Clock, Periodic};

/// The window's clock: a tick at each frame, and at each key or click.
pub struct Frame;
impl Clock for Frame {}

/// The typesetter's clock: a tick each time it may typeset one layer.
pub struct Typing;
impl Clock for Typing {}

/// The microphone stream's clock: the sound card's input callback, which is not the output callback's clock.
pub struct Capture;
impl Clock for Capture {}

/// The writer's clock: a tick each time it drains what the audio thread sent.
pub struct Control;
impl Clock for Control {}

/// The sound card's rate, in samples a second.
pub const RATE: u32 = 48_000;

/// The kind of a [`Card`] that a sound card's callback drives.
pub enum Device {}

/// The kind of a [`Card`] that a test or a measurement steps, block by block, with no device.
pub enum Stepped {}

/// The audio clock at 48 kHz, and the driver its runner owns. A callback or a test loop makes each block through
/// [`Deadlines::timed`], which counts the blocks that took longer than the sound they made.
pub struct Card<K> {
    deadlines: Arc<Deadlines>,
    kind: PhantomData<fn() -> K>,
}

impl<K: 'static> Clock for Card<K> {}
impl<K: 'static> Periodic for Card<K> {
    const RATE: u32 = RATE;
}

/// How the blocks of one run met their deadlines. A block misses when it took longer to make than it lasts, or when
/// the device says it ran dry.
#[derive(Default)]
pub struct Deadlines {
    blocks: AtomicU64,
    missed: AtomicU64,
    worst_ns: AtomicU64,
}

impl Deadlines {
    #[must_use]
    pub fn blocks(&self) -> u64 {
        self.blocks.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn missed(&self) -> u64 {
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
        let lasts = Duration::from_secs_f64(len as f64 / f64::from(RATE));
        let ns = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        self.blocks.fetch_add(1, Ordering::Relaxed);
        self.worst_ns.fetch_max(ns, Ordering::Relaxed);
        if took > lasts {
            self.missed.fetch_add(1, Ordering::Relaxed);
        }
        made
    }
}

impl<K: 'static> Card<K> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            deadlines: Arc::default(),
            kind: PhantomData,
        }
    }

    /// The counts, which another thread may read while the card runs.
    #[must_use]
    pub fn deadlines(&self) -> Arc<Deadlines> {
        Arc::clone(&self.deadlines)
    }
}

impl<K: 'static> Default for Card<K> {
    fn default() -> Self {
        Self::new()
    }
}
