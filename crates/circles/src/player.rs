//! What the audio thread does: it folds the presses as the page does, and says each sample.

use flooper::tape::RAMP;

use crate::Sample;
use crate::circle::{change, ramp};
use crate::set::{Circles, Nth, Pressed};
use crate::tape::Played;

#[derive(Clone)]
pub struct Player {
    /// After the presses that came. One that is still on its way can be at a sample that has sounded.
    pressed: Circles,
    /// What sounds, and over it what has sounded since each sample, where that is not long ago.
    sounds: Circles,
    over: Vec<(Sample, Circles)>,
}

impl Player {
    #[must_use]
    pub fn new(circles: Circles) -> Player {
        Player {
            sounds: circles.clone(),
            pressed: circles,
            over: vec![],
        }
    }

    /// Takes a press, where `at` is the next sample that sounds. What sounds goes over into what the press makes of it.
    pub fn press(&mut self, pressed: Pressed, at: Sample) {
        self.pressed.press(pressed);
        // One that came before the same sample was not heard.
        self.over.retain(|(since, _)| *since < at);
        self.over.push((at, self.pressed.clone()));
    }

    /// Calls `keep` with each interval of what was played that can still sound.
    pub fn needs(&self, keep: &mut dyn FnMut(Sample, Sample)) {
        let over = self.over.iter().map(|(_, circles)| circles);
        for circles in over.chain([&self.pressed, &self.sounds]) {
            circles.needs(&mut *keep);
        }
    }

    /// The sum of the circles from sample `at` on.
    pub fn block(&mut self, at: Sample, played: &impl Played, out: &mut [i32]) {
        let full = self
            .over
            .partition_point(|(since, _)| ramp(at - since) == RAMP);
        if let Some((_, sounds)) = self.over.drain(..full).next_back() {
            self.sounds = sounds;
        }
        // What happens without a press happens at its own sample in the block.
        let end = at + Sample::try_from(out.len()).unwrap_or(Sample::MAX);
        loop {
            let last = self.over.last().map_or(&self.sounds, |(_, last)| last);
            let Some(next) = last.next().filter(|next| *next < end) else {
                break;
            };
            let mut then = last.clone();
            then.by(next);
            self.over.push((next.max(at), then));
        }
        let over = self.over.iter().map(|(_, circles)| circles);
        let circles = over.chain([&self.sounds]).map(|c| c.cells().len()).max();
        let circles = (0..).map(Nth).take(circles.unwrap_or(0));
        for (n, out) in (at..).zip(out) {
            // Each circle goes over by itself, and one that stays as it was is not touched.
            *out = circles.clone().fold(0_i32, |sum, nth| {
                let mut was = self.sounds.alone(nth, n, played);
                let mut heard = was;
                for (since, over) in &self.over {
                    let comes = over.alone(nth, n, played);
                    if comes != was {
                        heard = change(heard, comes, n - since);
                    }
                    was = comes;
                }
                sum.wrapping_add(heard)
            });
        }
    }
}
