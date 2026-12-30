//! The looper's strings and body as a module that the scene `web/e2e/keys.test.ts` times. It imports nothing.

mod states;

use std::cell::RefCell;

use states::{RATE, SPEED, State};
use strings::{Event, Finger, Hammer, Key, Performance, Player, Rate, Share, Speed};

thread_local! {
    static PLAYER: RefCell<Player> = RefCell::new(looper(State::Rest));
}

/// The looper's strings and body in one of the states.
fn looper(state: State) -> Player {
    let hammer = Hammer::Flies(Speed::new(SPEED).expect("a speed"));
    let finger = |n| Finger::new(n).expect("a finger");
    let down = |key, finger| Event::Down {
        key,
        finger,
        hammer,
    };
    let keys: Vec<Key> = Key::all().collect();
    let strokes = state.strokes().into_iter().map(|(at, key)| (at, keys[key]));
    let pedal = pedal(state).then_some((0, Event::Pedal(Share::ALL)));
    let strokes: Vec<_> = match state {
        State::Rest | State::Ten | State::TenOpen => strokes
            .zip(0..)
            .map(|((at, key), n)| (at, down(key, finger(n))))
            .collect(),
        State::Once | State::Again => strokes
            .flat_map(|(at, key)| {
                let (finger, slowness) = (finger(0), Share::NONE);
                let up = Event::Up {
                    key,
                    finger,
                    slowness,
                };
                [(at, down(key, finger)), (at + 1, up)]
            })
            .collect(),
    };
    let events = pedal.into_iter().chain(strokes).collect();
    Player::new(Rate::new(RATE).expect("a rate"), &Performance::new(events))
}

/// Whether the pedal keeps the dampers up.
fn pedal(state: State) -> bool {
    match state {
        State::Rest | State::Ten => false,
        State::TenOpen | State::Once | State::Again => true,
    }
}

/// Begins one of the states of `State::ALL`.
#[unsafe(no_mangle)]
pub extern "C" fn begin(state: usize) {
    PLAYER.set(looper(State::ALL[state]));
}

/// Makes the next 128 samples, and answers one of them, so that the work is not left out.
#[unsafe(no_mangle)]
pub extern "C" fn block() -> f32 {
    let mut out = [[0.0; 2]; 128];
    PLAYER.with_borrow_mut(|player| player.block(&mut out));
    out[127][0]
}
