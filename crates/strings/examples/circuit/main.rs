//! Writes the strings and hammers of all keys as one circuit, for the scene that times it: the module, the numbers of its strings, and
//! the strokes of each state of `states.rs`. `scripts/scene.sh keys` plays that scene, on the audio thread of a browser, beside the
//! looper's strings and body from `looper.rs`.
//!
//! ```sh
//! cargo run --release -p strings --example circuit DIRECTORY
//! ```

mod record;
mod states;

use std::path::Path;

use record::{ROWS, lay};
use states::{RATE, SECONDS, SPEED, State};
use strings::written::{Rings, Stringing, Tick, Tuning};
use strings::{Event, Finger, Key, Rate, Share};

fn main() {
    let to = std::env::args().nth(1).expect("the name of a directory");
    let keys: Vec<Key> = Key::all().collect();
    let keys: [Key; 88] = keys.try_into().expect("88 keys");
    let stringing = Stringing::<10_344, 236, 88>::new(keys).expect("the sizes of these");
    let compiled = stringing.struck(Rings::On).compile();
    let [sound, tuning] = &compiled.clocks[..] else {
        panic!("two clocks")
    };
    let rate = Rate::new(RATE).expect("a rate");
    let states = State::ALL.map(|state| {
        let name = match state {
            State::Rest => "at rest",
            State::Ten => "ten keys struck and held, the others damped",
            State::TenOpen => "ten keys struck and held, all open",
            State::TenBending => "ten keys held and each bent by its finger, the others damped",
            State::TenOpenBending => "ten keys held and each bent by its finger, all open",
            State::Once => "all struck once",
            State::Again => "all struck ten times a second",
            State::Fall => "all struck once a second, and all dampers fall at once",
            State::Bending => "all struck once, all open, and the bend of all never pauses",
        };
        let strokes: Vec<[usize; 2]> = state
            .strokes()
            .into_iter()
            .map(<[usize; 2]>::from)
            .collect();
        format!(r#"{{"name":"{name}","strokes":{strokes:?}}}"#)
    });
    let rows: Vec<usize> = tuning.inputs.rows.iter().map(|&(_, at, _)| at).collect();
    let rows: [usize; ROWS] = rows.try_into().expect("as many rows as arrays");
    // One record of numbers for each state, since the dampers differ.
    let numbers = State::ALL.map(|state| {
        let mut numbers = vec![0; tuning.inputs.size];
        let all = *stringing.tuner(rate, state.held(), state.pedal()).numbers();
        compiled.write::<Tuning, _>(all, &mut numbers);
        numbers
    });
    // The module of the tuner lays the numbers out by these rows. In these no row is all zeros: the dampers have begun to fall.
    let mut tuner = stringing.tuner(rate, [true; 88], Share::NONE);
    for key in Key::all() {
        tuner.hear(Event::Up {
            key,
            finger: Finger::ALL[0],
            slowness: Share::NONE,
        });
    }
    let (_, Tick::Others(&moving)) = tuner.next(1, [true; 88]) else {
        panic!("a piece begins")
    };
    let [mut written, mut laid] = [(); 2].map(|()| vec![0; tuning.inputs.size]);
    compiled.write::<Tuning, _>(moving, &mut written);
    lay(&moving, &rows, &mut laid);
    assert!(written == laid, "the rows are not those of the numbers");
    // The sample to hear comes out first, and then which keys sound.
    let [(_, heard, _), (_, sounds, _)] = sound.outputs.rows[..] else {
        panic!("two outputs")
    };
    let all = format!(
        r#"{{"plan":{{"remembers":{},"free":{},"takes":{},"gives":{},"heard":{heard}}},"sounds":{sounds},"rows":{rows:?},"rate":{RATE},"seconds":{SECONDS},"speed":{SPEED},"states":[{}]}}"#,
        compiled.state.len(),
        compiled.free,
        sound.inputs.size,
        sound.outputs.size,
        states.join(",")
    );
    println!(
        "a module of {} bytes, {} bytes of numbers, {} bytes at each sample",
        compiled.bytes.len(),
        tuning.inputs.size,
        sound.inputs.size
    );
    for (kind, bytes) in [
        ("wasm", &compiled.bytes),
        ("numbers", &numbers.concat()),
        ("json", &all.into_bytes()),
    ] {
        std::fs::write(Path::new(&to).join("all").with_extension(kind), bytes)
            .expect("the file is written");
    }
}
