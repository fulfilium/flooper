//! The state of the channels, and what each message changes of it.

use crate::message::{Channel, Message, Says, Struck, U7};

/// What a finger does to the notes of its channel, now or later.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    /// In semitones, without the zone's own.
    pub bend: f32,
    pub pressure: U7,
    /// Controller 74, whose middle is 64.
    pub slide: U7,
}

impl Hand {
    pub const REST: Self = Self {
        bend: 0.0,
        pressure: U7::ZERO,
        slide: U7::MIDDLE,
    };
}

/// What reaches every note of a zone, also those that no finger holds any more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wide {
    /// In semitones.
    pub bend: f32,
    pub pedal: U7,
}

impl Wide {
    pub const REST: Self = Self {
        bend: 0.0,
        pedal: U7::ZERO,
    };
}

/// A channel holds the notes that were struck on it. One that manages no other is a zone by itself, as in MIDI without MPE.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Strike {
        channel: Channel,
        note: U7,
        velocity: Struck,
    },
    Release {
        channel: Channel,
        note: U7,
        velocity: U7,
    },
    /// All notes that the channel holds are released.
    LetGo(Channel),
    Hand {
        channel: Channel,
        hand: Hand,
    },
    /// What the zone that `manager` manages does. A channel that manages none any more is at rest.
    Zone {
        manager: Channel,
        wide: Wide,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Lower,
    Upper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Manager(Side),
    Member(Side),
    /// In no zone of MPE.
    Alone,
}

/// How many members each zone has. No channel is in both: the lower one's are counted up from 1, the upper one's down from 14.
#[derive(Clone, Copy, Debug)]
struct Zones {
    lower: u8,
    upper: u8,
}

impl Zones {
    fn role(self, channel: Channel) -> Role {
        let (from_low, from_high) = (channel.number(), 15 - channel.number());
        if self.lower > 0 && from_low == 0 {
            Role::Manager(Side::Lower)
        } else if from_low <= self.lower && self.lower > 0 {
            Role::Member(Side::Lower)
        } else if self.upper > 0 && from_high == 0 {
            Role::Manager(Side::Upper)
        } else if from_high <= self.upper && self.upper > 0 {
            Role::Member(Side::Upper)
        } else {
            Role::Alone
        }
    }

    /// The zone on `side` with `members`, 15 at most. The other one loses the channels that this one takes.
    fn with(self, side: Side, members: u8) -> Self {
        let left = |other: u8| {
            if members == 0 {
                other
            } else {
                other.min(14_u8.saturating_sub(members))
            }
        };
        match side {
            Side::Lower => Self {
                lower: members,
                upper: left(self.upper),
            },
            Side::Upper => Self {
                lower: left(self.lower),
                upper: members,
            },
        }
    }
}

/// A registered parameter, as its two controllers name it.
type Parameter = (U7, U7);

const NONE: Parameter = (U7::GREATEST, U7::GREATEST);

/// What one channel said last.
#[derive(Clone, Copy, Debug)]
struct Said {
    /// From -1 to 1.
    wheel: f32,
    /// How far the wheel reaches: semitones, and cents above them.
    reach: (u8, u8),
    pressure: U7,
    slide: U7,
    pedal: U7,
    asked: Parameter,
}

impl Said {
    fn rest(role: Role) -> Self {
        Self {
            wheel: 0.0,
            reach: match role {
                Role::Member(_) => (48, 0),
                Role::Manager(_) | Role::Alone => (2, 0),
            },
            pressure: U7::ZERO,
            slide: U7::MIDDLE,
            pedal: U7::ZERO,
            asked: NONE,
        }
    }

    fn bend(self) -> f32 {
        let (semitones, cents) = self.reach;
        self.wheel * (f32::from(semitones) + f32::from(cents) / 100.0)
    }
}

/// Reads the messages of one keyboard.
#[derive(Clone, Copy, Debug)]
pub struct Mpe {
    zones: Zones,
    said: [Said; Channel::COUNT],
}

impl Default for Mpe {
    /// The lower zone with all channels, which the specification recommends (2.2.2). A keyboard without MPE sends on channel 1,
    /// the manager's, and is read right.
    fn default() -> Self {
        let zones = Zones {
            lower: 15,
            upper: 0,
        };
        let mut said = [Said::rest(Role::Alone); Channel::COUNT];
        for channel in Channel::all() {
            said[channel.index()] = Said::rest(zones.role(channel));
        }
        Self { zones, said }
    }
}

