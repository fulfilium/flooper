//! A press as bytes, from the page to its audio thread.

use clocked::Crosses;

use crate::Sample;
use crate::circle::Loudness;
use crate::set::{Deed, Nth, Press, Pressed};

/// The presses, by their numbers, each made of a circle and one more byte, which not every one has.
const PRESSES: [fn(Nth, u8) -> Option<Press>; 14] = [
    |_, _| Some(Press::New),
    |_, _| Some(Press::Finish),
    |nth, _| Some(Press::One(nth, Deed::Layer)),
    |nth, _| Some(Press::One(nth, Deed::Switch)),
    |nth, tenths| Some(Press::One(nth, Deed::Loudness(Loudness::new(tenths)?))),
    |nth, _| Some(Press::One(nth, Deed::Undo)),
    |nth, _| Some(Press::One(nth, Deed::PutBack)),
    |nth, _| Some(Press::One(nth, Deed::Clear)),
    |nth, _| Some(Press::One(nth, Deed::Restore)),
    |_, _| Some(Press::Drop),
    |_, _| Some(Press::Stop),
    |_, _| Some(Press::Play),
    |nth, _| Some(Press::One(nth, Deed::Tap)),
    |nth, part| Some(Press::Part(nth, part)),
];

/// The sample, the number of the press, the circle, and the tenths of a loudness or the place of a part.
type Told = ((Sample, u8), (u8, u8));

impl Press {
    fn told(self) -> (u8, Nth, u8) {
        let circle = |number, nth| (number, nth, 0);
        let all = |number| circle(number, Nth(0));
        match self {
            Press::New => all(0),
            Press::Finish => all(1),
            Press::One(nth, Deed::Layer) => circle(2, nth),
            Press::One(nth, Deed::Switch) => circle(3, nth),
            Press::One(nth, Deed::Loudness(loudness)) => (4, nth, loudness.tenths()),
            Press::One(nth, Deed::Undo) => circle(5, nth),
            Press::One(nth, Deed::PutBack) => circle(6, nth),
            Press::One(nth, Deed::Clear) => circle(7, nth),
            Press::One(nth, Deed::Restore) => circle(8, nth),
            Press::Drop => all(9),
            Press::Stop => all(10),
            Press::Play => all(11),
            Press::One(nth, Deed::Tap) => circle(12, nth),
            Press::Part(nth, part) => (13, nth, part),
        }
    }
}

impl Crosses for Pressed {
    const LEN: usize = Told::LEN;

    fn depart(&self, out: &mut [u8]) {
        let (number, Nth(nth), more) = self.press.told();
        ((self.at, number), (nth, more)).depart(out);
    }

    fn arrive(bytes: &[u8]) -> Option<Self> {
        let ((at, number), (nth, more)) = Told::arrive(bytes)?;
        let press = PRESSES.get(usize::from(number))?;
        Some(Pressed {
            at,
            press: press(Nth(nth), more)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_arrives_as_it_left() {
        for press in PRESSES {
            let pressed = Pressed {
                at: -7,
                press: press(Nth(3), 11).unwrap(),
            };
            let mut bytes = [0; Pressed::LEN];
            pressed.depart(&mut bytes);
            let arrived = Pressed::arrive(&bytes);
            assert_eq!(arrived, Some(pressed), "{pressed:?}");
        }
    }
}
