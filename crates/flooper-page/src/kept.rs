//! The loop as a device keeps it: one root, a [`Head`], on the pieces of the tapes that it names. A keep replaces the root,
//! so the device has a loop whole or not at all. In the place of a loop that was cleared stands a head on nothing. Two tabs that keep at once can leave two roots, and the greater head holds.

use std::collections::BTreeMap;

use flooper::log::{Log, Loop, Phase, Rate};
use flooper::ring::Ring;
use flooper::tape::pieces;
use prodrome_json::FromJson;
use prosopon::{Name, Named, Root, Thing};
use serde::Serialize;
use viewtree::Whose;

/// What the pieces hang on.
#[derive(Serialize, FromJson)]
struct Head {
    /// Greater than that of every loop kept before.
    turn: u32,
    /// The decisions that the loop rests on, as [`Log::prints`] has them.
    events: Vec<String>,
    /// The names of the pieces, in the order of [`pieces`].
    pieces: Vec<Name>,
}

/// What the page's script hands to the device: the thing with its name, as JSON.
fn named(thing: &Thing) -> Option<String> {
    serde_json::to_string(&Named::from(thing)).ok()
}

/// A loop on its way to the device.
#[derive(Clone, Default)]
pub struct Copy {
    turn: u32,
    pieces: Vec<Name>,
}

impl Copy {
    /// The next loop to keep, of which nothing is read yet.
    #[must_use]
    pub fn next(&self) -> Copy {
        Copy {
            turn: self.turn + 1,
            pieces: Vec::new(),
        }
    }

    pub fn piece(&mut self, samples: Vec<u8>) -> Option<String> {
        let thing = Thing::from(samples);
        self.pieces.push(thing.name());
        named(&thing)
    }

    /// The names of the pieces, as JSON: a root may rest on what the device already holds.
    #[must_use]
    pub fn pieces(&self) -> Option<String> {
        serde_json::to_string(&self.pieces).ok()
    }

    #[must_use]
    pub fn head(&self, events: Vec<String>) -> Option<String> {
        let head = Head {
            turn: self.turn,
            events,
            pieces: self.pieces.clone(),
        };
        named(&Thing::from(serde_json::to_string(&head).ok()?))
    }
}

/// What the things of a device hold.
pub struct Found {
    /// The names of all heads, which the next keep replaces.
    pub roots: Vec<Name>,
    /// The greatest head, which the next loop to keep has to come after, also when it was cleared.
    pub copy: Copy,
    /// The greatest head whose pieces are all there, on them.
    pub root: Option<Root>,
    /// The loop of that root, unless it was cleared.
    pub held: Option<Held>,
    /// The head on nothing that takes the place of all heads when their loop was cleared. There is none where there is no head, or
    /// where such a head stands alone.
    pub over: Option<String>,
}

/// The loop that a device holds.
pub struct Held {
    pub log: Log,
    pub rate: Rate,
    pub looped: Loop,
    /// The pieces one after the other.
    pub samples: Vec<u8>,
}

impl Found {
    #[must_use]
    pub fn of(things: &[Thing]) -> Found {
        let by_name: BTreeMap<Name, &Thing> =
            things.iter().map(|thing| (thing.name(), thing)).collect();
        let mut heads: Vec<(Head, &Thing)> = by_name
            .values()
            .filter_map(|&thing| Some((prodrome_json::from_slice(thing.bytes()).ok()?, thing)))
            .collect();
        heads.sort_by_key(|(head, _): &(Head, _)| (head.turn, head.events.len()));
        let over = match &heads[..] {
            [] => None,
            [(only, _)] if only.events.is_empty() => None,
            [.., (last, _)] => Copy {
                turn: last.turn + 1,
                pieces: Vec::new(),
            }
            .head(Vec::new()),
        };
        let roots = heads.iter().map(|(_, thing)| thing.name()).collect();
        let copy = heads.last().map_or_else(Copy::default, |(head, _)| Copy {
            turn: head.turn,
            pieces: head.pieces.clone(),
        });
        let whole = heads.into_iter().rev().find_map(|(head, thing)| {
            let rests: Option<Vec<Thing>> = head
                .pieces
                .iter()
                .map(|name| by_name.get(name).map(|&piece| piece.clone()))
                .collect();
            let root = Root {
                rests: rests?,
                ..Root::of(Whose::Person, thing.clone())
            };
            Some((head.events, root))
        });
        let held = whole.as_ref().and_then(|(events, root)| {
            let samples = root.rests.iter().flat_map(Thing::bytes).copied().collect();
            Held::of(events, samples)
        });
        let root = whole.map(|(_, root)| root);
        Found {
            roots,
            copy,
            root,
            held,
            over,
        }
    }
}

impl Held {
    /// The loop that rests on these decisions, unless it was cleared.
    fn of(events: &[String], samples: Vec<u8>) -> Option<Held> {
        let log = Log::parse(events)?;
        let runs = log.runs();
        Some(Held {
            rate: runs.last()?.opened.rate,
            looped: Phase::of(&runs).reopened().looped()?,
            log,
            samples,
        })
    }

