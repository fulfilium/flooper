//! The loop as a device keeps it. A set of the device has the pieces of the tapes, and last the [`Head`], which names them:
//! a set without a head that finds its pieces was not written to its end, and holds no loop.

use std::collections::BTreeMap;

use flooper::log::{Log, Loop, Phase, Rate};
use flooper::ring::Ring;
use flooper::tape::pieces;
use prodrome_json::FromJson;
use prosopon::{Device, Named, Thing};
use serde::Serialize;

/// What is written last.
#[derive(Clone, Serialize, FromJson)]
struct Head {
    /// Greater than that of every loop kept before.
    turn: u32,
    /// The decisions that the loop rests on, as [`Log::prints`] has them.
    events: Vec<String>,
    /// The names of the pieces, in the order of [`pieces`].
    pieces: Vec<String>,
}

/// The name under which a set has `thing`.
fn name(thing: &Thing) -> Option<String> {
    let named = serde_json::to_value(Named::from(thing)).ok()?;
    Some(named.get("name")?.as_str()?.to_owned())
}

/// What the page's script hands to the device: the thing with its name, as JSON.
fn named(thing: &Thing) -> Option<String> {
    serde_json::to_string(&Named::from(thing)).ok()
}

/// A loop on its way to a set.
#[derive(Clone, Default)]
pub struct Copy {
    turn: u32,
    pieces: Vec<String>,
}

impl Copy {
    /// The next loop to keep.
    #[must_use]
    pub fn next(&self) -> Copy {
        Copy {
            turn: self.turn + 1,
            pieces: Vec::new(),
        }
    }

    pub fn piece(&mut self, samples: Vec<u8>) -> Option<String> {
        let thing = Thing::from(samples);
        self.pieces.push(name(&thing)?);
        named(&thing)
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

/// What was kept last.
pub enum Found {
    /// No loop, or one that was cleared. These sets have a head and are to be forgotten in this order: an older loop goes first,
    /// for it would be found if the head that cleared the last one went before it.
    Cleared(Vec<usize>),
    Loop(Box<Held>),
}

/// The loop that a device holds.
pub struct Held {
    /// Which of the sets has it.
    pub set: usize,
    pub copy: Copy,
    pub log: Log,
    pub rate: Rate,
    pub looped: Loop,
    /// The pieces one after the other.
    pub samples: Vec<u8>,
}

impl Found {
    /// A set without a head that finds its pieces is not told of: another tab may be writing to it.
    #[must_use]
    pub fn of(sets: &[Device]) -> Found {
        let mut heads: Vec<(usize, Head, Vec<u8>)> = sets
            .iter()
            .enumerate()
            .flat_map(|(set, device)| {
                let things: BTreeMap<String, &Thing> = device
                    .things()
                    .iter()
                    .filter_map(|thing| Some((name(thing)?, thing)))
                    .collect();
                let heads: Vec<(usize, Head, Vec<u8>)> = device
                    .things()
                    .iter()
                    .filter_map(|thing| {
                        let head: Head = prodrome_json::from_slice(thing.bytes()).ok()?;
                        let pieces: Option<Vec<&[u8]>> = head
                            .pieces
                            .iter()
                            .map(|name| things.get(name).map(|thing| thing.bytes()))
                            .collect();
                        Some((set, head, pieces?.concat()))
                    })
                    .collect();
                heads
            })
            .collect();
        heads.sort_by_key(|(_, head, _)| (head.turn, head.events.len()));
        let mut cleared: Vec<usize> = heads.iter().map(|(set, ..)| *set).collect();
        cleared.dedup();
        heads
            .pop()
            .and_then(Held::of)
            .map_or(Found::Cleared(cleared), |held| Found::Loop(Box::new(held)))
    }
}

impl Held {
    /// The loop of this head, unless it was cleared.
    fn of((set, head, samples): (usize, Head, Vec<u8>)) -> Option<Held> {
        let Head {
            turn,
            events,
            pieces,
        } = head;
        let log = Log::parse(&events)?;
        let runs = log.runs();
        Some(Held {
            set,
            copy: Copy { turn, pieces },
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
        /// However far a write of the second loop came, and in whatever order the things are told, the device holds a whole
        /// loop: the second when its head is there, else the first.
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
            let sets = [first, second].map(|things| Device::Clearable { things });
            let Found::Loop(held) = Found::of(&sets) else { panic!("a loop is there") };
            prop_assert_eq!(held.set, usize::from(whole));
            prop_assert_eq!(held.looped.len.get(), if whole { 20_000 } else { 10_000 });
            let starts: Vec<u8> = held.samples.chunks(57_600).map(|piece| piece[0]).collect();
            prop_assert_eq!(starts, if whole { vec![5, 6, 7, 8] } else { vec![1, 2] });
        }
    }

    /// The page can end before it forgets the loop before. A clear is then the last word on both, and the older goes first.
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
        let on_its_way = vec![second[0].clone()];
        let forgets =
            |sets: [&Vec<Thing>; 2]| match Found::of(&sets.map(|things| Device::Clearable {
                things: things.clone(),
            })) {
                Found::Cleared(sets) => sets,
                Found::Loop(_) => panic!("it was cleared"),
            };
        assert_eq!(forgets([&first, &second]), [0, 1]);
        assert_eq!(forgets([&second, &first]), [1, 0]);
        assert_eq!(forgets([&second, &on_its_way]), [0]);
        assert_eq!(forgets([&on_its_way, &Vec::new()]), [0; 0]);
    }
}
