//! The looper as the module of a browser's audio thread, which `web/page/worklet.js` calls. The module has one looper. It
//! imports nothing, so the scope of an audio worklet, which has few of a page's functions, can hold it.
//!
//! The script writes a message into [`message`] and calls [`arrive`]. For a block it writes the microphone into
//! [`samples`], calls [`block`], which answers how many permissions go back, and reads the output from the same place.
//! [`reading`] leaves a reading in `message`.

use std::cell::RefCell;

use flooper::sound::{Order, PRESSES, Reading};
use flooper::stepped::{Beside, Driver};
use port::{Arrives, Astray, Crosses};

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
    driver: Driver<Arrives<Beside, Order, PRESSES>>,
    samples: [f32; BLOCK],
    message: [u8; MESSAGE],
}

impl Default for Looper {
    fn default() -> Self {
        Self {
            driver: Driver::new(Arrives::new),
            samples: [0.0; BLOCK],
            message: [0; MESSAGE],
        }
    }
}

impl Looper {
    pub fn arrive(&mut self) -> Result<(), Astray> {
        let (driver, message) = (&mut self.driver, &self.message);
        let mut arrived = Ok(());
        driver.press(|arrives, _| arrived = arrives.arrive(message));
        arrived
    }

    /// A block that the browser's clock counted and nobody asked for.
    pub fn miss(&mut self) {
        self.driver.miss(BLOCK);
    }

    pub fn block(&mut self) -> usize {
        let mut back = 0;
        self.driver.press(|arrives, t| back = arrives.carry(t));
        let mic = self.samples;
        self.driver.block(&mic, &mut self.samples);
        back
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
    LOOPER.with_borrow_mut(|looper| looper.arrive().is_ok())
}

/// Makes a block of [`samples`], and answers how many permissions go back.
#[unsafe(no_mangle)]
pub extern "C" fn block() -> usize {
    LOOPER.with_borrow_mut(Looper::block)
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
                assert_eq!(laws::allocations(|| looper.arrive()), (Ok(()), 0));
            }
            looper.samples = [0.25; BLOCK];
            let (back, made) = laws::allocations(|| {
                looper.read();
                looper.block()
            });
            assert_eq!(back, usize::from(block % 700 == 500));
            taken += made;
        }
        assert_eq!(taken, 0);
    }
}
