//! The hard performance as a module that `web/e2e/strings.test.ts` times and compares in Chromium. It imports nothing.

mod product;

use std::cell::RefCell;

use clocked::Readout;
use product::Kicked;
use strings::{Player, Rate, hard};

struct Played {
    player: Player<'static>,
    out: [[f32; 2]; 128],
}

thread_local! {
    static PLAYED: RefCell<Played> = RefCell::new({
        let rate = Rate::new(48_000).expect("a rate");
        // The page has one performance and keeps it until it is closed.
        let performance = Box::leak(Box::new(hard::performance(rate)));
        Played { player: Player::new(rate, performance), out: [[0.0; 2]; 128] }
    });
}

/// Makes the strings and the performance. The first [`block`] does it otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn start() {
    PLAYED.with_borrow(|_| ());
}

/// Makes the next 128 samples, left and right in turn, and answers where they are.
#[unsafe(no_mangle)]
pub extern "C" fn block() -> *const f32 {
    PLAYED.with_borrow_mut(|played| {
        played.player.block(&mut played.out);
        played.out.as_ptr().cast()
    })
}

/// Makes some blocks of [`product::POOLED`] modes through `Pool`, and answers how many modes that are.
#[unsafe(no_mangle)]
pub extern "C" fn pooled(blocks: usize) -> usize {
    let mut pool = Kicked::new(product::pool(1.0));
    (0..blocks).for_each(|_| pool.block(|out| out.into_iter().flatten().sum()));
    // The sum is used, so that the work is not left out.
    if pool.force.is_finite() {
        product::POOLED
    } else {
        0
    }
}

/// How many modes run.
#[unsafe(no_mangle)]
pub extern "C" fn modes() -> usize {
    PLAYED.with_borrow(|played| played.player.strings.reading().modes)
}
