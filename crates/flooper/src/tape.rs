//! The samples of the loop, on two tapes: `last`, which the last recording goes on, and `base`, the sum of all before it.
//! A sample is a whole number, so what was added can be taken back, bit for bit, and in any order.

use std::num::NonZeroUsize;

use crate::log::{Both, Last, Late, Loop, SHORTEST, Sample, Source, TAPE};

/// The samples in which a ramp goes from nothing to all.
pub const RAMP: u16 = 256;

/// The samples behind the clock that a late decision can still change.
pub const PAST: usize = 48_000;

/// The steps in full loudness.
const ONE: f32 = 8_388_608.0;

#[allow(clippy::cast_possible_truncation)]
#[must_use]
pub fn whole(x: f32) -> i32 {
    (x * ONE) as i32
}

// Up to twice full loudness each step is a float.
#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn float(x: i32) -> f32 {
    x as f32 / ONE
}

/// `steps` of the [`RAMP`] steps from nothing to `x`.
#[allow(clippy::cast_possible_truncation)]
#[must_use]
pub fn part(x: i32, steps: u16) -> i32 {
    (i64::from(x) * i64::from(steps) / i64::from(RAMP)) as i32
}

/// Memory of `len` times `zero`. It is written, not mapped lazily, so that no page of it is first touched on the audio
/// thread.
pub fn silence<T: Copy>(zero: T, len: usize) -> Box<[T]> {
    std::iter::repeat_n(zero, len).collect()
}

/// The place on `last` of what lies at `heard` in the loop. A recording lies on `last` where the loop was when it came in;
/// how late that was is taken off when it is read.
fn came(Loop { len, source, .. }: Loop, heard: usize) -> usize {
    (heard + source.late().samples() as usize) % len
}

/// The place in the loop of what lies at `came` on `last`.
#[must_use]
pub fn heard(Loop { len, source, .. }: Loop, came: usize) -> usize {
    (came + len.get() - source.late().samples() as usize % len) % len
}

/// What is recorded: the first turn of a loop, or a layer.
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    /// The sample at which the loop was at its start, and its length.
    pub from: Sample,
    pub len: NonZeroUsize,
    /// What the person played since here is kept, and until there.
    pub since: Sample,
    pub until: Option<Sample>,
    pub source: Source,
}

impl Layer {
    /// What is kept of `x`, which came in at `n`. What two layers that touch keep is what one would, for the ramp that ends
    /// the first is the ramp that begins the second. The seam of a loop needs no other rule.
    // A ramp has far fewer steps than a `u16` counts.
    #[allow(clippy::cast_possible_truncation)]
    fn keeps(&self, n: Sample, x: i32) -> i32 {
        let ramp = |edge: Sample| {
            let steps =
                n.0.saturating_sub(edge.0 + u64::from(self.source.late().samples()));
            part(x, steps.min(u64::from(RAMP)) as u16)
        };
        ramp(self.since) - self.until.map_or(0, ramp)
    }

    /// The place on `last` of what came in at `n`.
    // The remainder is below `len`.
    #[allow(clippy::cast_possible_truncation)]
    fn place(&self, n: Sample) -> usize {
        (n.since(self.from) % self.len.get() as u64) as usize
    }
}

/// The samples of a piece, in which the tapes are taken to a device that keeps them, and given back.
pub const PIECE: usize = 14_400;
const _: () = assert!(TAPE.is_multiple_of(PIECE));

/// The pieces of a tape.
#[allow(clippy::cast_possible_truncation)]
const PIECES: u32 = (TAPE / PIECE) as u32;

/// The pieces that a loop of `len` samples lies on: those of `base`, then those of `last`.
// A tape has far fewer pieces than a `u32` counts.
#[allow(clippy::cast_possible_truncation)]
#[must_use]
pub fn pieces(len: NonZeroUsize) -> Vec<u32> {
    let each = len.get().div_ceil(PIECE) as u32;
    (0..each).chain(PIECES..PIECES + each).collect()
}

