//! A performance, written down by the second.

use crate::{Event, Finger, Hammer, Key, Performance, Rate, Share, Speed};

pub struct Page {
    rate: f64,
    events: Vec<(usize, Event)>,
}

impl Page {
    #[must_use]
    pub fn new(rate: Rate) -> Self {
        Self {
            rate: f64::from(rate.get()),
            events: Vec::new(),
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn at(&mut self, second: f64, event: Event) {
        self.events.push(((second * self.rate) as usize, event));
    }

    /// A key of the 88 goes down for `long` seconds. At a speed of 0 no hammer flies.
    pub fn note(&mut self, second: f64, number: u8, finger: u8, speed: f32, long: f64) {
        let key = Key::midi(number).expect("a key");
        let finger = Finger::new(finger).expect("sixteen fingers");
        let hammer = Speed::new(speed).map_or(Hammer::Stays, Hammer::Flies);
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

    #[must_use]
    pub fn performance(self) -> Performance {
        Performance::new(self.events)
    }
}
