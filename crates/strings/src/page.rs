//! A performance, written down by the second.

use crate::{Event, Finger, Hammer, Key, Performance, Rate, Share};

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

    /// A key goes down for `long` seconds.
    pub fn note(&mut self, second: f64, key: Key, finger: Finger, hammer: Hammer, long: f64) {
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