    /// The pieces' places on the tapes.
    #[must_use]
    pub fn places(&self) -> Vec<u32> {
        pieces(self.looped.len)
    }

    #[must_use]
    pub fn ring(&self) -> Ring {
        let (under, last) = self.samples.split_at(self.samples.len() / 2);
        let steps = |tape: &[u8]| -> Vec<i32> {
            let (steps, _) = tape.as_chunks();
            let steps = steps.iter().copied().map(i32::from_le_bytes);
            steps.take(self.looped.len.get()).collect()
        };
        Ring::kept(self.looped, &steps(under), &steps(last))
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use flooper::log::{Late, Opened, Press, Sample, Session, Wall};
    use proptest::prelude::*;

    use super::*;

    /// The bytes that a script was handed.
    fn thing(named: &str) -> Thing {
        let named: serde_json::Value = serde_json::from_str(named).unwrap();
        let bytes = STANDARD.decode(named["thing"].as_str().unwrap()).unwrap();
        Thing::from(bytes)
    }

    fn session(len: u64) -> Session {
        let opened = Opened {
            rate: Rate(NonZeroU32::new(44_100).unwrap()),
            began: Wall(0),
        };
        let mut session = Session::open(Log::default(), opened, Late::NONE);
        let _ = session.press(Sample(1_000), Press::Record);
        let _ = session.press(Sample(1_000 + len), Press::Play);
        session
    }

    proptest! {
        /// However many things of a second loop are beside those of the first, and in whatever order they are told, a whole
        /// loop is found: the second when its head and pieces are there, else the first. An old set can hold such a part.
        #[test]
        fn a_loop_is_held_whole_or_the_one_before_is(done in 0_usize..6, turned in 0_usize..6) {
            let kept = |copy: &mut Copy, len: u64, fill: u8| -> Vec<Thing> {
                let count = pieces(usize::try_from(len).unwrap().try_into().unwrap()).len();
                let mut things: Vec<String> = (0..count)
                    .map(|n| copy.piece(vec![fill + u8::try_from(n).unwrap(); 57_600]).unwrap())
                    .collect();
                things.push(copy.head(session(len).log().prints()).unwrap());
                things.iter().map(|named| thing(named)).collect()
            };
            let mut one = Copy::default().next();
            let first = kept(&mut one, 10_000, 1);
            let mut second = kept(&mut one.next(), 20_000, 5);
            prop_assert_eq!(second.len(), 5);
            second.truncate(done);
            let whole = done >= 5;
            let turned = turned.min(second.len());
            second.rotate_left(turned);
            let held = Found::of(&[first, second].concat()).held.unwrap();
            prop_assert_eq!(held.looped.len.get(), if whole { 20_000 } else { 10_000 });
            let starts: Vec<u8> = held.samples.chunks(57_600).map(|piece| piece[0]).collect();
            prop_assert_eq!(starts, if whole { vec![5, 6, 7, 8] } else { vec![1, 2] });
        }
    }

    /// Where the head of a loop that was cleared stands beside the older one, the clear is the last word, and what is kept
    /// next comes after it.
    #[test]
    fn a_loop_that_was_cleared_brings_back_no_older_one() {
        let kept = |copy: &mut Copy, session: &Session| -> Vec<Thing> {
            let piece = copy.piece(vec![1; 57_600]).unwrap();
            let head = copy.head(session.log().prints()).unwrap();
            vec![thing(&piece), thing(&head)]
        };
        let mut one = Copy::default().next();
        let first = kept(&mut one, &session(10_000));
        let mut cleared = session(10_000);
        let _ = cleared.press(Sample(20_000), Press::Stop);
        let _ = cleared.press(Sample(30_000), Press::Clear);
        let second = kept(&mut one.next(), &cleared);
        for things in [[&first, &second], [&second, &first]] {
            let found = Found::of(&things.map(Vec::clone).concat());
            assert!(found.held.is_none());
            assert_eq!(found.root.map(|root| root.thing), Some(second[1].clone()));
            assert_eq!(found.roots.len(), 2);
        }
        let next = kept(&mut Found::of(&second).copy.next(), &session(10_000));
        assert!(
            Found::of(&[second.clone(), next.clone()].concat())
                .held
                .is_some()
        );

        // The head on nothing outlasts both, is written once, and a loop that another tab keeps at the same time holds.
        let over = [thing(
            &Found::of(&[first.clone(), second].concat()).over.unwrap(),
        )];
        let alone = Found::of(&over);
        assert!(alone.held.is_none() && alone.over.is_none());
        assert!(Found::of(&[&first[..], &over].concat()).held.is_none());
        assert!(Found::of(&[&next[..], &over].concat()).held.is_some());
        assert!(Found::of(&[]).over.is_none());
    }
}
