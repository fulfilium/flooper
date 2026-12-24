//! From the instrument to the loudspeaker: a volume, and a limit at full.

use std::marker::PhantomData;

use clocked::{Clock, Machine, Tick};

use crate::log::Rate;

/// The volume that the instrument starts with, 12 dB: a soft chord is heard, and only what is loud with many strings meets the limit.
pub const VOLUME: f32 = 4.0;

/// How fast the sound comes back after it was turned down: the natural logarithm of its growth in a second, which is 10 dB.
const BACK: f32 = 1.15;

/// Multiplies by a volume, and turns both ears down together while one of them would be above full.
///
/// Nothing that comes out is above 1. What never comes above 1 times the volume is only multiplied. The limit does not look ahead,
/// so the first wave that is too loud is cut at its top, and the next ones are only softer.
pub struct Loud<C> {
    volume: f32,
    /// By how much it is turned down, from 0 to 1.
    down: f32,
    back: f32,
    clock: PhantomData<C>,
}

impl<C: Clock> Loud<C> {
    #[must_use]
    pub fn new(rate: Rate, volume: f32) -> Self {
        // A rate has far fewer than 24 bits.
        #[allow(clippy::cast_precision_loss)]
        let rate = rate.hertz() as f32;
        Self {
            volume,
            down: 1.0,
            back: 1.0 + BACK / rate,
            clock: PhantomData,
        }
    }
}

impl<C: Clock> Machine for Loud<C> {
    type Clock = C;
    type In<'t> = [f32; 2];
    type Out = [f32; 2];

    fn step(&mut self, _: Tick<C>, ears: [f32; 2]) -> [f32; 2] {
        let ears = ears.map(|x| x * self.volume);
        let most = ears[0].abs().max(ears[1].abs()).max(1.0);
        self.down = (self.down * self.back).min(1.0 / most);
        ears.map(|x| x * self.down)
    }
}

#[cfg(test)]
mod tests {
    use clocked::Runner;
    use proptest::prelude::*;

    use std::num::NonZeroU32;

    use super::*;
    use crate::stepped::Stepped;

    const RATE: Rate = Rate(NonZeroU32::new(48_000).unwrap());

    fn made(sound: &[[f32; 2]]) -> Vec<[f32; 2]> {
        let mut loud = Loud::<Stepped>::new(RATE, VOLUME);
        let mut out = vec![[0.0; 2]; sound.len()];
        Runner::new(Stepped).run(&mut loud, sound, &mut out);
        out
    }

    proptest! {
        #[test]
        fn nothing_is_above_full(sound in prop::collection::vec([-9.0_f32..9.0, -9.0_f32..9.0], 0..300)) {
            for ear in made(&sound).into_iter().flatten() {
                prop_assert!(ear.abs() <= 1.0, "{ear}");
            }
        }

        #[test]
        fn what_has_room_is_only_multiplied(sound in prop::collection::vec([-0.25_f32..=0.25, -0.25_f32..=0.25], 0..300)) {
            let want: Vec<_> = sound.iter().map(|ears| ears.map(|x| x * VOLUME)).collect();
            prop_assert_eq!(made(&sound), want);
        }
    }
}
