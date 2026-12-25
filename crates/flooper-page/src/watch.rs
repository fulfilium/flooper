//! [`flooper::watch::Watch`] behind the page's port: orders and readings come as bytes, and the program is told of the readings
//! only what is news.

use clocked::Crosses;
use flooper::clicks::Found;
use flooper::leak::Room;
use flooper::log::Rate;
use flooper::ring::Ring;
use flooper::sound::{Order, Reading};
use flooper::watch::{Fault, Watch as Core};
use prodrome_json::FromJson;
use serde::Serialize;

/// What the program is told between its own acts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, FromJson)]
#[serde(tag = "type")]
pub enum News {
    /// The browser had no sound ready in time.
    Gap,
    /// The microphone hears the loop from now on, and from now on it does not.
    Leaks,
    Apart,
    /// The clicks were not heard.
    Unheard,
    /// The clicks came back this many samples late.
    Late {
        samples: u32,
    },
    /// The browser holds the sound, which stands at this sample.
    Held {
        at: u64,
    },
    /// The browser lets the sound run again.
    Runs,
    /// The microphone went away.
    Unplugged,
    /// Another tab has kept a loop, and the device has no longer the one that this page kept.
    Elsewhere,
    /// These MIDI keyboards are heard now, by the names that the system gives them.
    Keyboards {
        names: Vec<String>,
    },
}

pub struct Watch(pub Core);

impl Watch {
    #[must_use]
    pub fn new(rate: Rate, ring: Ring) -> Self {
        Self(Core::new(rate, ring))
    }

    /// Follows what the program ordered.
    pub fn follow(&mut self, order: &[u8]) {
        match Order::arrive(order) {
            Some(Order::Decided(pressed)) => self.0.follow(pressed),
            Some(Order::Plays(_) | Order::Click) | None => {}
        }
    }

    /// Takes a reading, and how often the browser had no sound ready, where it counts that. Answers what is news.
    pub fn hear(&mut self, reading: &[u8], missed: Option<u32>) -> Vec<News> {
        let Some(reading) = Reading::arrive(reading) else {
            return Vec::new();
        };
        let before = self.0.told();
        let room = (before.room != reading.room).then_some(match reading.room {
            Room::Leaks => News::Leaks,
            Room::Apart => News::Apart,
        });
        let clicked = (before.clicked.times != reading.clicked.times).then_some({
            match reading.clicked.found {
                Found::Unheard => News::Unheard,
                Found::Heard(late) => News::Late {
                    samples: late.samples(),
                },
            }
        });
        let faults = self.0.hear(reading, missed);
        let news = |fault| match fault {
            Fault::Gap => Some(News::Gap),
            // The program finds these itself: the first by what `room` says and what is played, one in the answer to an order, and
            // the other when it has no room for one.
            Fault::Leaks | Fault::Behind | Fault::HeldUp => None,
        };
        faults.filter_map(news).chain(room).chain(clicked).collect()
    }
}
