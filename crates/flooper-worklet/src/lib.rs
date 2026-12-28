//! The looper as the module of a browser's audio thread, which `web/page/worklet.js` calls. The module has one looper. It
//! imports nothing, so the scope of an audio worklet, which has few of a page's functions, can hold it.
//!
//! The script calls [`open`] first, with the rate of the browser's clock and its sample. It writes an order into [`message`] and calls [`arrive`], or what a
//! keyboard says, for which there is [`room`], and calls [`hear`]. For a block it calls [`catch_up`] before
//! it calls `hear`, writes the microphone into [`samples`], calls [`block`], which answers how many orders were taken, and reads the output from the same place.
//! [`reading`] leaves a reading in `message`. A loop that the device kept is laid on the tapes, a [`piece`] at a time, before the
//! first block, and [`reopen`] stands on it; the pieces are read from the same places when the tapes are [`whole`].

use std::cell::RefCell;

use clocked::Crosses;
use flooper::keyboard::Told;
use flooper::log::{Late, Loop, Press, Pressed, Sample, Source};
use flooper::sound::{Order, Reading};
use flooper::stepped::Driver;
use flooper::tape::PIECE;
use strings::Rate;

/// The samples that a browser asks for at a time.
pub const BLOCK: usize = 128;

/// Room for each message.
const MESSAGE: usize = Reading::LEN;
const _: () = assert!(Order::LEN <= MESSAGE && Loop::LEN <= MESSAGE && Told::LEN <= MESSAGE);

/// The looper, and the memory that it shares with the script.
pub struct Looper {
    driver: Driver,
    samples: [f32; BLOCK],
    message: [u8; MESSAGE],
}

impl Looper {
    #[must_use]
    pub fn new(rate: Rate, at: u64) -> Self {
        Self {
            driver: Driver::new(rate, at),
            samples: [0.0; BLOCK],
            message: [0; MESSAGE],
        }
    }

    /// Whether the message was an order, and one that there was a permission for.
    pub fn arrive(&mut self) -> bool {
        Order::arrive(&self.message).is_some_and(|order| self.driver.send(order).is_ok())
    }

