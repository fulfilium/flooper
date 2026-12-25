//! The driver that is stepped a block at a time by whoever has a block of the microphone: the audio thread of a browser,
//! which is asked for each block, and a test, which has the whole of it.

use clocked::{Clock, Full, Latest, Queue, Read, Runner, Write, latest, queue};

use strings::Rate;

use crate::keyboard::{self, Told, WAITING};
use crate::log::{Pressed, Sample};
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
    told: Write<Beside, Queue<keyboard::Sent, WAITING>>,
    shown: Read<Beside, Latest<Reading>>,
}

impl Driver {
    /// The looper at rest, whose sample 0 is the first that its device counts.
    #[must_use]
    pub fn new(rate: Rate) -> Self {
        Self::starting(rate, 0)
    }

    /// The looper at rest, whose sample 0 is the sample `at` of a device that began to count before.
    #[must_use]
    pub fn starting(rate: Rate, at: u64) -> Self {
        let (presses, presses_out) = queue();
        let (mic, mic_out) = queue();
        let (told, told_out) = queue();
        let (shown_in, shown) = latest(Reading::REST);
        Self {
            sound: Sound::new(
                rate,
                Ends {
                    presses: presses_out,
                    mic: mic_out,
                    told: told_out,
                    shown: shown_in,
                },
            ),
            audio: Runner::starting(Stepped, at),
            beside: Runner::new(Beside),
            presses,
            mic,
            told,
            shown,
        }
    }

    /// Gives the audio thread `order` before its next block, or back when [`PRESSES`] orders wait already.
    ///
    /// # Errors
    /// The order.
    pub fn send(&mut self, order: Order) -> Result<(), Full<Order>> {
        self.presses.push(self.beside.tick(), order)
    }

    /// Lets what a keyboard says act at the next sample, or gives it back when [`WAITING`] of them wait already.
    ///
    /// # Errors
    /// What it says.
    pub fn hear(&mut self, told: Told) -> Result<(), Full<keyboard::Sent>> {
        // Its sample has come, whatever the next one is.
        let at = Sample(0);
        self.told
            .push(self.beside.tick(), keyboard::Sent { at, told })
    }

    /// Whether [`Driver::hear`] takes one thing more.
    pub fn room(&mut self) -> bool {
        self.told.reserve(self.beside.tick()).is_some()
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

    /// Lets the samples pass that the device left out before its own sample `at`, where its next block begins. The microphone
    /// left them out too. What the keyboards say with that block comes after this, so that somebody hears how a note begins.
    pub fn catch_up(&mut self, at: u64) {
        self.audio.catch_up(at, &mut self.sound, |_| ());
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

/// The output at `rate` for the whole of `mic`, with what the keyboards say, each before its sample and in order. It is cut into blocks of
/// `cuts` samples, taken in turn, and also where a decision or a keyboard arrives.
///
/// # Panics
/// When more than [`PRESSES`] decisions wait at once, or the keyboards say more than [`WAITING`] things at one sample.
#[must_use]
pub fn play(
    rate: Rate,
    mic: &[f32],
    told: &[(usize, Told)],
    sent: &[Sent],
    cuts: &[usize],
) -> (Vec<f32>, Driver) {
    let mut driver = Driver::new(rate);
    let mut out = vec![0.0; mic.len()];
    let (mut told, mut sent) = (told.iter().peekable(), sent.iter().peekable());
    let mut cuts = cuts.iter().cycle();
    let mut at = 0;
    while at < mic.len() {
        while let Some(due) = sent.next_if(|sent| sent.arrives <= at) {
            let taken = driver.send(Order::Decided(due.pressed));
            assert_eq!(taken, Ok(()), "the presses fit");
        }
        while let Some(&(_, told)) = told.next_if(|(due, _)| *due <= at) {
            assert!(driver.hear(told).is_ok(), "what the keyboards say fits");
        }
        let cut = cuts.next().map_or(mic.len(), |cut| at + cut);
        let arrival = sent.peek().map_or(mic.len(), |sent| sent.arrives);
        let says = told.peek().map_or(mic.len(), |(due, _)| *due);
        let end = cut.min(arrival).min(says).min(mic.len());
        driver.block(&mic[at..end], &mut out[at..end]);
        at = end;
    }
    (out, driver)
}
