//! What the audio thread does: it folds the presses as the page does, and says each sample.

use flooper::tape::{RAMP, part};

use crate::Sample;
use crate::set::{Circles, Pressed, ramp};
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
        // A recording that is as long as one can be ends by itself, at its own sample in the block.
        let last = self.over.last().map_or(&self.sounds, |(_, last)| last);
        if let Some((_, full)) = last.recorded()
            && full < at + Sample::try_from(out.len()).unwrap_or(Sample::MAX)
        {
            let mut ended = last.clone();
            ended.by(full);
            self.over.push((full.max(at), ended));
        }
        for (n, out) in (at..).zip(out) {
            *out = self
                .over
                .iter()
                .fold(self.sounds.sample(n, played), |sum, (since, over)| {
                    let risen = ramp(n - since);
                    part(sum, RAMP - risen).wrapping_add(part(over.sample(n, played), risen))
                });
        }
    }
}
