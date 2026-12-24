//! The messages of a channel, as bytes.

/// A number of seven bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct U7(u8);

impl U7 {
    pub const ZERO: Self = Self(0);
    pub const MIDDLE: Self = Self(64);
    pub const GREATEST: Self = Self(127);

    #[must_use]
    pub fn new(number: u8) -> Option<Self> {
        (number <= Self::GREATEST.0).then_some(Self(number))
    }

    #[must_use]
    pub fn get(self) -> u8 {
        self.0
    }

    /// The sum of this and how far `other` is from the middle, as near as seven bits come to it.
    #[must_use]
    pub fn shifted(self, other: Self) -> Self {
        Self(
            (self.0 + other.0)
                .saturating_sub(Self::MIDDLE.0)
                .min(Self::GREATEST.0),
        )
    }
}

/// How fast a key went down, from 1: MIDI says with a 0 that it went up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Struck(U7);

impl Struck {
    #[must_use]
    pub fn new(velocity: U7) -> Option<Self> {
        (velocity != U7::ZERO).then_some(Self(velocity))
    }

    #[must_use]
    pub fn get(self) -> u8 {
        self.0.0
    }
}

/// One of the sixteen channels, counted from 0. The specification counts them from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel(u8);

impl Channel {
    pub const COUNT: usize = 16;

    fn of(status: u8) -> Self {
        Self(status & 0x0F)
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..=0x0F).map(Self)
    }

    #[must_use]
    pub fn number(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message {
    pub channel: Channel,
    pub says: Says,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says {
    Down {
        note: U7,
        velocity: Struck,
    },
    Up {
        note: U7,
        velocity: U7,
    },
    Control {
        controller: U7,
        value: U7,
    },
    Pressure(U7),
    /// Fourteen bits, the least part first.
    Bend(U7, U7),
}

impl Message {
    /// The bytes that [`Parser`] reads as this message.
    #[must_use]
    pub fn bytes(self) -> Vec<u8> {
        let status = |kind: u8| kind | self.channel.0;
        match self.says {
            Says::Up { note, velocity } => vec![status(0x80), note.0, velocity.0],
            Says::Down { note, velocity } => vec![status(0x90), note.0, velocity.get()],
            Says::Control { controller, value } => vec![status(0xB0), controller.0, value.0],
            Says::Pressure(pressure) => vec![status(0xD0), pressure.0],
            Says::Bend(least, most) => vec![status(0xE0), least.0, most.0],
        }
    }

    /// What a keyboard says when nobody plays it. Whoever hears that a keyboard is gone says this for it.
    pub fn rest() -> impl Iterator<Item = Self> {
        let says = |controller| Says::Control {
            controller: U7(controller),
            value: U7::ZERO,
        };
        Channel::all()
            .flat_map(move |channel| [says(121), says(123)].map(|says| Self { channel, says }))
    }
}

/// What came of a message so far.
#[derive(Clone, Copy, Debug)]
enum Read {
    /// No channel's status. What follows is not for us.
    Nothing,
    Status(u8),
    First(u8, U7),
}

/// Reads one keyboard's bytes, wherever they are cut. A status holds until the next one, and the messages of the clock may
/// stand inside of others.
#[derive(Clone, Copy, Debug)]
pub struct Parser(Read);

impl Default for Parser {
    fn default() -> Self {
        Self(Read::Nothing)
    }
}

impl Parser {
    /// The message that ends with `byte`.
    pub fn read(&mut self, byte: u8) -> Option<Message> {
        let Some(data) = U7::new(byte) else {
            match byte {
                0xF8.. => {}
                0xF0.. => self.0 = Read::Nothing,
                _ => self.0 = Read::Status(byte),
            }
            return None;
        };
        let (status, first) = match self.0 {
            Read::Nothing => return None,
            // A program's number is alone, and so is a pressure.
            Read::Status(status) if status & 0xE0 == 0xC0 => (status, data),
            Read::Status(status) => {
                self.0 = Read::First(status, data);
                return None;
            }
            Read::First(status, first) => (status, first),
        };
        self.0 = Read::Status(status);
        let says = match status & 0xF0 {
            0x80 => Says::Up {
                note: first,
                velocity: data,
            },
            0x90 => Struck::new(data).map_or(
                // What MIDI gives a keyboard that does not say how fast a key went up.
                Says::Up {
                    note: first,
                    velocity: U7::MIDDLE,
                },
                |velocity| Says::Down {
                    note: first,
                    velocity,
                },
            ),
            0xB0 => Says::Control {
                controller: first,
                value: data,
            },
            0xD0 => Says::Pressure(data),
            0xE0 => Says::Bend(first, data),
            _ => return None,
        };
        Some(Message {
            channel: Channel::of(status),
            says,
        })
    }
}
