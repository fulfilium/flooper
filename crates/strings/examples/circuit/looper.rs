//! The looper's strings and body as a module that the scene `web/e2e/keys.test.ts` times. It imports nothing.

mod states;

use std::cell::RefCell;

use states::{RATE, State};
use strings::{Event, Performance, Player, Rate};

thread_local! {
    static PLAYER: RefCell<Player> = RefCell::new(looper(State::Rest));
}

/// The looper's strings and body in one of the states.
fn looper(state: State) -> Player {
    let pedal = (0, Event::Pedal(state.pedal()));
    let events = std::iter::once(pedal).chain(state.events()).collect();
    Player::new(Rate::new(RATE).expect("a rate"), &Performance::new(events))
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
