//! The log of a session and its fold. A session is a list of runs, each the life of one audio clock, and a run is the
//! decisions the player made, each at a sample of that clock. The state at any sample is the fold of them by
//! [`Phase::press`]. A loop's position is not kept: while it plays from sample `from`, its position at sample `n` is
//! `(n - from) mod len`.

use std::num::{NonZeroU32, NonZeroUsize};

use prodrome::event::{Envelope, Hash, canonical, canonical_envelope, parse_event, seal_hash};
use prodrome::genesis::mk_genesis;
use prodrome::schema::headed::Constructors;
use prodrome::store::{MemoryStore, Replica as _, Sender};
use scene::Time;

use crate::heard::Speaker;
use crate::stored::{Numbered, SESSION, Stored, stored};

/// A time, counted in samples of the audio clock of one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sample(pub u64);

impl Sample {
    /// The samples from `earlier` to this one; none if `earlier` is later.
    #[must_use]
    pub fn since(self, earlier: Sample) -> u64 {
        self.0.saturating_sub(earlier.0)
    }
}

/// How many samples of a clock are a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate(pub NonZeroU32);

impl Rate {
    #[must_use]
    pub fn hertz(self) -> u32 {
        self.0.get()
    }

    /// How long `samples` last, in milliseconds.
    // A sound of 2^53 samples lasts six thousand years.
    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn lasts(self, samples: u64) -> f64 {
        samples as f64 * 1e3 / f64::from(self.hertz())
    }

    /// The sample nearest to `time`, and sample 0 before the sound began.
    // The cast takes what is below 0 to 0.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    #[must_use]
    pub fn sample(self, time: Time<Speaker>) -> Sample {
        Sample(((time - Time::ZERO) * f64::from(self.hertz())).round() as u64)
    }
}

/// The longest loop: a minute at 48,000 samples a second.
pub const TAPE: usize = 60 * 48_000;

/// The shortest recording and the shortest layer: a tenth of a second at 48,000 samples a second. A press that would end
/// one sooner is a bounce of the switch, and means nothing.
pub const SHORTEST: u64 = 4_800;

/// How many samples after its making a sound comes back in through the microphone. The driver, the loudspeaker, the air and
/// the microphone each take some; it is one number of a device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Late(u32);

impl Late {
    pub const NONE: Late = Late(0);

    /// The most that is allowed for: half a second at 48,000 samples a second.
    pub const MOST: u32 = 24_000;

    /// The nearest to `samples`.
    #[must_use]
    pub fn clamped(samples: u32) -> Late {
        Late(samples.min(Self::MOST))
    }

    #[must_use]
    pub fn samples(self) -> u32 {
        self.0
    }
}

/// What a person plays to the loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Instrument {
    /// Whatever the microphone hears.
    Microphone,
    /// The strings, which are made on the loop's own clock.
    Strings,
}

/// What a recording is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Microphone(Late),
    Strings,
}

impl Source {
    /// How late it comes in. What the strings give is heard with the loop's sample of the same number.
    #[must_use]
    pub fn late(self) -> Late {
        match self {
            Source::Microphone(late) => late,
            Source::Strings => Late::NONE,
        }
    }
}

/// One for each thing that can be recorded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Both<T> {
    pub microphone: T,
    pub strings: T,
}

impl<T> Both<T> {
    #[must_use]
    pub fn of(self, source: Source) -> T {
        match source {
            Source::Microphone(_) => self.microphone,
            Source::Strings => self.strings,
        }
    }
}

/// What the player decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Press {
    Record,
    Stop,
    Overdub,
    Play,
    /// Throws the loop away; "Put it back" brings it back until the next recording.
    Clear,
    /// Takes the last layer away; "Put it back" brings it back until the next layer.
    Undo,
    PutBack,
    /// Moves the last layer to where it lies on a device whose microphone is as late as the press says. The strings are never late, so
    /// a layer of them stays.
    Move,
}

