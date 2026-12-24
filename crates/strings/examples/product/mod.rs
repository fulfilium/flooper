//! The modes through what `clocked` has for a product of many equal parts.

// A number of modes, far below what the types hold.
#![allow(clippy::cast_precision_loss)]

use clocked::{Machine, Pool, Runner};
use strings::{Mode, Offline};

/// As many modes as a chord of a few notes has.
pub const POOLED: usize = 1024;

pub fn mode(n: usize, size: f32) -> Mode<Offline> {
    let angle = 0.01 + 2.0 * n as f32 / POOLED as f32;
    Mode::new((0.99999 * angle.cos(), 0.99999 * angle.sin()), size, 0.0)
}

pub fn pool(size: f32) -> Pool<Mode<Offline>, POOLED> {
    let mut numbers = 0..;
    let mut pool = Pool::new(|| mode(numbers.next().expect("a number"), size));
    for _ in 0..POOLED {
        pool.spawn().expect("a free slot");
    }
    pool
}

/// A machine whose modes all take the sum of the sample before as their kick.
pub struct Kicked<M> {
    pub machine: M,
    pub force: f32,
    runner: Runner<Offline>,
}

impl<M: for<'t> Machine<Clock = Offline, In<'t> = [f32; POOLED]>> Kicked<M> {
    pub fn new(machine: M) -> Self {
        Self {
            machine,
            force: 0.0,
            runner: Runner::new(Offline),
        }
    }

    /// 128 samples.
    pub fn block(&mut self, sum: impl Fn(M::Out) -> f32) {
        for _ in 0..128 {
            self.force = sum(self
                .runner
                .step(&mut self.machine, [1e-3 * self.force; POOLED]));
        }
    }
}
