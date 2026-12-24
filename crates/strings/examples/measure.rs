//! What the strings cost: the hard performance, block by block; a block in which every string rings and one at rest; the way
//! to silence, where numbers get small; and the same modes through `Pool` as it stands. `scripts/scene.sh strings` measures
//! the first in Chromium.
//!
//! `cargo run --release -p strings --example measure`

// Times and counts of blocks, far below what the types hold.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use std::hint::black_box;
use std::time::Instant;

use clocked::{Pool, Readout, Runner};
use strings::{
    Event, Finger, Hammer, Key, Mode, Offline, Performance, Player, Rate, Share, Speed, hard,
};

const RATE: u32 = 48_000;
const BLOCK: usize = 128;
/// Of one block, in microseconds.
const TIME: f64 = BLOCK as f64 * 1e6 / RATE as f64;
/// As many modes as a chord of a few notes has.
const POOLED: usize = 1024;

fn micros(f: impl FnOnce()) -> f64 {
    let from = Instant::now();
    f();
    from.elapsed().as_secs_f64() * 1e6
}

/// The least of many blocks: what the work takes when the machine does nothing beside it.
fn least(blocks: usize, mut block: impl FnMut()) -> f64 {
    (0..blocks)
        .map(|_| micros(&mut block))
        .fold(f64::INFINITY, f64::min)
}

fn spread(name: &str, times: &mut [f64]) {
    times.sort_by(f64::total_cmp);
    let at = |part: f64| times[((times.len() - 1) as f64 * part) as usize];
    println!(
        "{name}: median {:.0} us, 99.9th {:.0} us, worst {:.0} us, of {TIME:.0} us",
        at(0.5),
        at(0.999),
        at(1.0)
    );
}

fn the_hard_performance(rate: Rate) {
    let performance = hard::performance(rate);
    println!(
        "the hard performance: {} events in {} s",
        performance.len(),
        hard::SECONDS
    );
    let mut out = [[0.0; 2]; BLOCK];
    let blocks = hard::SECONDS * RATE as usize / BLOCK;
    let mut most = 0;
    let mut quietest = vec![f64::INFINITY; blocks];
    for run in 1..=3 {
        let mut player = Player::new(rate, &performance);
        let mut times = Vec::with_capacity(blocks);
        for quietest in &mut quietest {
            let time = micros(|| player.block(&mut out));
            times.push(time);
            *quietest = quietest.min(time);
            most = most.max(player.strings.reading().modes);
        }
        spread(&format!("  run {run}"), &mut times);
    }
    // What the machine did beside us is not in all three.
    spread("  each block at its best of the three", &mut quietest);
    println!("  modes that run at once: {most}");
}

/// The pedal down and one loud chord: every string rings, and no hand does anything.
fn ringing() -> Performance {
    let finger = Finger::new(0).expect("a finger");
    let hammer = Hammer::Flies(Speed::new(5.0).expect("a speed"));
    let chord = [28, 40, 52, 64, 76].map(|number| Event::Down {
        key: Key::midi(number).expect("a key"),
        finger,
        hammer,
    });
    std::iter::once(Event::Pedal(Share::ALL))
        .chain(chord)
        .map(|event| (0, event))
        .collect()
}

fn rest_and_ringing(rate: Rate) {
    let mut out = [[0.0; 2]; BLOCK];
    let mut rests = Player::new(rate, &[]);
    println!(
        "a block at rest: {:.2} us",
        least(2000, || rests.block(&mut out))
    );

    let chord = ringing();
    let mut rings = Player::new(rate, &chord);
    (0..200).for_each(|_| rings.block(&mut out));
    let modes = rings.strings.reading().modes;
    let time = least(2000, || rings.block(&mut out));
    println!("a block in which every string rings: {modes} modes, {time:.0} us");
    let each = time * 1e3 / (modes * BLOCK) as f64;
    println!("  {each:.3} ns for a mode and a sample, bridge and body included");
    println!(
        "  modes that fit in half a block: {:.0}",
        modes as f64 * TIME / 2.0 / time
    );
}

/// The chord again, with the pedal up after a second: strings and body go through all numbers down to zero.
fn to_silence(rate: Rate) {
    let mut chord = ringing();
    chord.push((RATE as usize, Event::Pedal(Share::NONE)));
    for number in [28, 40, 52, 64, 76] {
        let (key, finger) = (
            Key::midi(number).expect("a key"),
            Finger::new(0).expect("a finger"),
        );
        chord.push((
            RATE as usize,
            Event::Up {
                key,
                finger,
                slowness: Share::NONE,
            },
        ));
    }
    let mut player = Player::new(rate, &chord);
    let mut out = [[0.0; 2]; BLOCK];
    let mut each = Vec::new();
    let mut small = 0;
    loop {
        let time = micros(|| player.block(&mut out));
        small += out.iter().flatten().filter(|x| x.is_subnormal()).count();
        let modes = player.strings.reading().modes;
        if modes == 0 && out == [[0.0; 2]; BLOCK] {
            break;
        }
        each.push((modes, time));
    }
    let seconds = each.len() as f64 * TIME / 1e6;
    println!("the way to silence: {seconds:.1} s, {small} subnormal samples");
    for (from, to) in [(0, 1), (1, 1000), (1000, 4000), (4000, usize::MAX)] {
        let mut times: Vec<f64> = each
            .iter()
            .filter(|(modes, _)| (from..to).contains(modes))
            .map(|&(_, time)| time)
            .collect();
        if !times.is_empty() {
            spread(
                &format!("  {from} modes or more, {} blocks", times.len()),
                &mut times,
            );
        }
    }
}

/// A block of the same modes, a kick for each sample from the sum of the one before: stepped by `Pool`, and one at a time.
fn through_pool(size: f32) {
    let mode = |n: usize| {
        let angle = 0.01 + 2.0 * n as f32 / POOLED as f32;
        Mode::<Offline>::new((0.99999 * angle.cos(), 0.99999 * angle.sin()), size, 0.0)
    };
    let mut numbers = 0..;
    let mut pool = Pool::<_, POOLED>::new(|| mode(numbers.next().expect("a number")));
    for _ in 0..POOLED {
        pool.spawn().expect("a free slot");
    }
    let mut runner = Runner::new(Offline);
    let mut force = 0.0;
    let pooled = least(200, || {
        for _ in 0..BLOCK {
            let out = runner.step(&mut pool, [1e-3 * force; POOLED]);
            force = out.into_iter().flatten().sum();
        }
    });
    let mut modes: Vec<_> = (0..POOLED).map(mode).collect();
    let mut runner = Runner::new(Offline);
    let mut alone = 0.0;
    let one = least(200, || {
        for _ in 0..BLOCK {
            let kick = 1e-3 * alone;
            alone = modes.iter_mut().map(|mode| runner.step(mode, kick)).sum();
        }
    });
    assert_eq!(force.to_bits(), alone.to_bits(), "the same modes");
    black_box(force);
    let each = |time: f64| time * 1e3 / (POOLED * BLOCK) as f64;
    println!(
        "  that start at {size:e}: {:.2} ns through `Pool`, {:.2} ns in a loop over them",
        each(pooled),
        each(one)
    );
}

fn main() {
    let rate = Rate::new(RATE).expect("a rate");
    the_hard_performance(rate);
    rest_and_ringing(rate);
    to_silence(rate);
    println!("{POOLED} modes, for each and a sample:");
    // `Pool` takes and answers its arrays by value, on the stack.
    let pools = || [1.0, 1e-40].into_iter().for_each(through_pool);
    let thread = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(pools)
        .expect("a thread");
    thread.join().expect("the pools are measured");
}
