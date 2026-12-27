//! Whether the microphone hears the loop. What the loop gave in the last half second is matched with the microphone at every
//! shift, over a second at a time. A loudspeaker matches at one shift in each second. A person who plays the note
//! that the loop plays can match too, but at another shift each time.

use std::marker::PhantomData;

use clocked::{Clock, Machine, Tick};

use crate::log::Late;

/// The samples that are averaged into one, so that a phone has the time for it.
const COARSE: usize = 16;

/// The shifts that are looked at, in coarse samples.
const SHIFTS: usize = Late::MOST as usize / COARSE;

/// How many coarse samples are matched before a look: a second at 48,000 samples a second.
const LOOK: usize = 3_000;

/// The looks in a row that have to match at one shift.
const ROW: u8 = 3;

/// The share of the microphone's energy that has to match, and the least energy of a coarse sample that is a sound. Of a
/// noise that comes back half a coarse sample beside one, a quarter of its share matches.
const SHARE: f32 = 0.05;
const SOUND: f32 = 1e-7;

/// How the loudspeaker and the microphone stand to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    Apart,
    /// The microphone hears the loop.
    Leaks,
}

/// Hears what the loop gives and what comes in, a sample at a time.
pub struct Leak<C> {
    /// The coarse sample that is being added up, out and in, and how many samples it has.
    coarse: (f32, f32),
    held: usize,
    /// What went out, written twice, so that the last [`SHIFTS`] always lie in one piece.
    out: Box<[f32]>,
    matches: Box<[f32]>,
    /// The coarse samples of this look, and the energy of both sides in it.
    looked: usize,
    energy: (f32, f32),
    /// The shift of the last look that matched, and how many in a row.
    row: (usize, u8),
    clock: PhantomData<fn() -> C>,
}

impl<C> Leak<C> {
    #[must_use]
    pub fn new() -> Self {
        let zeros = |len| std::iter::repeat_n(0.0, len).collect();
        Self {
            coarse: (0.0, 0.0),
            held: 0,
            out: zeros(2 * SHIFTS),
            matches: zeros(SHIFTS),
            looked: 0,
            energy: (0.0, 0.0),
            row: (0, 0),
            clock: PhantomData,
        }
    }

    #[must_use]
    pub fn room(&self) -> Room {
        if self.row.1 >= ROW {
            Room::Leaks
        } else {
            Room::Apart
        }
    }

    // A look is far below 2^24 samples.
    #[allow(clippy::cast_precision_loss)]
    fn look(&mut self) {
        let (mut shift, mut best) = (0, 0.0);
        for (n, matched) in self.matches.iter().enumerate() {
            if matched.abs() > best {
                (shift, best) = (n, matched.abs());
            }
        }
        let (out, mic) = self.energy;
        let sounds = out.min(mic) > SOUND * LOOK as f32;
        let (last, row) = self.row;
        self.row = if !sounds || best * best < SHARE * out * mic {
            (shift, 0)
        } else if row > 0 && shift.abs_diff(last) <= 1 {
            (shift, row.saturating_add(1))
        } else {
            (shift, 1)
        };
        self.matches.fill(0.0);
        (self.looked, self.energy) = (0, (0.0, 0.0));
    }
}

impl<C> Default for Leak<C> {
    fn default() -> Self {
        Self::new()
    }
}

/// The input is what the loop and the microphone gave at one tick.
impl<C: Clock> Machine for Leak<C> {
    type Clock = C;
    type In<'t> = (f32, f32);
    type Out = ();
    fn step(&mut self, _: Tick<C>, (out, mic): (f32, f32)) {
        self.coarse = (self.coarse.0 + out, self.coarse.1 + mic);
        self.held += 1;
        if self.held < COARSE {
            return;
        }
        let (out, mic) = self.coarse;
        (self.held, self.coarse) = (0, (0.0, 0.0));
        // The newest stands first, and the matches count shifts from it.
        let head = SHIFTS - 1 - self.looked % SHIFTS;
        self.out[head] = out;
        self.out[head + SHIFTS] = out;
        for (matched, went) in self.matches.iter_mut().zip(&self.out[head..]) {
            *matched += went * mic;
        }
        self.energy = (self.energy.0 + out * out, self.energy.1 + mic * mic);
        self.looked += 1;
        if self.looked == LOOK {
            self.look();
        }
    }
}
