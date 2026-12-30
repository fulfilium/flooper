//! Writes the strings and hammers of all keys as one circuit, for the scene that times it: the module, the numbers of its strings, and
//! the strokes of each state of `states.rs`. `scripts/scene.sh keys` plays that scene, on the audio thread of a browser, beside the
//! looper's strings and body from `looper.rs`.
//!
//! ```sh
//! cargo run --release -p strings --example circuit DIRECTORY
//! ```

mod states;

use std::path::Path;

use states::{RATE, SECONDS, SPEED, State};
use strings::written::{Stringing, Tuning};
use strings::{Key, Rate};

fn main() {
    let to = std::env::args().nth(1).expect("the name of a directory");
    let keys: Vec<Key> = Key::all().collect();
    let keys = keys.try_into().expect("88 keys");
    let stringing = Stringing::<10_344, 236, 88>::new(keys).expect("the sizes of these");
    let compiled = stringing.struck().compile();
    let [sound, tuning] = &compiled.clocks[..] else {
        panic!("two clocks")
    };
    let mut numbers = vec![0; tuning.inputs.size];
    let rate = Rate::new(RATE).expect("a rate");
    compiled.write::<Tuning, _>(stringing.numbers(rate), &mut numbers);
    let states = State::ALL.map(|state| {
        let name = match state {
            State::Rest => "at rest",
            State::Ten => "ten keys struck and held, the others damped",
            State::TenOpen => "ten keys struck and held, all open",
            State::Once => "all struck once",
            State::Again => "all struck ten times a second",
        };
        let strokes: Vec<[usize; 2]> = state
            .strokes()
            .into_iter()
            .map(<[usize; 2]>::from)
            .collect();
        format!(r#"{{"name":"{name}","strokes":{strokes:?}}}"#)
    });
    // The one output is the sample to hear.
    let all = format!(
        r#"{{"plan":{{"remembers":{},"free":{},"takes":{},"gives":{},"heard":0}},"rate":{RATE},"seconds":{SECONDS},"speed":{SPEED},"states":[{}]}}"#,
        compiled.state.len(),
        compiled.free,
        sound.inputs.size,
        sound.outputs.size,
        states.join(",")
    );
    println!(
        "a module of {} bytes, {} bytes of numbers, {} bytes at each sample",
        compiled.bytes.len(),
        numbers.len(),
        sound.inputs.size
    );
    for (kind, bytes) in [
        ("wasm", &compiled.bytes),
        ("numbers", &numbers),
        ("json", &all.into_bytes()),
    ] {
        std::fs::write(Path::new(&to).join("all").with_extension(kind), bytes)
            .expect("the file is written");
    }
}