impl Press {
    pub const ALL: [Press; 8] = [
        Press::Record,
        Press::Stop,
        Press::Overdub,
        Press::Play,
        Press::Clear,
        Press::Undo,
        Press::PutBack,
        Press::Move,
    ];
}

/// What the last recording of a loop is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Last {
    /// The first turn: the loop has no layer.
    First,
    Layer,
    /// A layer that was taken away, and can be put back.
    Undone,
}

/// A loop: its length, and its last recording, which is as late as its source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loop {
    pub len: NonZeroUsize,
    pub last: Last,
    pub source: Source,
}

/// What can be put back where there is no loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    Nothing,
    /// The loop that was cleared, whose samples are still on the tape.
    Cleared(Loop),
}

/// Where the loop is. Each state holds what only it has: a recording has no length yet, a stopped loop has no position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Empty(Back),
    /// Recording since `from`, for as long as the tape is not full: see [`Phase::by`].
    Recording {
        from: Sample,
        source: Source,
    },
    Stopped(Loop),
    /// Sounding from `from`, which is the loop's start at its first pass.
    Playing {
        from: Sample,
        looped: Loop,
    },
    /// Sounding, and adding what is heard since `since`.
    Overdubbing {
        from: Sample,
        len: NonZeroUsize,
        since: Sample,
        source: Source,
    },
}

impl Phase {
    /// No loop, and nothing to put back.
    pub const REST: Phase = Phase::Empty(Back::Nothing);

    /// The length of the loop that fills the tape.
    pub const FULL: NonZeroUsize = NonZeroUsize::new(TAPE).unwrap();

    /// This phase at `now`, when nothing was pressed since: a recording that filled the tape plays from there on.
    #[must_use]
    pub fn by(self, now: Sample) -> Phase {
        match self {
            Phase::Recording { from, source } if now.since(from) >= TAPE as u64 => Phase::Playing {
                from: Sample(from.0 + TAPE as u64),
                looped: Loop {
                    len: Self::FULL,
                    last: Last::First,
                    source,
                },
            },
            Phase::Empty(_)
            | Phase::Recording { .. }
            | Phase::Stopped(_)
            | Phase::Playing { .. }
            | Phase::Overdubbing { .. } => self,
        }
    }

    /// The loop at `at`, when a recording or a layer that is going on ends there: where it plays from, and the loop.
    /// Nothing when there is no loop, or when the end comes too soon to be meant.
    #[must_use]
    pub fn ended(self, at: Sample) -> Option<(Sample, Loop)> {
        let long = |since: Sample| at.since(since) >= SHORTEST;
        match self {
            Phase::Empty(_) => None,
            Phase::Recording { from, .. } if !long(from) => None,
            Phase::Recording { from, source } => usize::try_from(at.since(from))
                .ok()
                .and_then(NonZeroUsize::new)
                .map(|len| {
                    let last = Last::First;
                    (at, Loop { len, last, source })
                }),
            Phase::Stopped(looped) => Some((at, looped)),
            Phase::Overdubbing { since, .. } if !long(since) => None,
            Phase::Playing { from, looped } => Some((from, looped)),
            Phase::Overdubbing { from, .. } => self.looped().map(|looped| (from, looped)),
        }
    }

    /// This phase with `looped` in the place of its loop, where that lies still for a change.
    fn with(self, looped: Loop) -> Option<Phase> {
        match self {
            Phase::Stopped(_) => Some(Phase::Stopped(looped)),
            Phase::Playing { from, .. } => Some(Phase::Playing { from, looped }),
            Phase::Empty(_) | Phase::Recording { .. } | Phase::Overdubbing { .. } => None,
        }
    }

