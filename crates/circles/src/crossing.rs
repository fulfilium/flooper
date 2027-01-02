//! A press as bytes, from the page to its audio thread.

use clocked::Crosses;

use crate::Sample;
use crate::band::Who;
use crate::set::{Loudness, Nth, Press, Pressed};

/// The presses, by their numbers, each made of a circle and a loudness, which not every one has.
const PRESSES: [fn(Nth, Loudness) -> Press; 14] = [
    |_, _| Press::New,
    |_, _| Press::Finish,
    |nth, _| Press::Layer(nth),
    |nth, _| Press::Switch(nth),
    Press::Loudness,
    |nth, _| Press::Undo(nth),
    |nth, _| Press::PutBack(nth),
    |nth, _| Press::Clear(nth),
    |nth, _| Press::Restore(nth),
    |_, _| Press::Keep,
    |_, _| Press::Stop,
    |_, _| Press::Play,
    |_, _| Press::Band(Who::Band),
    |_, _| Press::Band(Who::Nobody),
];

/// The sample, the number of the press, the circle and the tenths of its loudness.
type Told = ((Sample, u8), (u8, u8));

impl Press {
    fn told(self) -> (u8, Nth, Loudness) {
        const NONE: (Nth, Loudness) = (Nth(0), Loudness::AS_PLAYED);
        let (number, (nth, loudness)) = match self {
            Press::New => (0, NONE),
            Press::Finish => (1, NONE),
            Press::Layer(nth) => (2, (nth, NONE.1)),
            Press::Switch(nth) => (3, (nth, NONE.1)),
            Press::Loudness(nth, loudness) => (4, (nth, loudness)),
            Press::Undo(nth) => (5, (nth, NONE.1)),
            Press::PutBack(nth) => (6, (nth, NONE.1)),
            Press::Clear(nth) => (7, (nth, NONE.1)),
            Press::Restore(nth) => (8, (nth, NONE.1)),
            Press::Keep => (9, NONE),
            Press::Stop => (10, NONE),
            Press::Play => (11, NONE),
            Press::Band(Who::Band) => (12, NONE),
            Press::Band(Who::Nobody) => (13, NONE),
        };
        (number, nth, loudness)
    }
}

impl Crosses for Pressed {
    const LEN: usize = Told::LEN;

    fn depart(&self, out: &mut [u8]) {
        let (number, Nth(nth), loudness) = self.press.told();
        ((self.at, number), (nth, loudness.tenths())).depart(out);
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        let ((at, number), (nth, tenths)) = Told::arrive(bytes)?;
        let press = PRESSES.get(usize::from(number))?;
        Some(Pressed {
            at,
            press: press(Nth(nth), Loudness::new(tenths)?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_arrives_as_it_left() {
        for press in PRESSES {
            let loudness = Loudness::AS_PLAYED.louder().unwrap_or(Loudness::AS_PLAYED);
            let pressed = Pressed {
                at: -7,
                press: press(Nth(3), loudness),
            };
            let mut bytes = [0; Pressed::LEN];
            pressed.depart(&mut bytes);
            let arrived = Pressed::arrive(&bytes);
            assert_eq!(arrived, Some(pressed), "{pressed:?}");
        }
    }
}
