//! What a sound card drives: the side that hears and the side that plays. The program has both, and a driver borrows them for
//! each block. So a driver that is gone took nothing with it, and the next one goes on with the same loop.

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

    /// The microphone gave `samples`.
    pub fn hear(&self, samples: impl ExactSizeIterator<Item = f32>) {
        self.ear.borrow(|ear| {
            for (t, sample) in ear.clock.block(samples.len()).into_iter().zip(samples) {
                // A full queue means the side that plays is behind; the sample is dropped, as a late one would be.
                let _ = ear.mic.push(t, sample);
            }
        });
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
