//! What the audio thread does: it folds the presses as the page does, and says each sample.

use flooper::tape::{RAMP, float, part};

use crate::Sample;
use crate::set::{Circles, Pressed};

pub struct Player {
    /// After the presses that came. One that is still on its way can be at a sample that has sounded.
    pressed: Circles,
    /// The same at the sample that sounds now.
    now: Circles,
    /// What sounded before the last press, and until when it is still heard.
    before: Option<(Circles, Sample)>,
}

impl Player {
    #[must_use]
    pub fn new(circles: Circles) -> Player {
        Player {
            now: circles.clone(),
            pressed: circles,
            before: None,
        }
    }

    /// Takes a press, where `at` is the next sample that sounds.
    pub fn press(&mut self, pressed: Pressed, at: Sample) {
        self.pressed.press(pressed);
        let now = self.pressed.clone();
        let before = std::mem::replace(&mut self.now, now);
        self.before = Some((before, at + Sample::from(RAMP)));
    }

    /// The samples from `at` on.
    pub fn block(&mut self, at: Sample, out: &mut [f32]) {
        self.now.by(at);
        for (n, out) in (at..).zip(out) {
            let sum = match &self.before {
                Some((before, until)) if n < *until => {
                    let left = u16::try_from(until - n).unwrap_or(RAMP).min(RAMP);
                    part(before.sample(n), left).wrapping_add(part(self.now.sample(n), RAMP - left))
                }
                Some(_) | None => self.now.sample(n),
            };
            // Many loud circles together are pressed below full, and not cut.
            *out = float(sum).tanh();
        }
        if let Some((_, until)) = &self.before
            && *until <= at
        {
            self.before = None;
        }
    }
}
