//! The log of a session and its fold. A session is the decisions the player made, each at a sample of the audio
//! clock; the state at any moment is the fold of them by [`State::press`]. A loop's position is not kept: while it
//! plays from sample `from`, its position at sample `n` is `(n - from) mod len`.

use std::num::NonZeroUsize;

use prodrome::event::{Envelope, canonical_envelope, seal_hash};
use prodrome::genesis::mk_genesis;
use prodrome::schema::headed::Constructors;
use prodrome::store::{MemoryStore, Replica as _, Sender};

use crate::blob::Name;
use crate::stored::{Numbered, SESSION, Stored, stored};

/// A time, counted in samples of the audio clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sample(pub u64);

impl Sample {
    /// The samples from `earlier` to this one; none if `earlier` is later.
    #[must_use]
    pub fn since(self, earlier: Sample) -> u64 {
        self.0.saturating_sub(earlier.0)
    }
}

/// Four seconds at 48 kHz: the longest loop.
pub const TAPE: usize = 4 * 48_000;

/// What the player decides, parsed once at the window's edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Record,
    Stop,
    Overdub,
    Play,
    /// The target the output gain slews to.
    Gain(f32),
}

/// Where the loop is. Each state holds what only it has: a recording has no length yet, a stopped loop has no position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Empty,
    /// Recording since `from`, below [`TAPE`] samples.
    Recording {
        from: Sample,
    },
    Stopped {
        len: NonZeroUsize,
    },
    /// Sounding from `from`, which is the loop's start at its first pass.
    Playing {
        from: Sample,
        len: NonZeroUsize,
    },
    Overdubbing {
        from: Sample,
        len: NonZeroUsize,
    },
}

impl Phase {
    /// The loop a recording that ends at `at` leaves, or nothing if it recorded no sample.
    fn closed(from: Sample, at: Sample) -> Option<NonZeroUsize> {
        usize::try_from(at.since(from))
            .ok()
            .and_then(NonZeroUsize::new)
    }

    /// What a press at `at` decides. A press that means nothing where the loop is leaves it there.
    #[must_use]
    pub fn decide(self, at: Sample, press: Press) -> Phase {
        match press {
            Press::Gain(_) => self,
            Press::Record => Phase::Recording { from: at },
            Press::Stop => match self {
                Phase::Empty => Phase::Empty,
                Phase::Recording { from } => {
                    Self::closed(from, at).map_or(Phase::Empty, |len| Phase::Stopped { len })
                }
                Phase::Stopped { len }
                | Phase::Playing { len, .. }
                | Phase::Overdubbing { len, .. } => Phase::Stopped { len },
            },
            Press::Play => match self {
                Phase::Empty => Phase::Empty,
                Phase::Recording { from } => Self::closed(from, at)
                    .map_or(Phase::Empty, |len| Phase::Playing { from: at, len }),
                Phase::Stopped { len } => Phase::Playing { from: at, len },
                Phase::Playing { .. } => self,
                Phase::Overdubbing { from, len } => Phase::Playing { from, len },
            },
            Press::Overdub => match self {
                Phase::Empty => Phase::Empty,
                Phase::Recording { from } => Self::closed(from, at)
                    .map_or(Phase::Empty, |len| Phase::Overdubbing { from: at, len }),
                Phase::Stopped { len } => Phase::Overdubbing { from: at, len },
                Phase::Playing { from, len } | Phase::Overdubbing { from, len } => {
                    Phase::Overdubbing { from, len }
                }
            },
        }
    }

    /// The length of the loop this phase holds, if it holds one.
    #[must_use]
    pub fn len(self) -> Option<NonZeroUsize> {
        match self {
            Phase::Empty | Phase::Recording { .. } => None,
            Phase::Stopped { len }
            | Phase::Playing { len, .. }
            | Phase::Overdubbing { len, .. } => Some(len),
        }
    }
}

/// What the audio thread reads: the phase and the gain it slews to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub phase: Phase,
    pub gain: f32,
}

impl State {
    pub const REST: State = State {
        phase: Phase::Empty,
        gain: 1.0,
    };

    /// The one transition: the state after `press` at `at`.
    #[must_use]
    pub fn press(self, at: Sample, press: Press) -> State {
        let gain = match press {
            Press::Gain(gain) => gain,
            Press::Record | Press::Stop | Press::Overdub | Press::Play => self.gain,
        };
        State {
            phase: self.phase.decide(at, press),
            gain,
        }
    }
}

/// What the log holds: a press that changed the state, or the length and name of the loop once it is sealed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decision {
    Press(Press),
    /// The loop that a recording or an overdub ended at this sample is `len` samples, and its samples are the blob
    /// `audio`.
    Length {
        len: NonZeroUsize,
        audio: Name,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub at: Sample,
    pub decision: Decision,
}

/// The decisions of a session in the order the writer received them, held as events in the Prodrome's in-memory
/// store. The only way in is [`Log::record`]; the only way out is [`Log::fold`].
pub struct Log {
    store: MemoryStore<Stored>,
    genesis: Name,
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

/// Every session starts at the same genesis, so that the same decisions make the same objects.
const NONCE: &str = "00000000000000000000000000000000";

impl Log {
    pub fn record(&mut self, entry: Entry) {
        self.store
            .append(stored(self.next, entry))
            .expect("an event of this schema always seals");
        self.next += 1;
    }

    /// The fold of the decisions in the order they were recorded.
    pub fn fold<A>(&self, init: A, step: impl FnMut(A, Entry) -> A) -> A {
        let held = self
            .store
            .held()
            .expect("a store in memory is always readable");
        held.folded
            .stream(&held.dag.key(&self.genesis), &SESSION.to_owned())
            .iter()
            .map(|stamp| stamp.event.body().entry)
            .fold(init, step)
    }

    #[must_use]
    pub fn entries(&self) -> Vec<Entry> {
        self.fold(Vec::new(), |mut entries, entry| {
            entries.push(entry);
            entries
        })
    }
}

/// The name of the loop's samples, once sealed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Audio {
    Unnamed,
    Named { len: NonZeroUsize, audio: Name },
}

/// What a log says: the state the audio thread has, and the blob that holds its loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Replica {
    pub state: State,
    pub audio: Audio,
}

impl Replica {
    pub const REST: Replica = Replica {
        state: State::REST,
        audio: Audio::Unnamed,
    };

    #[must_use]
    pub fn apply(self, Entry { at, decision }: Entry) -> Replica {
        match decision {
            Decision::Press(Press::Record) => Replica {
                state: self.state.press(at, Press::Record),
                audio: Audio::Unnamed,
            },
            Decision::Press(press) => Replica {
                state: self.state.press(at, press),
                ..self
            },
            Decision::Length { len, audio } => Replica {
                audio: Audio::Named { len, audio },
                ..self
            },
        }
    }

    /// The fold of the log from rest.
    #[must_use]
    pub fn fold(log: &Log) -> Replica {
        log.fold(Replica::REST, Replica::apply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The log answers what was recorded, in order, also when decisions print alike: the store keeps one event for
    /// one print, so each decision carries its number.
    #[test]
    fn decisions_that_print_alike_are_all_kept() {
        let at = Sample(5);
        let entries: Vec<Entry> = [
            Press::Record,
            Press::Stop,
            Press::Record,
            Press::Gain(0.5),
            Press::Gain(0.5),
        ]
        .into_iter()
        .map(|press| Entry {
            at,
            decision: Decision::Press(press),
        })
        .collect();
        let mut log = Log::default();
        for &entry in &entries {
            log.record(entry);
        }
        assert_eq!(log.entries(), entries);
    }
}
