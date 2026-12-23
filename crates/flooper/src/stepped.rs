//! The driver with no device: it steps the looper through a microphone that is given whole. A test compares it with
//! every other driver.

use clocked::{Clock, Latest, Queue, Read, Runner, Write, latest, queue};

use crate::log::Pressed;
use crate::sound::{Ends, MIC, PRESSES, Reading, Sound};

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
    presses: Write<Beside, Queue<Pressed, PRESSES>>,
    mic: Write<Beside, Queue<f32, MIC>>,
    shown: Read<Beside, Latest<Reading>>,
}

impl Default for Driver {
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
    /// Gives the audio thread `pressed` before its next block.
    ///
    /// # Panics
    /// When [`PRESSES`] decisions wait already.
    pub fn send(&mut self, pressed: Pressed) {
        for t in self.beside.block(1) {
            assert!(self.presses.push(t, pressed).is_ok(), "the presses fit");
        }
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

    pub fn reading(&mut self) -> Reading {
        let mut reading = Reading::REST;
        for t in self.beside.block(1) {
            reading = self.shown.read(t);
        }
        reading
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
#[must_use]
pub fn play(mic: &[f32], sent: &[Sent], cuts: &[usize]) -> (Vec<f32>, Driver) {
    let mut driver = Driver::default();
    let mut out = vec![0.0; mic.len()];
    let (mut sent, mut cuts) = (sent.iter().peekable(), cuts.iter().cycle());
    let mut at = 0;
    while at < mic.len() {
        while let Some(due) = sent.next_if(|sent| sent.arrives <= at) {
            driver.send(due.pressed);
        }
        let cut = cuts.next().map_or(mic.len(), |cut| at + cut);
        let arrival = sent.peek().map_or(mic.len(), |sent| sent.arrives);
        let end = cut.min(arrival).min(mic.len());
        driver.block(&mic[at..end], &mut out[at..end]);
        at = end;
    }
    (out, driver)
}
