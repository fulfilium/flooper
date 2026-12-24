//! The looper as the module of a browser's audio thread, which `web/page/worklet.js` calls. The module has one looper. It
//! imports nothing, so the scope of an audio worklet, which has few of a page's functions, can hold it.
//!
//! The script writes a message into [`message`] and calls [`arrive`]. For a block it writes the microphone into
//! [`samples`], calls [`block`], which answers how many orders were taken, and reads the output from the same place.
//! [`reading`] leaves a reading in `message`. A loop that the device kept is laid on the tapes, a [`piece`] at a time, before the
//! first block, and [`reopen`] stands on it; the pieces are read from the same places when the tapes are [`whole`].

use std::cell::RefCell;

use clocked::Crosses;
use flooper::log::Loop;
use flooper::sound::{Order, Reading};
use flooper::stepped::Driver;
use flooper::tape::PIECE;

/// The samples that a browser asks for at a time.
pub const BLOCK: usize = 128;

/// Room for either message.
const MESSAGE: usize = if Reading::LEN > Order::LEN {
    Reading::LEN
} else {
    Order::LEN
};

/// The looper, and the memory that it shares with the script.
pub struct Looper {
    driver: Driver,
    samples: [f32; BLOCK],
    message: [u8; MESSAGE],
}

impl Default for Looper {
    fn default() -> Self {
        Self {
            driver: Driver::default(),
            samples: [0.0; BLOCK],
            message: [0; MESSAGE],
        }
    }
}

impl Looper {
    /// Whether the message was an order, and one that there was a permission for.
    pub fn arrive(&mut self) -> bool {
        Order::arrive(&self.message).is_some_and(|order| self.driver.send(order).is_ok())
    }

    /// A block that the browser's clock counted and nobody asked for.
    pub fn miss(&mut self) {
        self.driver.miss(BLOCK);
    }

    /// Makes a block, and answers how many orders were taken since the start.
    pub fn block(&mut self) -> u32 {
        let mic = self.samples;
        self.driver.block(&mic, &mut self.samples);
        self.driver.popped()
    }

    /// Stands on the loop in the message, whose pieces are laid on the tape. Whether it was one.
    pub fn reopen(&mut self) -> bool {
        let looped = Loop::arrive(&self.message);
        looped
            .inspect(|&looped| self.driver.sound.reopen(looped))
            .is_some()
    }

    pub fn read(&mut self) {
        self.driver.reading().depart(&mut self.message);
    }
}

thread_local! {
    static LOOPER: RefCell<Looper> = RefCell::default();
}

/// Where the samples of a block are.
#[unsafe(no_mangle)]
pub extern "C" fn samples() -> *const f32 {
    LOOPER.with_borrow(|looper| looper.samples.as_ptr())
}

/// Where a message is.
#[unsafe(no_mangle)]
pub extern "C" fn message() -> *const u8 {
    LOOPER.with_borrow(|looper| looper.message.as_ptr())
}

/// How long a reading is.
#[unsafe(no_mangle)]
pub extern "C" fn reading_length() -> usize {
    Reading::LEN
}

/// Leaves in [`message`] how it went, as of the last block.
#[unsafe(no_mangle)]
pub extern "C" fn reading() {
    LOOPER.with_borrow_mut(Looper::read);
}

/// Takes the order in [`message`], and says whether it was one that there was a permission for.
#[unsafe(no_mangle)]
pub extern "C" fn arrive() -> bool {
    LOOPER.with_borrow_mut(Looper::arrive)
}

/// Makes a block of [`samples`], and answers how many orders were taken since the start.
#[unsafe(no_mangle)]
pub extern "C" fn block() -> u32 {
    LOOPER.with_borrow_mut(Looper::block)
}

/// How many recordings began.
#[unsafe(no_mangle)]
pub extern "C" fn begun() -> u32 {
    LOOPER.with_borrow(|looper| looper.driver.sound.tape().begun())
}

/// Whether the tapes lie still until another recording begins.
#[unsafe(no_mangle)]
pub extern "C" fn whole() -> bool {
    LOOPER.with_borrow_mut(|looper| looper.driver.whole())
}

/// Where a piece of the tapes is.
#[unsafe(no_mangle)]
pub extern "C" fn piece(n: u32) -> *mut i32 {
    LOOPER.with_borrow_mut(|looper| looper.driver.sound.tape_mut().piece(n).as_mut_ptr())
}

/// How many bytes a piece is.
#[unsafe(no_mangle)]
pub extern "C" fn piece_length() -> usize {
    PIECE * size_of::<i32>()
}

/// Stands on the loop in [`message`], whose pieces the script laid on the tapes, and says whether it was one.
#[unsafe(no_mangle)]
pub extern "C" fn reopen() -> bool {
    LOOPER.with_borrow_mut(Looper::reopen)
}

/// Lets a block pass that the browser did not ask for.
#[unsafe(no_mangle)]
pub extern "C" fn miss() {
    LOOPER.with_borrow_mut(Looper::miss);
}

#[cfg(test)]
mod tests {
    use clocked::laws::{self, Counting};
    use flooper::log::{Late, Press, Pressed, Sample};
    use flooper::tape::PAST;

    use super::*;

    #[global_allocator]
    static COUNTING: Counting = Counting;

    /// No block allocates, also when it takes decisions that are a second late, and no reading does.
    #[test]
    fn a_block_allocates_nothing() {
        let mut looper = Looper::default();
        let order = [Press::Record, Press::Overdub, Press::Play, Press::Stop];
        let mut taken = 0;
        for block in 0..3_000 {
            if block % 700 == 500 {
                let pressed = Pressed {
                    at: Sample((block * BLOCK - PAST) as u64),
                    press: order[block / 700 % order.len()],
                    late: Late::NONE,
                };
                Order::Decided(pressed).depart(&mut looper.message);
                assert_eq!(laws::allocations(|| looper.arrive()), (true, 0));
            }
            looper.samples = [0.25; BLOCK];
            let (popped, made) = laws::allocations(|| {
                looper.read();
                looper.block()
            });
            assert_eq!(popped as usize, (block + 200) / 700);
            taken += made;
        }
        assert_eq!(taken, 0);
    }
}
