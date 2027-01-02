//! What a block costs with many circles: the time in which 1, 8 and 32 of today's tapes, each of its own length and with a
//! layer on it, are read and added.
//!
//! `cargo run --release -p flooper --example circles`

use std::hint::black_box;
use std::num::NonZeroUsize;
use std::time::Instant;

use flooper::log::{Both, Last, Late, Loop, Sample, Source};
use flooper::tape::{Layer, Tape};

const BLOCK: u64 = 128;
/// A minute of sound.
const BLOCKS: u64 = 48_000 * 60 / BLOCK;
/// A cycle of two seconds.
const CYCLE: usize = 96_000;
/// The lengths that the circles have, in twelfths of the cycle.
const LENGTHS: [usize; 8] = [3, 4, 6, 12, 24, 36, 48, 96];
const SOURCE: Source = Source::Microphone(Late::NONE);

#[allow(clippy::cast_precision_loss)]
fn sound(n: u64) -> Both<f32> {
    Both {
        microphone: (n as f32 * 0.03).sin() / 64.0,
        strings: 0.0,
    }
}

/// A circle with its first turn and a layer, and no work left to do on it.
fn circle(twelfths: usize) -> (Loop, Tape) {
    let len = NonZeroUsize::new(CYCLE * twelfths / 12).expect("a length");
    let mut tape = Tape::default();
    let turns = |n: u64| Sample(n * len.get() as u64);
    let layer = |turn| Layer {
        from: turns(0),
        len,
        since: turns(turn),
        until: Some(turns(turn + 1)),
        source: SOURCE,
    };
    let first = Loop {
        len,
        last: Last::First,
        source: SOURCE,
    };
    tape.begin(layer(0), None, turns(0));
    (0..turns(1).0).for_each(|n| tape.write(Sample(n), sound(n)));
    tape.begin(layer(1), Some(first), turns(1));
    (turns(1).0..turns(2).0 + 48_000).for_each(|n| tape.write(Sample(n), sound(n)));
    let layered = Loop {
        last: Last::Layer,
        ..first
    };
    (layered, tape)
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn main() {
    for many in [1, 8, 32] {
        let circles: Vec<_> = (0..many)
            .map(|n| circle(LENGTHS[n % LENGTHS.len()]))
            .collect();
        let mut blocks = Vec::with_capacity(BLOCKS as usize);
        for block in 0..BLOCKS {
            let start = Instant::now();
            for n in block * BLOCK..(block + 1) * BLOCK {
                let sum = circles.iter().fold(0_i32, |sum, (looped, tape)| {
                    let place = (n % looped.len.get() as u64) as usize;
                    sum.wrapping_add(tape.read(*looped, place))
                });
                black_box(sum);
            }
            blocks.push(start.elapsed().as_secs_f64() * 1e6);
        }
        blocks.sort_by(f64::total_cmp);
        let at = |part: f64| blocks[((BLOCKS - 1) as f64 * part) as usize];
        println!(
            "{many:2} circles: a block takes {:.1} us, 999 of 1,000 take less than {:.1} us, of {:.0} us",
            at(0.5),
            at(0.999),
            BLOCK as f64 / 48_000.0 * 1e6,
        );
    }
}
