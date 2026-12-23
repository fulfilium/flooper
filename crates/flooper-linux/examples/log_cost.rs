//! What the log costs: the time and the allocations of one append, and of one fold, over a minute of decisions made
//! as `measure` makes them: a press every 0.7137 s, and the length of the loop named after each stop.
//!
//! `cargo run --release -p flooper-linux --example log_cost`

use std::hint::black_box;
use std::num::NonZeroUsize;
use std::time::Instant;

use clocked::laws::{self, Counting};
use flooper::blob::name_of;
use flooper::clocks::RATE;
use flooper::log::{Decision, Entry, Log, Press, Replica, Sample};

#[global_allocator]
static COUNTING: Counting = Counting;

const SCRIPT: [Press; 6] = [
    Press::Record,
    Press::Stop,
    Press::Play,
    Press::Overdub,
    Press::Play,
    Press::Stop,
];

const GAP: f64 = 0.7137;

/// A minute of decisions, in the order the writer receives them.
fn minute() -> Vec<Entry> {
    let audio = name_of(&[0.0; 16]);
    let len = NonZeroUsize::new(48_000).expect("a length");
    let mut entries = Vec::new();
    for (n, press) in SCRIPT.iter().cycle().enumerate() {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let seconds = n as f64 * GAP;
        if seconds >= 60.0 {
            break;
        }
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        let at = Sample((seconds * f64::from(RATE)) as u64);
        entries.push(Entry {
            at,
            decision: Decision::Press(*press),
        });
        if *press == Press::Stop {
            entries.push(Entry {
                at,
                decision: Decision::Length { len, audio },
            });
        }
    }
    entries
}

#[allow(clippy::cast_precision_loss)]
fn main() {
    const MINUTES: u32 = 200;
    let entries = minute();
    let (mut append, mut appended) = (0.0, 0);
    let mut log = Log::default();
    for _ in 0..MINUTES {
        log = Log::default();
        let start = Instant::now();
        let ((), made) = laws::allocations(|| {
            for &entry in &entries {
                log.record(entry);
            }
        });
        append += start.elapsed().as_secs_f64();
        appended = made;
    }
    let n = entries.len();
    let per = |seconds: f64, count: usize| seconds * 1e9 / f64::from(MINUTES) / count as f64;
    println!(
        "append: {:.0} ns each over {n} decisions, {:.1} allocations each",
        per(append, n),
        appended as f64 / n as f64
    );

    let start = Instant::now();
    let mut folded = Replica::REST;
    for _ in 0..MINUTES {
        folded = black_box(Replica::fold(black_box(&log)));
    }
    let (_, made) = laws::allocations(|| black_box(Replica::fold(black_box(&log))));
    println!(
        "fold of {n} decisions: {:.1} us, {made} allocations; the state is {:?}",
        start.elapsed().as_secs_f64() * 1e6 / f64::from(MINUTES),
        folded.state.phase
    );
}
