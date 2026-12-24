//! One performance that is as hard as two hands, a foot and fifteen bending fingers can make it. The measurements run it.

use crate::{Bend, Event, Finger, Hammer, Key, Performance, Place, Rate, Share, Speed, Touch};

/// How long it takes, in seconds.
pub const SECONDS: usize = 16;

/// The pedal, the lowest octaves struck hard, wide chords, repeated notes, and fifteen fingers that each bend, press and slide
/// a hundred times a second, and not at the same samples. Then the pedal comes up, and all dampers fall at once.
#[must_use]
pub fn performance(rate: Rate) -> Performance {
    let mut played = Played {
        rate: f64::from(rate.get()),
        events: Vec::new(),
    };
    played.at(0.0, Event::Pedal(Share::ALL));
    for step in 0..24_u8 {
        played.note(f64::from(step) * 0.05, 21 + step, step % 15, 6.0, 0.1);
    }
    for chord in 0..40_u8 {
        for voice in 0..15_u8 {
            let number = 21 + (chord % 13 * 7 + voice * 6) % 88;
            played.note(1.5 + f64::from(chord) * 0.1, number, voice, 5.0, 0.08);
        }
    }
    for again in 0..60_u8 {
        for voice in 0..4_u8 {
            played.note(
                5.5 + f64::from(again) * 0.05,
                36 + voice * 12,
                voice,
                4.0,
                0.04,
            );
        }
    }
    for finger in 0..15_u8 {
        let number = 28 + finger * 4;
        played.note(8.6, number, finger, 5.0, 5.4);
        for step in 0..500_u16 {
            let time = 8.7 + f64::from(step) * 0.01 + f64::from(finger) * 0.0006;
            let wave = |faster: u16| {
                crate::math::sin_cos(f64::from(step * faster + u16::from(finger) * 9) * 0.05).0
                    as f32
            };
            let finger = by(finger);
            played.at(
                time,
                Event::Bend {
                    finger,
                    by: Bend::semitones(2.0 * wave(3)).expect("two semitones"),
                },
            );
            played.at(
                time,
                Event::Press {
                    finger,
                    depth: Share::new(0.5 + 0.5 * wave(2)).expect("a share"),
                },
            );
            let to = Touch::At(Place::new(0.2 + 0.1 * wave(1)).expect("a place"));
            played.at(time, Event::Slide { finger, to });
        }
    }
    played.at(14.5, Event::Pedal(Share::NONE));
    played.events.sort_by_key(|&(at, _)| at);
    played.events
}

fn by(finger: u8) -> Finger {
    Finger::new(finger).expect("sixteen fingers")
}

struct Played {
    rate: f64,
    events: Performance,
}

impl Played {
    #[allow(clippy::cast_sign_loss)]
    fn at(&mut self, second: f64, event: Event) {
        self.events.push(((second * self.rate) as usize, event));
    }

    fn note(&mut self, second: f64, number: u8, finger: u8, speed: f32, long: f64) {
        let (key, finger) = (Key::midi(number).expect("a key"), by(finger));
        let hammer = Hammer::Flies(Speed::new(speed).expect("a speed"));
        self.at(
            second,
            Event::Down {
                key,
                finger,
                hammer,
            },
        );
        self.at(
            second + long,
            Event::Up {
                key,
                finger,
                slowness: Share::NONE,
            },
        );
    }
}
