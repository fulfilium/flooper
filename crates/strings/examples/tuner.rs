//! The strings of all keys under the hands as a module, for the scene `web/e2e/keys.test.ts`: on the audio thread it gives the
//! circuit its numbers, out of the Rust's own strings, as the hands of one state of `circuit/states.rs` move the dampers. It
//! imports nothing.

#[path = "circuit/record.rs"]
mod record;
#[path = "circuit/states.rs"]
mod states;

use std::cell::RefCell;

use record::{ROWS, lay};
use states::{RATE, State};
use strings::written::{Stringing, Tick, Tuner};
use strings::{Event, Key, Rate};

struct Hands {
    tuner: Box<Tuner<10_344, 236, 88>>,
    events: Vec<(usize, Event)>,
    heard: usize,
    at: usize,
    rows: [usize; ROWS],
    record: Vec<u8>,
    /// A word for each key: not 0 where the circuit worked the key out in its last sample.
    sounded: [u32; 88],
}

thread_local! {
    static HANDS: RefCell<Option<Hands>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Hands) -> T) -> T {
    HANDS.with_borrow_mut(|hands| f(hands.as_mut().expect("begun")))
}

/// Begins one of the states of `State::ALL`, whose numbers are `size` bytes.
#[unsafe(no_mangle)]
pub extern "C" fn begin(state: usize, size: usize) {
    let state = State::ALL[state];
    let keys: Vec<Key> = Key::all().collect();
    let stringing = Stringing::new(keys.try_into().expect("88 keys")).expect("their sizes");
    let rate = Rate::new(RATE).expect("a rate");
    let tuner = Box::new(stringing.tuner(rate, state.held(), state.pedal()));
    HANDS.set(Some(Hands {
        tuner,
        events: state.events(),
        heard: 0,
        at: 0,
        rows: [0; ROWS],
        record: vec![0; size],
        sounded: [0; 88],
    }));
}

/// Says at which byte of the numbers the `n`th row begins.
#[unsafe(no_mangle)]
pub extern "C" fn row(n: usize, at: usize) {
    with(|hands| hands.rows[n] = at);
}

/// Where the numbers stand in memory.
#[unsafe(no_mangle)]
pub extern "C" fn numbers() -> *const u8 {
    with(|hands| hands.record.as_ptr())
}

/// Where the circuit's `sounds` of its last sample is to be copied.
#[unsafe(no_mangle)]
pub extern "C" fn sounded() -> *mut u8 {
    with(|hands| hands.sounded.as_mut_ptr().cast())
}

/// The next samples, at most `most`: four times how many they are, and then 0 for no tick of the numbers before the first of
/// them, 1 for a tick with the numbers as they are, and 2 for a tick with others.
#[unsafe(no_mangle)]
pub extern "C" fn next(most: i32) -> i32 {
    with(|hands| {
        while let Some(&(at, event)) = hands.events.get(hands.heard)
            && at <= hands.at
        {
            match event {
                Event::Down { key, finger, .. } => hands.tuner.down(key, finger),
                Event::Up {
                    key,
                    finger,
                    slowness,
                } => hands.tuner.up(key, finger, slowness),
                Event::Pedal(pedal) => hands.tuner.pedal(pedal),
                _ => unreachable!("a state has no other events"),
            }
            hands.heard += 1;
        }
        let to_event = hands
            .events
            .get(hands.heard)
            .map_or(usize::MAX, |&(at, _)| at - hands.at);
        let most = usize::try_from(most).expect("a count").min(to_event);
        let sounded = hands.sounded.map(|word| word != 0);
        let (samples, tick) = hands
            .tuner
            .next(u32::try_from(most).expect("a count"), sounded);
        let tick = match tick {
            Tick::No => 0,
            Tick::Again => 1,
            Tick::Others(numbers) => {
                lay(numbers, &hands.rows, &mut hands.record);
                2
            }
        };
        hands.at += samples as usize;
        i32::try_from(samples).expect("a count") * 4 + tick
    })
}