    /// Whether the message was what a keyboard says, and there was room for it.
    pub fn hear(&mut self) -> bool {
        Told::arrive(&self.message[..Told::LEN]).is_some_and(|told| self.driver.hear(told).is_ok())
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

    /// Decides `press` so many samples before the next block, on a microphone that is on time. Whether there was a
    /// permission for it.
    pub fn press_late(&mut self, press: Press, late: u64) -> bool {
        let next = self.driver.reading().at.0 + 1;
        let pressed = Pressed {
            at: Sample(next.saturating_sub(late)),
            press,
            source: Source::Microphone(Late::NONE),
        };
        self.driver.send(Order::Decided(pressed)).is_ok()
    }

    pub fn read(&mut self) {
        self.driver.reading().depart(&mut self.message);
    }
}

thread_local! {
    static LOOPER: RefCell<Option<Looper>> = const { RefCell::new(None) };
}

/// The looper, which the script opened before anything else.
fn looper<T>(then: impl FnOnce(&mut Looper) -> T) -> T {
    LOOPER.with_borrow_mut(|looper| then(looper.as_mut().expect("the script opened the looper")))
}

/// Makes the looper of a clock with `rate` samples a second, and says whether it is one that a card or a headset has. The
/// looper's sample 0 is the browser's sample `at`.
#[unsafe(no_mangle)]
pub extern "C" fn open(rate: u32, at: u64) -> bool {
    let made = Rate::new(rate).map(|rate| Looper::new(rate, at));
    LOOPER.with_borrow_mut(|looper| {
        *looper = made;
        looper.is_some()
    })
}

/// Where the samples of a block are.
#[unsafe(no_mangle)]
pub extern "C" fn samples() -> *const f32 {
    looper(|looper| looper.samples.as_ptr())
}

/// Where a message is.
#[unsafe(no_mangle)]
pub extern "C" fn message() -> *const u8 {
    looper(|looper| looper.message.as_ptr())
}

/// How long a reading is.
#[unsafe(no_mangle)]
pub extern "C" fn reading_length() -> usize {
    Reading::LEN
}

/// Leaves in [`message`] how it went, as of the last block.
#[unsafe(no_mangle)]
pub extern "C" fn reading() {
    looper(Looper::read);
}

/// What `measure.html` presses: [`Looper::press_late`], with the press by its place in [`Press::ALL`].
#[unsafe(no_mangle)]
pub extern "C" fn press_late(press: u32, late: u64) -> bool {
    let press = Press::ALL.get(press as usize);
    press.is_some_and(|&press| looper(|looper| looper.press_late(press, late)))
}

/// The greatest lateness since the start, as of the last block, for `measure.html`.
#[unsafe(no_mangle)]
pub extern "C" fn latest() -> u64 {
    looper(|looper| looper.driver.reading().late.most)
}

/// How late a decision may be and lose nothing, for `measure.html`.
#[unsafe(no_mangle)]
pub extern "C" fn limit() -> u64 {
    looper(|looper| looper.driver.reading().late.limit)
}

/// Takes the order in [`message`], and says whether it was one that there was a permission for.
#[unsafe(no_mangle)]
pub extern "C" fn arrive() -> bool {
    looper(Looper::arrive)
}

/// How long what a keyboard says is.
#[unsafe(no_mangle)]
pub extern "C" fn told_length() -> usize {
    Told::LEN
}

/// Whether there is room for one thing more that a keyboard says.
#[unsafe(no_mangle)]
pub extern "C" fn room() -> bool {
    looper(|looper| looper.driver.room())
}

/// Takes what a keyboard says from [`message`], and says whether it was that and there was room.
#[unsafe(no_mangle)]
pub extern "C" fn hear() -> bool {
    looper(Looper::hear)
}

/// Makes a block of [`samples`], and answers how many orders were taken since the start.
#[unsafe(no_mangle)]
pub extern "C" fn block() -> u32 {
    looper(Looper::block)
}

/// How many recordings began.
#[unsafe(no_mangle)]
pub extern "C" fn begun() -> u32 {
    looper(|looper| looper.driver.sound.tape().begun())
}

/// Whether the tapes lie still until another recording begins.
#[unsafe(no_mangle)]
pub extern "C" fn whole() -> bool {
    looper(|looper| looper.driver.whole())
}

/// Where a piece of the tapes is.
#[unsafe(no_mangle)]
pub extern "C" fn piece(n: u32) -> *mut i32 {
    looper(|looper| looper.driver.sound.tape_mut().piece(n).as_mut_ptr())
}

/// How many bytes a piece is.
#[unsafe(no_mangle)]
pub extern "C" fn piece_length() -> usize {
    PIECE * size_of::<i32>()
}

/// Stands on the loop in [`message`], whose pieces the script laid on the tapes, and says whether it was one.
#[unsafe(no_mangle)]
pub extern "C" fn reopen() -> bool {
    looper(Looper::reopen)
}

/// Lets the blocks pass that the browser left out before its sample `at`, where the next one begins.
#[unsafe(no_mangle)]
pub extern "C" fn catch_up(at: u64) {
    looper(|looper| looper.driver.catch_up(at));
}

#[cfg(test)]
mod tests {
    use clocked::laws::{self, Counting};
    use flooper::tape::PAST;

    use super::*;

    #[global_allocator]
    static COUNTING: Counting = Counting;

    /// No block allocates, also when it takes decisions that are a second late, and no reading does.
    #[test]
    fn a_block_allocates_nothing() {
        let mut looper = Looper::new(Rate::new(48_000).expect("a rate"), 0);
        let order = [Press::Record, Press::Overdub, Press::Play, Press::Stop];
        let mut taken = 0;
        for block in 0..3_000 {
            if block % 700 == 500 {
                let pressed = Pressed {
                    at: Sample((block * BLOCK - PAST) as u64),
                    press: order[block / 700 % order.len()],
                    source: Source::Microphone(Late::NONE),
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
