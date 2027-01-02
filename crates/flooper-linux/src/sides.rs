//! What a sound card drives: the side that hears and the side that plays. The program has both, and a driver borrows them for
//! each block. So a driver that is gone took nothing with it, and the next one goes on with the same loop.

use std::iter::zip;

use clocked::{Latest, Queue, Runner, Write};
use flooper::log::Sample;
use flooper::sound::{MIC, Sound};

use crate::clocks::{Blocks, Capture, Card, Deadlines};
use crate::keyboards::Beat;
use crate::lent::Lent;

/// The most samples one run of the looper makes; a longer block is made in parts.
pub const MOST: usize = MIC;

struct Ear {
    clock: Runner<Capture>,
    mic: Write<Capture, Queue<f32, MIC>>,
    /// How many samples went into `mic`, modulo 2³².
    pushed: u32,
    /// How many samples are left out yet, in the place of those that the driver before left in `mic`.
    skips: usize,
}

impl Ear {
    fn hear(&mut self, samples: impl ExactSizeIterator<Item = f32>) {
        let skipped = self.skips.min(samples.len());
        self.skips -= skipped;
        let ticks = self.clock.block(samples.len()).into_iter();
        for (t, sample) in ticks.zip(samples).skip(skipped) {
            // A full queue means the side that plays is behind; the sample is dropped, as a late one would be.
            if self.mic.push(t, sample).is_ok() {
                self.pushed = self.pushed.wrapping_add(1);
            }
        }
    }

    fn begin(&mut self) {
        self.skips = self.pushed.wrapping_sub(self.mic.popped(self.clock.tick())) as usize;
    }
}

struct Player {
    clock: Runner<Card>,
    sound: Sound<Card>,
    blocks: Runner<Blocks>,
    beat: Write<Blocks, Latest<Beat>>,
    made: u64,
}

pub struct Sides {
    ear: Lent<Ear>,
    player: Lent<Player>,
    pub deadlines: Deadlines,
}

impl Sides {
    /// `beat` is told when each block begins.
    #[must_use]
    pub fn new(
        sound: Sound<Card>,
        mic: Write<Capture, Queue<f32, MIC>>,
        beat: Write<Blocks, Latest<Beat>>,
    ) -> Self {
        Self {
            ear: Lent::new(Ear {
                clock: Runner::new(Capture),
                mic,
                pushed: 0,
                skips: 0,
            }),
            player: Lent::new(Player {
                clock: Runner::new(Card),
                sound,
                blocks: Runner::new(Blocks),
                beat,
                made: 0,
            }),
            deadlines: Deadlines::default(),
        }
    }

    #[cfg(test)]
    pub fn sound<R>(&self, with: impl FnOnce(&Sound<Card>) -> R) -> R {
        let seen = self.player.borrow(|player| with(&player.sound));
        seen.expect("no driver has it")
    }

    /// Another driver begins. What the one before left of the microphone would make it late for good, so as many of its own first
    /// samples are left out.
    pub fn begin(&self) {
        self.ear.borrow(Ear::begin);
    }

    /// The microphone gave `samples`.
    pub fn hear(&self, samples: impl ExactSizeIterator<Item = f32>) {
        self.ear.borrow(|ear| ear.hear(samples));
    }

    /// One block of both directions, in one call. Sample `n` of `heard` is the microphone's at the looper's sample `n` of
    /// `played`, and none of it waits for the next block.
    pub fn both(&self, heard: &[f32], played: &mut [f32]) {
        for (heard, played) in zip(heard.chunks(MOST), played.chunks_mut(MOST)) {
            self.hear(heard.iter().copied());
            self.play(played);
        }
    }

    /// Makes the next samples of the loudspeaker. They are silent while another driver is at it.
    pub fn play(&self, out: &mut [f32]) {
        let played = self.player.borrow(|player| {
            for part in out.chunks_mut(MOST) {
                player.made += part.len() as u64;
                let beat = Beat::now(Sample(player.made), part.len());
                player.beat.put(player.blocks.tick(), beat);
                self.deadlines.timed(part.len(), || {
                    let ticks = &[(); MOST][..part.len()];
                    player.clock.run(&mut player.sound, ticks, part);
                });
            }
        });
        if played.is_none() {
            out.fill(0.0);
        }
    }
}