impl Mpe {
    /// The most events that one message makes: each channel lets go, and tells its hand and its zone.
    pub const MOST: usize = 3 * Channel::COUNT;

    /// Whether what `manager` says reaches the notes of `channel`: its own, and those of its members.
    fn manages(&self, manager: Channel, channel: Channel) -> bool {
        manager == channel
            || self.zones.role(manager) == Role::Manager(Side::Lower)
                && self.zones.role(channel) == Role::Member(Side::Lower)
            || self.zones.role(manager) == Role::Manager(Side::Upper)
                && self.zones.role(channel) == Role::Member(Side::Upper)
    }

    fn is_member(&self, channel: Channel) -> bool {
        matches!(self.zones.role(channel), Role::Member(_))
    }

    /// What the finger of `channel` does, together with what its manager says for all: the sum of the slides, as each differs
    /// from the middle, and the greater pressure. The two bends stay apart, since the manager's holds on after the note's end.
    #[must_use]
    pub fn hand(&self, channel: Channel) -> Hand {
        let said = self.said[channel.index()];
        let manager = match self.zones.role(channel) {
            Role::Manager(_) | Role::Alone => {
                return Hand {
                    bend: 0.0,
                    pressure: said.pressure,
                    slide: said.slide,
                };
            }
            Role::Member(Side::Lower) => self.said[0],
            Role::Member(Side::Upper) => self.said[Channel::COUNT - 1],
        };
        Hand {
            bend: said.bend(),
            pressure: said.pressure.max(manager.pressure),
            slide: said.slide.shifted(manager.slide),
        }
    }

    /// What `channel` does to all notes of its zone.
    #[must_use]
    pub fn wide(&self, channel: Channel) -> Wide {
        let said = self.said[channel.index()];
        match self.zones.role(channel) {
            Role::Member(_) => Wide::REST,
            Role::Manager(_) | Role::Alone => Wide {
                bend: said.bend(),
                pedal: said.pedal,
            },
        }
    }

    /// The keyboard is gone. The next one begins as every keyboard does.
    pub fn leave(&mut self, to: &mut impl FnMut(Event)) {
        *self = Self::default();
        self.rest(to);
    }

    /// All hands and feet leave the keyboard. How it was set, its zones and how far its wheels reach, stays.
    pub fn rest(&mut self, to: &mut impl FnMut(Event)) {
        for said in &mut self.said {
            *said = Said {
                reach: said.reach,
                ..Said::rest(Role::Alone)
            };
        }
        Channel::all().for_each(|channel| to(Event::LetGo(channel)));
        self.tell_all(to);
    }

    /// Takes `message`, and gives `to` what it does, in order.
    pub fn hear(&mut self, message: Message, to: &mut impl FnMut(Event)) {
        let Message { channel, says } = message;
        let said = &mut self.said[channel.index()];
        match says {
            Says::Down { note, velocity } => to(Event::Strike {
                channel,
                note,
                velocity,
            }),
            Says::Up { note, velocity } => to(Event::Release {
                channel,
                note,
                velocity,
            }),
            Says::Pressure(pressure) => {
                said.pressure = pressure;
                self.tell_hands(channel, to);
            }
            Says::Bend(least, most) => {
                let wheel = f32::from(u16::from(most.get()) << 7 | u16::from(least.get())) - 8192.0;
                said.wheel = wheel / if wheel < 0.0 { 8192.0 } else { 8191.0 };
                self.tell_bend(channel, to);
            }
            Says::Control { controller, value } => self.control(channel, controller, value, to),
        }
    }