    /// What `pressed` decides. A press that means nothing where the loop is leaves it there.
    #[must_use]
    pub fn press(self, Pressed { at, press, source }: Pressed) -> Phase {
        let now = self.by(at);
        // The last layer, when it is `was`, becomes `last`.
        let layer = |was: Last, last: Last| {
            let looped = now.looped().filter(|looped| looped.last == was)?;
            now.with(Loop { last, ..looped })
        };
        let moved = |looped: Loop| match (looped.last, looped.source, source) {
            (Last::Layer, Source::Microphone(_), Source::Microphone(_)) => {
                now.with(Loop { source, ..looped })
            }
            (Last::First | Last::Undone, _, _)
            | (Last::Layer, Source::Strings, _)
            | (Last::Layer, Source::Microphone(_), Source::Strings) => None,
        };
        let after = match (press, now) {
            (Press::Record, _) => Some(Phase::Recording { from: at, source }),
            (Press::Stop, _) => now.ended(at).map(|(_, looped)| Phase::Stopped(looped)),
            (Press::Play, _) => now
                .ended(at)
                .map(|(from, looped)| Phase::Playing { from, looped }),
            (Press::Overdub, Phase::Overdubbing { .. }) => None,
            (Press::Overdub, _) => now.ended(at).map(|(from, looped)| Phase::Overdubbing {
                from,
                len: looped.len,
                since: at,
                source,
            }),
            (Press::Clear, Phase::Stopped(looped)) => Some(Phase::Empty(Back::Cleared(looped))),
            (Press::Clear, _) => None,
            (Press::PutBack, Phase::Empty(Back::Cleared(looped))) => Some(Phase::Stopped(looped)),
            (Press::PutBack, _) => layer(Last::Undone, Last::Layer),
            (Press::Undo, _) => layer(Last::Layer, Last::Undone),
            (Press::Move, _) => now.looped().and_then(moved),
        };
        after.unwrap_or(now)
    }

    /// Whether something is recorded.
    #[must_use]
    pub fn records(self) -> bool {
        match self {
            Phase::Recording { .. } | Phase::Overdubbing { .. } => true,
            Phase::Empty(_) | Phase::Stopped(_) | Phase::Playing { .. } => false,
        }
    }

    /// The loop this phase holds, if it holds one.
    #[must_use]
    pub fn looped(self) -> Option<Loop> {
        match self {
            Phase::Empty(_) | Phase::Recording { .. } => None,
            Phase::Stopped(looped) | Phase::Playing { looped, .. } => Some(looped),
            Phase::Overdubbing { len, source, .. } => Some(Loop {
                len,
                last: Last::Layer,
                source,
            }),
        }
    }

    /// The loop that sounds, and the sample from which it plays.
    #[must_use]
    pub fn sounds(self) -> Option<(Sample, Loop)> {
        match self {
            Phase::Empty(_) | Phase::Recording { .. } | Phase::Stopped(_) => None,
            Phase::Playing { from, .. } | Phase::Overdubbing { from, .. } => {
                self.looped().map(|looped| (from, looped))
            }
        }
    }

    /// What is left of this phase when its clock ends: a loop, stopped. A recording has no end on a clock that is gone.
    #[must_use]
    pub fn reopened(self) -> Phase {
        self.looped().map_or(Phase::REST, Phase::Stopped)
    }

    /// The fold of a session's runs. Each opens on the loop that the one before it left, stopped.
    #[must_use]
    pub fn of(runs: &[Run]) -> Phase {
        runs.iter().fold(Phase::REST, |phase, run| {
            let pressed = |phase: Phase, &pressed: &Pressed| phase.press(pressed);
            run.presses.iter().fold(phase.reopened(), pressed)
        })
    }
}

/// A time by the clock on the wall, in milliseconds from 1970.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wall(pub u64);

/// What a run's clock is: its rate, and the wall time of its sample 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opened {
    pub rate: Rate,
    pub began: Wall,
}

