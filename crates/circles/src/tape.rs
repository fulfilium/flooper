//! What the person played, as far as a circle needs it: pages of samples, each of them written once. A circle has none of its
//! own, and says only which samples it is made of.

use flooper::tape::{float, silence, whole};

use crate::band::Band;
use crate::length::LONGEST;
use crate::{RATE, Sample};

/// What was played at each sample of the clock.
pub trait Played {
    fn at(&self, n: Sample) -> i32;
}

/// The samples of a page.
pub const PAGE: Sample = 4096;

/// The pages that are kept for what is pressed late, and for a microphone that is late: more than two seconds.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
const RECENT: usize = (5 * RATE / 2 / PAGE) as usize;

/// How loud it was is told for so many samples at a time.
pub const SHARE: Sample = 256;
const _: () = assert!(PAGE % SHARE == 0);

/// Where a page of the clock is.
#[derive(Clone, Copy)]
enum Place {
    /// At this page of the memory.
    Kept(u32),
    /// No circle needs it any more.
    Gone,
}

pub struct Tape {
    /// It played before sample 0.
    band: Band,
    samples: Box<[i32]>,
    /// The pages of the clock up to now.
    places: Vec<Place>,
    /// Which of them are kept, in order, and the pages of the memory that are not used.
    kept: Vec<usize>,
    free: Vec<u32>,
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn index(n: Sample) -> usize {
    n.max(0) as usize
}

impl Tape {
    /// With room for so many samples in circles, and for what is kept besides.
    #[must_use]
    pub fn new(band: Band, room: Sample) -> Tape {
        // A few hundred million samples are far fewer pages than a `u32` counts.
        #[allow(clippy::cast_possible_truncation)]
        let pages = (index(room.max(LONGEST) / PAGE) + 2 * RECENT) as u32;
        Tape {
            band,
            samples: silence(0, pages as usize * index(PAGE)),
            places: vec![],
            kept: Vec::with_capacity(pages as usize),
            free: (0..pages).collect(),
        }
    }

    fn slot(&self, n: Sample) -> Option<usize> {
        let page = usize::try_from(n.div_euclid(PAGE)).ok()?;
        match self.places.get(page)? {
            Place::Kept(at) => Some(*at as usize * index(PAGE) + index(n.rem_euclid(PAGE))),
            Place::Gone => None,
        }
    }

    /// Makes room for the samples before `until`. `needs` is given what to call with each interval that is still needed.
    pub fn reach(&mut self, until: Sample, needs: impl Fn(&mut dyn FnMut(Sample, Sample))) {
        while index(until) > self.places.len() * index(PAGE) {
            let now = self.places.len();
            let mut needed = vec![false; now];
            needs(&mut |since, until| {
                let (since, until) = (index(since / PAGE), index(until / PAGE).saturating_add(1));
                needed[since.min(now)..until.min(now)].fill(true);
            });
            let Tape {
                places, kept, free, ..
            } = self;
            kept.retain(|&page| {
                let stays = needed[page] || page + RECENT >= now;
                if !stays && let Place::Kept(at) = std::mem::replace(&mut places[page], Place::Gone)
                {
                    free.push(at);
                }
                stays
            });
            // The circles are never given more than there is room for, so there is a page here.
            places.push(free.pop().map_or(Place::Gone, |at| {
                let at_sample = at as usize * index(PAGE);
                self.samples[at_sample..][..index(PAGE)].fill(0);
                kept.push(now);
                Place::Kept(at)
            }));
        }
    }

    /// Adds `x` to what was played at `n`.
    pub fn add(&mut self, n: Sample, x: f32) {
        if let Some(slot) = self.slot(n) {
            self.samples[slot] = self.samples[slot].wrapping_add(whole(x));
        }
    }

    /// The loudest of the [`SHARE`] samples from `since` on.
    #[must_use]
    pub fn loud(&self, since: Sample) -> f32 {
        let most = (since..since + SHARE)
            .map(|n| self.at(n).saturating_abs())
            .max();
        most.map_or(0.0, float)
    }
}

impl Played for Tape {
    fn at(&self, n: Sample) -> i32 {
        if n < 0 {
            self.band.at(n)
        } else {
            self.slot(n).map_or(0, |slot| self.samples[slot])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is needed stays as it was written, what is not is given back, and the memory is enough for hours.
    #[test]
    fn a_tape_keeps_what_is_needed_for_hours() {
        let needed = [(10 * PAGE + 7, 12 * PAGE), (900 * PAGE, 901 * PAGE)];
        let wrote = |n: Sample| f32::from(u8::try_from(n % 251).unwrap()) / 256.0;
        let mut tape = Tape::new(Band::default(), 20 * PAGE);
        for page in 0..50_000 {
            tape.reach((page + 1) * PAGE, |keep| {
                for (since, until) in needed {
                    keep(since, until);
                }
            });
            for n in (page * PAGE..(page + 1) * PAGE).step_by(97) {
                tape.add(n, wrote(n));
            }
        }
        for (since, until) in needed {
            for n in (since..until).filter(|n| (n % PAGE) % 97 == 0) {
                assert_eq!(tape.at(n), whole(wrote(n)));
            }
        }
        assert_eq!(tape.at(20 * PAGE), 0);
        assert!(!tape.free.is_empty());
    }
}