/// The samples of a page.
const PAGE: usize = 256;

/// The pages that are settled for each sample of the clock: all of them before the shortest recording ends.
const PAGES: usize = 3;
const _: () = assert!(((TAPE / PAGE / PAGES) as u64) < SHORTEST);

/// What a new recording left to do, page by page of the loop: its last layer goes into `base`, or away, and `last` is
/// silent.
struct Work {
    /// The loop that the recording is laid on; nothing where another loop begins.
    onto: Option<Loop>,
    done: Box<[bool]>,
    /// The pages of the loop, and the first that the sweep has not come to.
    pages: usize,
    next: usize,
}

impl Work {
    /// The page that settles what lies at `came` on `last`.
    fn page(&self, came: usize) -> usize {
        self.onto.map_or(came, |onto| heard(onto, came)) / PAGE
    }
}

/// The layers whose end can still be coming in when the next begins. None is shorter than [`SHORTEST`].
#[allow(clippy::cast_possible_truncation)]
const ENDING: usize = (Late::MOST as usize + RAMP as usize) / SHORTEST as usize + 1;

pub struct Tape {
    base: Box<[i32]>,
    last: Box<[i32]>,
    work: Work,
    layer: Option<Layer>,
    /// The layers before it, each with the loop as it lay when the next one began. What still comes in of them goes into `base`.
    ending: [Option<(Layer, Loop)>; ENDING],
    /// The last [`PAST`] samples of what could be recorded.
    past: Box<[Both<i32>]>,
    /// The recordings that began.
    begun: u32,
}

impl Default for Tape {
    fn default() -> Self {
        Tape {
            base: silence(0, TAPE),
            last: silence(0, TAPE),
            work: Work {
                onto: None,
                done: silence(true, TAPE / PAGE),
                pages: 0,
                next: 0,
            },
            layer: None,
            ending: [None; ENDING],
            past: silence(Both::default(), PAST),
            begun: 0,
        }
    }
}

impl Tape {
    /// Does what is left to do for `page`.
    fn settle(&mut self, page: usize) {
        if std::mem::replace(&mut self.work.done[page], true) {
            return;
        }
        let places = page * PAGE..(page + 1) * PAGE;
        let Some(onto) = self.work.onto else {
            self.base[places.clone()].fill(0);
            self.last[places].fill(0);
            return;
        };
        for heard in places.start..places.end.min(onto.len.get()) {
            let layer = std::mem::take(&mut self.last[came(onto, heard)]);
            match onto.last {
                Last::First | Last::Layer => {
                    self.base[heard] = self.base[heard].wrapping_add(layer);
                }
                Last::Undone => {}
            }
        }
    }

    fn sweep(&mut self, pages: usize) {
        let end = (self.work.next + pages).min(self.work.pages);
        for page in self.work.next..end {
            self.settle(page);
        }
        self.work.next = end;
    }

    /// Adds what `layer` keeps of `x`, which came in at `n`, `times` times.
    fn keep(&mut self, layer: &Layer, n: Sample, x: Both<i32>, times: i32) {
        let kept = layer.keeps(n, x.of(layer.source).wrapping_mul(times));
        if kept != 0 {
            let place = layer.place(n);
            self.settle(self.work.page(place));
            self.last[place] = self.last[place].wrapping_add(kept);
        }
    }

    // The remainder is below `PAST`.
    #[allow(clippy::cast_possible_truncation)]
    fn past(&mut self, n: Sample) -> &mut Both<i32> {
        &mut self.past[(n.0 % PAST as u64) as usize]
    }

    /// Takes what can be recorded at `now`.
    pub fn write(&mut self, now: Sample, x: Both<f32>) {
        let x = Both {
            microphone: whole(x.microphone),
            strings: whole(x.strings),
        };
        *self.past(now) = x;
        self.sweep(PAGES);
        if let Some(layer) = self.layer {
            self.keep(&layer, now, x, 1);
        }
        for (layer, onto) in self.ending.iter().flatten() {
            let place = heard(*onto, layer.place(now));
            self.base[place] = self.base[place].wrapping_add(layer.keeps(now, x.of(layer.source)));
        }
    }

