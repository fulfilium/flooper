//! What the hands do while the strings are timed. The looper hears it all as events. The circuit hears the strokes, and the
//! numbers of the strings from the hands and the pedal.

#![allow(dead_code, reason = "each example takes its own part of the states")]

use strings::{Bend, Event, Finger, Hammer, Key, Share, Speed};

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
/// A bend goes from its middle up and down, this far, and is another one at each block of the page: the strings glide
/// towards it far longer than a block, so they are never still. The bend of all takes `SWING` blocks for a swing. Of the
/// ten fingers, each takes `QUICKER` blocks less than the one before it, so that no two move together.
const BENT: f32 = 2.0;
const BLOCK: usize = 128;
const SWING: usize = 375;
const QUICKER: usize = 20;

#[derive(Clone, Copy)]
pub enum State {
    Rest,
    Ten,
    /// The same while the pedal keeps the dampers up.
    TenOpen,
    /// `Ten`, while each of the ten fingers bends its key.
    TenBending,
    /// `TenOpen`, while they do.
    TenOpenBending,
    Once,
    Again,
    Fall,
    /// All struck once, while the bend of all moves.
    Bending,
}

impl State {
    pub const ALL: [Self; 9] = [
        Self::Rest,
        Self::Ten,
        Self::TenOpen,
        Self::TenBending,
        Self::TenOpenBending,
        Self::Once,
        Self::Again,
        Self::Fall,
        Self::Bending,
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
            Self::Ten | Self::TenOpen | Self::TenBending | Self::TenOpenBending => keys
                .clone()
                .step_by(8)
                .take(10)
                .map(|key| (0, key))
                .collect(),
            Self::Once | Self::Bending => all(1),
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
            Self::Rest | Self::Ten | Self::TenBending => Share::NONE,
            Self::TenOpen
            | Self::TenOpenBending
            | Self::Once
            | Self::Again
            | Self::Fall
            | Self::Bending => Share::ALL,
        }
    }

    /// The keys that are down before the first sample: those that are held all the time.
    pub fn held(self) -> [bool; 88] {
        let strokes = match self {
            Self::Rest | Self::Ten | Self::TenOpen | Self::TenBending | Self::TenOpenBending => {
                self.strokes()
            }
            Self::Once | Self::Again | Self::Fall | Self::Bending => vec![],
        };
        std::array::from_fn(|key| strokes.iter().any(|&(_, struck)| struck == key))
    }

    /// What the hands do, in the order of time. The ten keys are held, and every other key is let go as soon as it is struck.
    pub fn events(self) -> Vec<(usize, Event)> {
        let keys: Vec<Key> = Key::all().collect();
        let hammer = Hammer::Flies(Speed::new(SPEED).expect("a speed"));
        let finger = |n| Finger::ALL[n];
        let strokes = self.strokes().into_iter().zip(0..);
        let mut events: Vec<(usize, Event)> = match self {
            Self::Rest | Self::Ten | Self::TenOpen | Self::TenBending | Self::TenOpenBending => {
                strokes
                    .map(|((at, key), n)| {
                        let down = Event::Down {
                            key: keys[key],
                            finger: finger(n),
                            hammer,
                        };
                        (at, down)
                    })
                    .collect()
            }
            Self::Once | Self::Again | Self::Fall | Self::Bending => strokes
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
        match self {
            Self::TenBending | Self::TenOpenBending => {
                events.extend((0..self.strokes().len()).flat_map(|n| {
                    let finger = finger(n);
                    let bend = move |by| Event::Bend { finger, by };
                    swings(SWING - n * QUICKER, bend)
                }));
            }
            Self::Bending => events.extend(swings(SWING, Event::BendAll)),
            Self::Rest | Self::Ten | Self::TenOpen | Self::Once | Self::Again | Self::Fall => {}
        }
        events.sort_by_key(|&(at, _)| at);
        events
    }
}

/// A bend that swings up and down in `period` blocks for as long as a state is played, as the event that `bend` makes of it at
/// each block.
fn swings(period: usize, bend: impl Fn(Bend) -> Event) -> impl Iterator<Item = (usize, Event)> {
    (0..SECONDS * RATE as usize / BLOCK).map(move |n| {
        // A triangle.
        #[allow(clippy::cast_precision_loss, reason = "a count below a few hundred")]
        let turn = (n % period) as f32 / period as f32;
        let by = BENT * (1.0 - 4.0 * ((turn + 0.25).fract() - 0.5).abs());
        (n * BLOCK, bend(Bend::nearest(by)))
    })
}
