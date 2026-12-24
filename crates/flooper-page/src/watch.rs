//! What the page's script asks at each frame, and at each press: which sample is heard, and how the ring stands. The
//! program is told of the readings only what is news.

use clocked::Crosses;
use flooper::clicks::Found;
use flooper::heard::{Heard, Moment, Said};
use flooper::leak::Room;
use flooper::log::{Rate, Sample};
use flooper::sound::{Order, Reading};
use prodrome_json::FromJson;
use serde::Serialize;

use crate::ring::Ring;

/// What the program is told between its own acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, FromJson)]
#[serde(tag = "type")]
pub enum News {
    /// The browser had no sound ready in time.
    Gap,
    /// The microphone hears the loop.
    Leaks,
    /// The clicks were not heard.
    Unheard,
    /// The clicks came back this many samples late.
    Late { samples: u32 },
    /// The browser holds the sound, which stands at this sample.
    Held { at: u64 },
    /// The microphone went away.
    Unplugged,
    /// Another tab has kept a loop, and the device has no longer the one that this page kept.
    Elsewhere,
}

pub struct Watch {
    map: Heard,
    ring: Ring,
    told: Reading,
    missed: Option<u32>,
}

impl Watch {
    #[must_use]
    pub fn new(rate: Rate, ring: Ring) -> Self {
        Self {
            map: Heard::new(rate),
            ring,
            told: Reading::REST,
            missed: None,
        }
    }

    pub fn at(&mut self, said: Said, moment: Moment) -> Sample {
        self.map.at(said, moment)
    }

    #[must_use]
    pub fn ring(&self) -> &Ring {
        &self.ring
    }

    /// Follows what the program ordered.
    pub fn follow(&mut self, order: &[u8]) {
        match Order::arrive(order) {
            Some(Order::Decided(pressed)) => self.ring.follow(pressed),
            Some(Order::Click) | None => {}
        }
    }

    /// Takes a reading, and how often the browser had no sound ready, where it counts that. Answers what is news.
    pub fn hear(&mut self, reading: &[u8], missed: Option<u32>) -> Vec<News> {
        let Some(reading) = Reading::arrive(reading) else {
            return Vec::new();
        };
        self.ring.hear(reading);
        let before = std::mem::replace(&mut self.told, reading);
        let missed_before = std::mem::replace(&mut self.missed, missed);
        // A browser that starts its sound misses a time or two, and nobody hears it.
        let sounds = self.ring.hand(reading.at).is_some();
        let gap = missed_before.is_some_and(|before| missed.is_some_and(|now| now > before));
        let clicked = (before.clicked.times != reading.clicked.times).then_some({
            match reading.clicked.found {
                Found::Unheard => News::Unheard,
                Found::Heard(late) => News::Late {
                    samples: late.samples(),
                },
            }
        });
        let leaks = (before.room, reading.room) == (Room::Apart, Room::Leaks);
        let gap = (gap && sounds).then_some(News::Gap);
        let leaks = leaks.then_some(News::Leaks);
        gap.into_iter().chain(leaks).chain(clicked).collect()
    }
}