    fn control(&mut self, channel: Channel, controller: U7, value: U7, to: &mut impl FnMut(Event)) {
        let said = &mut self.said[channel.index()];
        match controller.get() {
            6 => self.enter(channel, value, to),
            // Hundredths of a semitone, where the wheel's reach was asked for.
            38 if said.asked == (U7::ZERO, U7::ZERO) && value.get() < 100 => {
                self.reach(channel, |(semitones, _)| (semitones, value.get()), to);
            }
            64 => {
                said.pedal = value;
                self.tell_zone(channel, to);
            }
            74 => {
                said.slide = value;
                self.tell_hands(channel, to);
            }
            // Parameters that are not registered.
            98 | 99 => said.asked = NONE,
            100 => said.asked.1 = value,
            101 => said.asked.0 = value,
            // All controllers but the slide, as MIDI recommends (RP-015), for the zone when the manager says it.
            121 => {
                for other in Channel::all() {
                    if !self.manages(channel, other) {
                        continue;
                    }
                    let said = &mut self.said[other.index()];
                    (said.wheel, said.pressure, said.pedal) = (0.0, U7::ZERO, U7::ZERO);
                    said.asked = NONE;
                }
                self.tell_zone(channel, to);
                self.tell_hands(channel, to);
            }
            // All sound off, and all notes off, which each change of the mode says too.
            120 | 123..=127 => self.let_go(channel, to),
            _ => {}
        }
    }

    /// The first part of a parameter's value.
    fn enter(&mut self, channel: Channel, value: U7, to: &mut impl FnMut(Event)) {
        let (most, least) = self.said[channel.index()].asked;
        match (most.get(), least.get(), channel.number()) {
            (0, 0, _) if value.get() <= 96 => self.reach(channel, |_| (value.get(), 0), to),
            (0, 6, 0) if value.get() <= 15 => self.configure(Side::Lower, value.get(), to),
            (0, 6, 15) if value.get() <= 15 => self.configure(Side::Upper, value.get(), to),
            _ => {}
        }
    }

    /// Changes how far the wheel of `channel` reaches, and those of all members when it is one (2.2.5).
    fn reach(
        &mut self,
        channel: Channel,
        to_reach: impl Fn((u8, u8)) -> (u8, u8),
        to: &mut impl FnMut(Event),
    ) {
        let role = self.zones.role(channel);
        for other in Channel::all() {
            let both = self.is_member(channel) && self.zones.role(other) == role;
            if other == channel || both {
                let reach = &mut self.said[other.index()].reach;
                *reach = to_reach(*reach);
                self.tell_bend(other, to);
            }
        }
    }

    /// Notes stop and controls rest on each channel that enters or leaves a zone (2.2.3). No pedal holds a note over that. The zone's wheels reach as far as
    /// they do at first (2.2.5).
    fn configure(&mut self, side: Side, members: u8, to: &mut impl FnMut(Event)) {
        let before = self.zones;
        self.zones = before.with(side, members);
        for channel in Channel::all() {
            let role = self.zones.role(channel);
            let said = &mut self.said[channel.index()];
            if role != before.role(channel) {
                *said = Said::rest(role);
                to(Event::LetGo(channel));
            } else if role == Role::Manager(side) || role == Role::Member(side) {
                said.reach = Said::rest(role).reach;
            }
        }
        if Channel::all().any(|channel| self.zones.role(channel) != before.role(channel)) {
            self.said.iter_mut().for_each(|said| said.pedal = U7::ZERO);
        }
        self.tell_all(to);
    }

    /// Tells what each hand and each zone is now, to whoever has not heard it.
    pub fn tell_all(&self, to: &mut impl FnMut(Event)) {
        for channel in Channel::all() {
            to(Event::Hand {
                channel,
                hand: self.hand(channel),
            });
            to(Event::Zone {
                manager: channel,
                wide: self.wide(channel),
            });
        }
    }

    fn tell_bend(&self, channel: Channel, to: &mut impl FnMut(Event)) {
        if self.is_member(channel) {
            self.tell_hands(channel, to);
        } else {
            self.tell_zone(channel, to);
        }
    }

    /// The hands that hear `channel`.
    fn tell_hands(&self, channel: Channel, to: &mut impl FnMut(Event)) {
        for channel in Channel::all().filter(|&other| self.manages(channel, other)) {
            to(Event::Hand {
                channel,
                hand: self.hand(channel),
            });
        }
    }

    /// Nothing, when `channel` is a member: a pedal is the manager's (2.3.1).
    fn tell_zone(&self, channel: Channel, to: &mut impl FnMut(Event)) {
        if !self.is_member(channel) {
            to(Event::Zone {
                manager: channel,
                wide: self.wide(channel),
            });
        }
    }

    fn let_go(&self, channel: Channel, to: &mut impl FnMut(Event)) {
        for channel in Channel::all().filter(|&other| self.manages(channel, other)) {
            to(Event::LetGo(channel));
        }
    }
}