/// A press that changed the state, at a sample of the run that it stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pressed {
    pub at: Sample,
    pub press: Press,
    /// What the person played when they pressed, or the microphone that [`Press::Move`] is about.
    pub source: Source,
}

/// The life of one audio clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub opened: Opened,
    pub presses: Vec<Pressed>,
}

/// What the store keeps, one for each event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Opened(Opened),
    Pressed(Pressed),
}

/// The decisions of a session in the order they were made, held as events in the Prodrome's in-memory store. A
/// [`Session`] writes it, and [`Log::runs`] reads it.
#[derive(Clone)]
pub struct Log {
    store: MemoryStore<Stored>,
    genesis: Hash,
    /// The decisions recorded so far, which is the number of the next.
    next: u64,
}

impl Default for Log {
    fn default() -> Self {
        let genesis = Envelope::<Stored>::Genesis(
            mk_genesis("flooper", NONCE).expect("the nonce is 32 lowercase hex digits"),
        );
        let name = seal_hash(&genesis);
        let print = canonical_envelope(&genesis).into_bytes();
        let store = MemoryStore::at(Constructors::<Numbered>::default()).in_genesis(name);
        store
            .receive(
                [name].into(),
                &|held| (*held == name).then(|| print.clone()),
                Sender::Stranger,
            )
            .expect("a store in memory receives its genesis");
        Log {
            store,
            genesis: name,
            next: 0,
        }
    }
}

/// The decisions of `runs`, each with the wall time at which its run began.
fn decisions(runs: &[Run]) -> impl Iterator<Item = (Wall, Decision)> {
    runs.iter().flat_map(|Run { opened, presses }| {
        let pressed = presses.iter().copied().map(Decision::Pressed);
        let all = [Decision::Opened(*opened)].into_iter().chain(pressed);
        all.map(|decision| (opened.began, decision))
    })
}

/// Every session starts at the same genesis, so that the same decisions make the same objects.
const NONCE: &str = "00000000000000000000000000000000";

impl Log {
    fn record(&mut self, began: Wall, decision: Decision) {
        self.store
            .append(stored(self.next, began, decision))
            .expect("an event of this schema always seals");
        self.next += 1;
    }

    fn of(runs: &[Run]) -> Log {
        let mut log = Log::default();
        decisions(runs).for_each(|(began, decision)| log.record(began, decision));
        log
    }

    /// The print of each decision that the loop still rests on, which are those from the last "Record" on.
    #[must_use]
    pub fn prints(&self) -> Vec<String> {
        let mut runs = self.runs();
        let last = |run: &Run| {
            run.presses
                .iter()
                .rposition(|pressed| pressed.press == Press::Record)
        };
        let Some((run, press)) = runs
            .iter()
            .enumerate()
            .rev()
            .find_map(|(n, run)| last(run).map(|press| (n, press)))
        else {
            return Vec::new();
        };
        runs.drain(..run);
        runs[0].presses.drain(..press);
        (0..)
            .zip(decisions(&runs))
            .map(|(number, (began, decision))| canonical(&stored(number, began, decision)))
            .collect()
    }

    /// The log whose prints these are; nothing when one is no print, or when a press stands in no run.
    #[must_use]
    pub fn parse(prints: &[String]) -> Option<Log> {
        let schema = Constructors::<Numbered>::default();
        let mut runs: Vec<Run> = Vec::new();
        for print in prints {
            let event: Stored = parse_event(&schema, print).ok()?;
            match event.body().decision {
                Decision::Opened(opened) => runs.push(Run {
                    opened,
                    presses: Vec::new(),
                }),
                Decision::Pressed(pressed) => runs.last_mut()?.presses.push(pressed),
            }
        }
        Some(Log::of(&runs))
    }

