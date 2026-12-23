//! What the log costs the thread that decides: the time and the allocations of one press, and of one fold, over a
//! minute of decisions, one every 0.7137 s.
//!
//! `cargo run --release -p flooper --example log_cost`

use std::hint::black_box;
use std::num::NonZeroU32;
use std::time::Instant;

use clocked::laws::{self, Counting};
use flooper::log::{Late, Log, Opened, Phase, Press, Rate, Sample, Session, Wall};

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

/// The samples between two presses.
const GAP: usize = 34_258;

/// The presses of a minute.
const PRESSES: usize = 84;

/// The minutes measured.
const MINUTES: usize = 200;

fn minute() -> Session {
    let mut session = Session::open(
        Log::default(),
        Opened {
            rate: Rate(NonZeroU32::new(48_000).unwrap()),
            began: Wall(0),
        },
        Late::NONE,
    );
    for (n, press) in SCRIPT.into_iter().cycle().take(PRESSES).enumerate() {
        black_box(session.press(Sample((n * GAP) as u64), press));
    }
    session
}

#[allow(clippy::cast_precision_loss)]
fn main() {
    let start = Instant::now();
    for _ in 0..MINUTES {
        black_box(minute());
    }
    let each = start.elapsed().as_secs_f64() * 1e6 / (MINUTES * PRESSES) as f64;
    let (session, made) = laws::allocations(minute);
    println!("a press: {each:.1} us, {} allocations", made / PRESSES);

    let start = Instant::now();
    for _ in 0..MINUTES {
        black_box(Phase::of(&session.log().runs()));
    }
    let each = start.elapsed().as_secs_f64() * 1e6 / MINUTES as f64;
    println!("the fold of {PRESSES} presses: {each:.1} us");
}
