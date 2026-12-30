//! What the hands do while the strings are timed. `ticks.mjs` does the same with the circuit, which has no dampers.

use strings::{Event, Finger, Hammer, Key, Performance, Player, Rate, Share, Speed};

pub const RATE: u32 = 48_000;
pub const SECONDS: usize = 5;
pub const SPEED: f32 = 2.0;
/// From one stroke of a key to its next, and from a key to the one above it.
const AGAIN: usize = 4_800;
const APART: usize = 50;

#[derive(Clone, Copy)]
pub enum State {
    Rest,
    Ten,
    Once,
    Again,
}

impl State {
    pub const ALL: [Self; 4] = [Self::Rest, Self::Ten, Self::Once, Self::Again];
}

/// The looper's strings and body in one of the states. The pedal keeps the dampers up where all keys are struck.
pub fn looper(state: State) -> Player {
    let hammer = Hammer::Flies(Speed::new(SPEED).expect("a speed"));
    let finger = |n| Finger::new(n).expect("a finger");
    let down = |key, finger| Event::Down {
        key,
        finger,
        hammer,
    };
    let keys = || Key::all().enumerate();
    let struck = |strokes: usize| {
        let pedal = std::iter::once((0, Event::Pedal(Share::ALL)));
        let strokes = (0..strokes).flat_map(|n| keys().map(move |(k, key)| (n, k, key)));
        let strokes = strokes.flat_map(|(n, k, key)| {
            let (at, finger) = (n * AGAIN + k * APART, finger(0));
            let slowness = Share::NONE;
            let up = Event::Up {
                key,
                finger,
                slowness,
            };
            [(at, down(key, finger)), (at + 1, up)]
        });
        pedal.chain(strokes).collect()
    };
    let events = match state {
        State::Rest => vec![],
        State::Ten => {
            let ten = keys().step_by(8).take(10).zip(0..);
            ten.map(|((_, key), n)| (0, down(key, finger(n)))).collect()
        }
        State::Once => struck(1),
        State::Again => struck(SECONDS * RATE as usize / AGAIN),
    };
    Player::new(Rate::new(RATE).expect("a rate"), &Performance::new(events))
}