    /// The runs, each with its presses in the order they were made.
    #[must_use]
    pub fn runs(&self) -> Vec<Run> {
        let held = self
            .store
            .held()
            .expect("a store in memory is always readable");
        let stream = held
            .folded
            .stream(&held.dag.key(&self.genesis), &SESSION.to_owned());
        let mut runs: Vec<Run> = Vec::new();
        for stamp in stream {
            match (stamp.event.body().decision, runs.last_mut()) {
                (Decision::Pressed(pressed), Some(run)) => run.presses.push(pressed),
                (Decision::Opened(opened), _) => runs.push(Run {
                    opened,
                    presses: Vec::new(),
                }),
                (Decision::Pressed(_), None) => {
                    unreachable!("a session presses in the run it opened")
                }
            }
        }
        runs
    }
}

/// The one writer of a log, for one run: it decides, and the audio thread follows what it decided.
#[derive(Clone)]
pub struct Session {
    log: Log,
    opened: Opened,
    /// The fold of the log.
    phase: Phase,
    /// The sample of the last decision.
    last: Sample,
    plays: Instrument,
    late: Late,
    begun: u32,
}

impl Session {
    /// Opens a run at the end of `log`, on a device whose microphone is late by `late`. The person plays to the microphone at first.
    #[must_use]
    pub fn open(mut log: Log, opened: Opened, late: Late) -> Session {
        log.record(opened.began, Decision::Opened(opened));
        Session {
            phase: Phase::of(&log.runs()),
            log,
            opened,
            last: Sample(0),
            plays: Instrument::Microphone,
            late,
            begun: 0,
        }
    }

    /// Decides `press` at `at`, and answers what it recorded: nothing when the press means nothing where the loop is. The first
    /// press after a recording filled the tape always stands, for without it the log would not say that the loop was made.
    /// Two presses may be told of in another order than they were made in, and a decision stands no earlier than the
    /// one it follows. A key and a finger each reach the browser by a way of their own, so the presses of two devices can
    /// come out of order, and they stay as they are: the second one told of stands at the sample of the first. A person
    /// presses what the picture offers, which shows the decisions told of so far, and to put a press before one of them,
    /// the session would have to keep the presses that meant nothing, and the tape to take back whole layers.
    #[must_use = "the audio thread follows what this answers"]
    pub fn press(&mut self, at: Sample, press: Press) -> Option<Pressed> {
        let at = at.max(self.last);
        let source = match self.plays {
            Instrument::Strings if press != Press::Move => Source::Strings,
            Instrument::Microphone | Instrument::Strings => Source::Microphone(self.late),
        };
        let pressed = Pressed { at, press, source };
        let after = self.phase.press(pressed);
        if after == self.phase {
            return None;
        }
        (self.phase, self.last) = (after, at);
        self.begun += match after {
            Phase::Recording { .. } | Phase::Overdubbing { .. } => 1,
            Phase::Empty(_) | Phase::Stopped(_) | Phase::Playing { .. } => 0,
        };
        self.log
            .record(self.opened.began, Decision::Pressed(pressed));
        Some(pressed)
    }

    /// Where the loop is at `now`.
    #[must_use]
    pub fn phase(&self, now: Sample) -> Phase {
        self.phase.by(now)
    }

    /// From the next decision on, the person plays this.
    pub fn choose(&mut self, plays: Instrument) {
        self.plays = plays;
    }

    #[must_use]
    pub fn plays(&self) -> Instrument {
        self.plays
    }

    /// From the next decision on, the microphone is late by `late`.
    pub fn set_late(&mut self, late: Late) {
        self.late = late;
    }

    #[must_use]
    pub fn late(&self) -> Late {
        self.late
    }

    #[must_use]
    pub fn rate(&self) -> Rate {
        self.opened.rate
    }

    /// How many recordings began in this run.
    #[must_use]
    pub fn begun(&self) -> u32 {
        self.begun
    }

    #[must_use]
    pub fn log(&self) -> &Log {
        &self.log
    }

    /// Ends the run.
    #[must_use]
    pub fn into_log(self) -> Log {
        self.log
    }
}
