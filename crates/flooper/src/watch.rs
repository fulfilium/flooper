//! What a host that draws keeps of the sound from one frame to the next: which sample is heard, how the ring stands, and
//! what went wrong since the last reading.

use scene::Time;

use crate::heard::{Frame, Heard, Said};
use crate::leak::Room;
use crate::log::{Instrument, Pressed, Rate, Sample};
use crate::ring::Ring;
use crate::sound::Reading;

/// What can go wrong with the sound, on any host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fault {
    /// The audio thread has taken nothing for as long as there was room, so the press was not decided.
    HeldUp,
    /// It was told of a press so late that a piece of the microphone was gone.
    Behind,
    /// The device had no sound ready in time.
    Gap,
    /// The microphone hears the loop.
    Leaks,
}

impl Fault {
    /// What is wrong with this room for a person who plays this. No layer of the strings brings the old ones with it.
    #[must_use]
    pub fn of(room: Room, plays: Instrument) -> Option<Fault> {
        match (room, plays) {
            (Room::Leaks, Instrument::Microphone) => Some(Fault::Leaks),
            (Room::Leaks, Instrument::Strings) | (Room::Apart, _) => None,
        }
    }

    /// What went wrong, and one thing to do.
    #[must_use]
    pub fn says(self) -> [&'static str; 2] {
        match self {
            Fault::HeldUp => [
                "The sound is held up, and this press was not taken.",
                "Wait until it plays, then press again.",
            ],
            Fault::Behind => [
                "The sound fell behind, and a piece of what you played is missing.",
                "Record it again.",
            ],
            Fault::Gap => [
                "This device was too slow for a moment, and the sound had a gap.",
                "Close other apps and pages.",
            ],
            Fault::Leaks => [
                "The microphone hears the loop.",
                "Put on headphones, or each layer brings the old ones with it.",
            ],
        }
    }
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

    pub fn at(&mut self, said: Said, moment: Time<Frame>) -> Sample {
        self.map.at(said, moment)
    }

    #[must_use]
    pub fn ring(&self) -> &Ring {
        &self.ring
    }

    /// The last reading.
    #[must_use]
    pub fn told(&self) -> Reading {
        self.told
    }

    pub fn follow(&mut self, pressed: Pressed) {
        self.ring.follow(pressed);
    }

    /// Takes a reading, and how often the device had no sound ready, where it counts that. Answers how the microphone and the
    /// loudspeaker stand to each other when that is another way than at the reading before, and what went wrong since then.
    pub fn hear(
        &mut self,
        reading: Reading,
        missed: Option<u32>,
    ) -> (Option<Room>, impl Iterator<Item = Fault> + use<>) {
        self.ring.hear(reading);
        let before = std::mem::replace(&mut self.told, reading);
        let missed_before = std::mem::replace(&mut self.missed, missed);
        // A device that starts its sound misses a time or two, and nobody hears it.
        let sounds = self.ring.hand(reading.at).is_some();
        let gap = missed_before.is_some_and(|before| missed.is_some_and(|now| now > before));
        let room = (before.room != reading.room).then_some(reading.room);
        let faults = [
            (gap && sounds).then_some(Fault::Gap),
            reading.fell_behind(before).then_some(Fault::Behind),
        ]
        .into_iter()
        .flatten();
        (room, faults)
    }
}