    /// Puts `after` in the place of `before`, as if it had stood there from `from` on. Answers the samples from there on that
    /// are too long ago for it.
    fn change(&mut self, before: Option<Layer>, after: Layer, from: Sample, now: Sample) -> u64 {
        let first = from.0.max(now.0.saturating_sub(PAST as u64));
        for n in (first..now.0).map(Sample) {
            let x = *self.past(n);
            if let Some(before) = before {
                self.keep(&before, n, x, -1);
            }
            self.keep(&after, n, x, 1);
        }
        self.layer = Some(after);
        first - from.0
    }

    /// Ends at `at` what is recorded, on a loop of `len` samples. Answers the samples that are too long ago to change.
    pub fn end(&mut self, at: Sample, len: NonZeroUsize, now: Sample) -> u64 {
        self.layer.map_or(0, |layer| {
            let until = Some(at);
            let after = Layer {
                len,
                until,
                ..layer
            };
            self.change(Some(layer), after, at, now)
        })
    }

    /// Begins to record `layer`, onto a loop or as another loop. Answers the samples that are too long ago to take.
    pub fn begin(&mut self, layer: Layer, onto: Option<Loop>, now: Sample) -> u64 {
        self.begun += 1;
        self.sweep(self.work.pages);
        let before = self.layer.take();
        match onto {
            None => self.ending = [None; ENDING],
            Some(onto) => match onto.last {
                Last::Undone => {}
                Last::First | Last::Layer => {
                    self.ending.rotate_right(1);
                    self.ending[0] = before.map(|before| (before, onto));
                }
            },
        }
        let pages = onto.map_or(TAPE, |onto| onto.len.get()).div_ceil(PAGE);
        self.work.done[..pages].fill(false);
        self.work = Work {
            onto,
            pages,
            next: 0,
            done: std::mem::take(&mut self.work.done),
        };
        self.change(None, layer, layer.since, now)
    }

    #[must_use]
    pub fn begun(&self) -> u32 {
        self.begun
    }

    /// Whether the tapes lie still at `now` until another recording begins: all of the last one has come in, and nothing is
    /// left to do.
    #[must_use]
    pub fn whole(&self, now: Sample) -> bool {
        let ending = self.ending.iter().flatten().map(|(layer, _)| layer);
        let came = |layer: &Layer| {
            let tail = u64::from(layer.source.late().samples()) + u64::from(RAMP);
            layer.until.is_some_and(|until| until.0 + tail <= now.0)
        };
        self.work.next == self.work.pages && self.layer.iter().chain(ending).all(came)
    }

    /// The piece `n`, as [`pieces`] counts them.
    pub fn piece(&mut self, n: u32) -> &mut [i32] {
        let (tape, n) = match n.checked_sub(PIECES) {
            None => (&mut self.base, n),
            Some(n) => (&mut self.last, n),
        };
        &mut tape[n as usize * PIECE..][..PIECE]
    }

    /// What lies at `place` of `looped`.
    #[must_use]
    pub fn read(&self, looped: Loop, place: usize) -> i32 {
        let done = |page: usize| self.work.done[page];
        let under = match self.work.onto {
            _ if done(place / PAGE) => self.base[place],
            None => 0,
            Some(onto) => match onto.last {
                Last::Undone => self.base[place],
                Last::First | Last::Layer => {
                    self.base[place].wrapping_add(self.last[came(onto, place)])
                }
            },
        };
        let came = came(looped, place);
        match looped.last {
            Last::First | Last::Layer if done(self.work.page(came)) => {
                under.wrapping_add(self.last[came])
            }
            Last::First | Last::Layer | Last::Undone => under,
        }
    }
}
