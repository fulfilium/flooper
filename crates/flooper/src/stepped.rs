//! The driver that is stepped a block at a time by whoever has a block of the microphone: the audio thread of a browser,
//! which is asked for each block, and a test, which has the whole of it.

use clocked::{Clock, Full, Latest, Queue, Read, Runner, Write, latest, queue};

use crate::log::Pressed;
use crate::sound::{Ends, MIC, Order, PRESSES, Reading, Sound};

/// The audio clock, stepped block by block.
pub struct Stepped;
impl Clock for Stepped {}

/// The clock of whoever is on the other side of the audio thread's buffers.
pub struct Beside;
impl Clock for Beside {}

/// The looper and the far ends of its buffers.
pub struct Driver {
    pub sound: Sound<Stepped>,
    audio: Runner<Stepped>,
    beside: Runner<Beside>,
    presses: Write<Beside, Queue<Order, PRESSES>>,
    mic: Write<Beside, Queue<f32, MIC>>,
    shown: Read<Beside, Latest<Reading>>,
}

impl Default for Driver {
    /// The looper at rest.
    fn default() -> Self {
        let (presses, presses_out) = queue();
        let (mic, mic_out) = queue();
        let (shown_in, shown) = latest(Reading::REST);
        Self {
            sound: Sound::new(Ends {
                presses: presses_out,
                mic: mic_out,
                shown: shown_in,
            }),
            audio: Runner::new(Stepped),
            beside: Runner::new(Beside),
            presses,
            mic,
            shown,
        }
    }
}

impl Driver {
    /// Gives the audio thread `order` before its next block, or back when [`PRESSES`] orders wait already.
    ///
    /// # Errors
    /// The order.
    pub fn send(&mut self, order: Order) -> Result<(), Full<Order>> {
        self.presses.push(self.beside.tick(), order)
    }

    /// How many orders the audio thread has taken.
    pub fn popped(&mut self) -> u32 {
        self.presses.popped(self.beside.tick())
    }

    /// Makes one block, as long as `mic`, into `out`.
    ///
    /// # Panics
    /// When the block is longer than [`MIC`].
    pub fn block(&mut self, mic: &[f32], out: &mut [f32]) {
        for (t, &x) in self.beside.block(mic.len()).into_iter().zip(mic) {
            assert!(self.mic.push(t, x).is_ok(), "the block fits");
        }
        self.audio
            .run(&mut self.sound, &[(); MIC][..mic.len()], out);
    }

    /// Makes `len` samples that nobody asked for and nobody hears, where a driver's clock went on without a block. The
    /// microphone left them out.
    pub fn miss(&mut self, len: usize) {
        self.audio
            .run(&mut self.sound, &[(); MIC][..len], &mut [0.0; MIC][..len]);
    }

    /// Whether the tapes lie still, as of the last block.
    pub fn whole(&mut self) -> bool {
        let now = self.reading().at;
        self.sound.tape().whole(now)
    }

    pub fn reading(&mut self) -> Reading {
        self.shown.read(self.beside.tick())
    }
}

/// A decision, and the sample before which it reaches the audio thread.
#[derive(Clone, Copy, Debug)]
pub struct Sent {
    pub arrives: usize,
    pub pressed: Pressed,
}

/// The output for the whole of `mic`, cut into blocks of `cuts` samples, taken in turn, and also where a decision
/// arrives.
///
/// # Panics
/// When more than [`PRESSES`] decisions wait at once.
#[must_use]
pub fn play(mic: &[f32], sent: &[Sent], cuts: &[usize]) -> (Vec<f32>, Driver) {
    let mut driver = Driver::default();
    let mut out = vec![0.0; mic.len()];
    let (mut sent, mut cuts) = (sent.iter().peekable(), cuts.iter().cycle());
    let mut at = 0;
    while at < mic.len() {
        while let Some(due) = sent.next_if(|sent| sent.arrives <= at) {
            let taken = driver.send(Order::Decided(due.pressed));
            assert_eq!(taken, Ok(()), "the presses fit");
        }
        let cut = cuts.next().map_or(mic.len(), |cut| at + cut);
        let arrival = sent.peek().map_or(mic.len(), |sent| sent.arrives);
        let end = cut.min(arrival).min(mic.len());
        driver.block(&mic[at..end], &mut out[at..end]);
        at = end;
    }
    (out, driver)
}
