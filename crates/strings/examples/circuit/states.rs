//! What the hands do while the strings are timed. The looper hears it all as events. The circuit hears the strokes, and the
//! numbers of the strings from the hands and the pedal.

#![allow(dead_code, reason = "each example takes its own part of the states")]

use strings::{Event, Finger, Hammer, Key, Share, Speed};

pub const RATE: u32 = 48_000;
/// How long each state is played at each of its turns.
pub const SECONDS: usize = 10;
pub const SPEED: f32 = 2.0;
/// From one stroke of a key to its next, and from a key to the one above it.
const AGAIN: usize = 4_800;
const APART: usize = 50;
/// All keys are struck in one sample, held by the pedal, and in the middle of this time all their dampers fall in one.
const FALL: usize = 375 * 128;
const UP: usize = 200 * 128;

#[derive(Clone, Copy)]
pub enum State {
    Rest,
    Ten,
    /// The same while the pedal keeps the dampers up.
    TenOpen,
    Once,
    Again,
    Fall,
}

impl State {
    pub const ALL: [Self; 6] = [
        Self::Rest,
        Self::Ten,
        Self::TenOpen,
        Self::Once,
        Self::Again,
        Self::Fall,
    ];

    /// Each stroke in the order of time: its sample, and its key, counted from the lowest.
    pub fn strokes(self) -> Vec<(usize, usize)> {
        let keys = 0..Key::all().count();
        let all = |times: usize| {
            let each = (0..times).flat_map(|n| keys.clone().map(move |key| (n, key)));
            each.map(|(n, key)| (n * AGAIN + key * APART, key))
                .collect()
        };
        match self {
            Self::Rest => vec![],
            Self::Ten | Self::TenOpen => keys
                .clone()
                .step_by(8)
                .take(10)
                .map(|key| (0, key))
                .collect(),
            Self::Once => all(1),
            Self::Again => all(SECONDS * RATE as usize / AGAIN),
            Self::Fall => {
                let strokes = (0..SECONDS * RATE as usize / FALL).map(|n| n * FALL);
                let each = strokes.flat_map(|at| keys.clone().map(move |key| (at, key)));
                each.collect()
            }
        }
    }

    /// Where the pedal is before the first sample.
    pub fn pedal(self) -> Share {
        match self {
            Self::Rest | Self::Ten => Share::NONE,
            Self::TenOpen | Self::Once | Self::Again | Self::Fall => Share::ALL,
        }
    }

    /// The keys that are down before the first sample: those that are held all the time.
    pub fn held(self) -> [bool; 88] {
        let strokes = match self {
            Self::Rest | Self::Ten | Self::TenOpen => self.strokes(),
            Self::Once | Self::Again | Self::Fall => vec![],
        };
        std::array::from_fn(|key| strokes.iter().any(|&(_, struck)| struck == key))
    }

    /// What the hands do, in the order of time. The ten keys are held, and every other key is let go as soon as it is struck.
    pub fn events(self) -> Vec<(usize, Event)> {
        let keys: Vec<Key> = Key::all().collect();
        let hammer = Hammer::Flies(Speed::new(SPEED).expect("a speed"));
        let finger = |n| Finger::new(n).expect("a finger");
        let strokes = self.strokes().into_iter().zip(0..);
        let mut events: Vec<(usize, Event)> = match self {
            Self::Rest | Self::Ten | Self::TenOpen => strokes
                .map(|((at, key), n)| {
                    let down = Event::Down {
                        key: keys[key],
                        finger: finger(n),
                        hammer,
                    };
                    (at, down)
                })
                .collect(),
            Self::Once | Self::Again | Self::Fall => strokes
                .flat_map(|((at, key), _)| {
                    let (key, finger, slowness) = (keys[key], finger(0), Share::NONE);
                    let down = Event::Down {
                        key,
                        finger,
                        hammer,
                    };
                    let up = Event::Up {
                        key,
                        finger,
                        slowness,
                    };
                    [(at, down), (at + 1, up)]
                })
                .collect(),
        };
        if matches!(self, Self::Fall) {
            let pedals = (0..SECONDS * RATE as usize / FALL).flat_map(|n| {
                [
                    (n * FALL, Event::Pedal(Share::ALL)),
                    (n * FALL + UP, Event::Pedal(Share::NONE)),
                ]
            });
            events.extend(pedals);
        }
        events.sort_by_key(|&(at, _)| at);
        events
    }
}
