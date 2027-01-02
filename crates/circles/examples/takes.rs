//! How long a block of 128 samples takes for one circle of so many pieces of tape (`docs/circles.md`).

use std::time::Instant;

use circles::player::Player;
use circles::set::{Circles, Deed, Nth, Press, Pressed};
use circles::tape::Played;
use circles::{RATE, Sample};

const BLOCK: usize = 128;
const BLOCKS: usize = 4_000;

/// A second of samples, round and round.
struct Round(Vec<i32>);

impl Played for Round {
    fn at(&self, n: Sample) -> i32 {
        let len = Sample::try_from(self.0.len()).expect("a second");
        self.0[usize::try_from(n.rem_euclid(len)).expect("in the second")]
    }
}

fn main() {
    let round = Round((0..48_000).map(|n| (n % 977) << 12).collect());
    let len = RATE / 2;
    for pieces in [1, 16, 64, 256, 1024] {
        let mut circles = Circles::new(Sample::MAX / 2);
        let mut press = |press, at| circles.press(Pressed { at, press });
        press(Press::New, 0);
        press(Press::Finish, len);
        let mut at = len;
        for _ in 1..pieces {
            press(Press::One(Nth(0), Deed::Layer), at + len);
            at += 2 * len;
            press(Press::Finish, at);
        }
        let mut sounds = Player::new(circles);
        let mut out = [0; BLOCK];
        let mut times: Vec<f64> = (at + len..)
            .step_by(BLOCK)
            .take(BLOCKS)
            .map(|from| {
                let started = Instant::now();
                sounds.block(from, &round, &mut out);
                std::hint::black_box(&out);
                started.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / 4_000.0;
        let most = times[BLOCKS * 999 / 1000];
        println!("{pieces}: a block takes {mean:.0} µs, 999 of 1,000 less than {most:.0} µs");
    }
}
