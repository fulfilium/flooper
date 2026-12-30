//! What the strings and hammers cost as one circuit: writes the module of the A below middle C and that of all keys, with
//! their inputs, for `ticks.mjs` beside this file, which times them. Beside them it times the looper's strings and body as
//! WebAssembly, from `looper.rs`, and this program times those as a processor's own code.
//!
//! ```sh
//! cargo run --release -p strings --example circuit DIRECTORY
//! cargo build --profile wasm-release --target wasm32-unknown-unknown -p strings --example looper
//! node crates/strings/examples/circuit/ticks.mjs DIRECTORY target/wasm32-unknown-unknown/wasm-release/examples/looper.wasm
//! ```

// Times and counts of blocks, far below what the types hold.
#![allow(clippy::cast_precision_loss)]

mod states;

use std::path::Path;
use std::time::Instant;

use states::{RATE, SECONDS, SPEED, State, looper};
use strings::written::{Sound, Stringing, Tuning};
use strings::{Key, Rate};

const BLOCK: usize = 128;

/// The module, the numbers of the strings, what goes in at a sample at rest and with each hammer thrown, and the sizes.
fn write<const PLACES: usize, const STRINGS: usize, const KEYS: usize>(
    to: &Path,
    name: &str,
    keys: [Key; KEYS],
    rate: Rate,
) {
    let stringing = Stringing::<PLACES, STRINGS, KEYS>::new(keys).expect("the sizes of these");
    let compiled = stringing.struck().compile();
    let mut numbers = vec![0; compiled.clocks[1].inputs.size];
    compiled.write::<Tuning, _>(stringing.numbers(rate), &mut numbers);
    let record = |speed: f64| {
        let mut record = vec![0; compiled.clocks[0].inputs.size];
        compiled.write::<Sound, _>([speed; KEYS], &mut record);
        record
    };
    let sizes = format!(
        r#"{{"free":{},"gives":{},"keys":{KEYS}}}"#,
        compiled.free, compiled.clocks[0].outputs.size
    );
    println!("{name}: a module of {} bytes", compiled.bytes.len());
    for (kind, bytes) in [
        ("wasm", &compiled.bytes),
        ("numbers", &numbers),
        ("rest", &record(0.0)),
        ("struck", &record(f64::from(SPEED))),
        ("json", &sizes.into_bytes()),
    ] {
        std::fs::write(to.join(name).with_extension(kind), bytes).expect("the file is written");
    }
}

fn time(state: State) {
    let mut player = looper(state);
    let mut out = [[0.0; 2]; BLOCK];
    let blocks = SECONDS * RATE as usize / BLOCK;
    let mut times: Vec<f64> = (0..blocks)
        .map(|_| {
            let from = Instant::now();
            player.block(&mut out);
            from.elapsed().as_secs_f64() * 1e6 / BLOCK as f64
        })
        .collect();
    times.sort_by(f64::total_cmp);
    let words = match state {
        State::Rest => "at rest",
        State::Ten => "ten keys struck and held",
        State::Once => "all struck once",
        State::Again => "all struck ten times a second",
    };
    println!(
        "the looper as own code, {words}: {:.2} us a sample, the worst block {:.2}",
        times[blocks / 2],
        times[blocks - 1]
    );
}

fn main() {
    let to = std::env::args().nth(1).expect("the name of a directory");
    let rate = Rate::new(RATE).expect("a rate");
    let keys: Vec<Key> = Key::all().collect();
    write::<120, 3, 1>(to.as_ref(), "one", [Key::A3], rate);
    let all = keys.try_into().expect("88 keys");
    write::<10_344, 236, 88>(to.as_ref(), "all", all, rate);
    State::ALL.into_iter().for_each(time);
}
