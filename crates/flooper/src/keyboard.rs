//! The strings, played from keyboards. A driver's thread reads each keyboard's bytes ([`Keyboard`]), gives every message the
//! sample at which it acts, and sends it to the audio thread, where [`Played`] keeps what the hands do and moves the strings.

use clocked::{Clock, Machine, Queue, Read, Tick};
use mpe::{Channel, Message, Mpe, Parser, Says, U7, Wide};
use strings::{Bend, Event, Finger, Hammer, Key, Place, Share, Speed, Strings, Touch};

use crate::log::Sample;

/// What a key says when it is held and pressed deeper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Deeper {
    /// The channel's pressure, as MPE has it.
    Pressure,
    /// Controller 74. The channel's pressure is then the first part of the way down, which the strike has told already.
    Slide,
}

/// The controller of the third dimension.
const SLIDE: u8 = 74;

/// One keyboard's bytes, read into messages that say the same whatever its maker chose: pressure is a key pressed deeper.
#[derive(Clone, Copy, Debug)]
pub struct Keyboard {
    parser: Parser,
    deeper: Deeper,
}

impl Keyboard {
    /// The keyboard that the system calls `name`. An Osmose sends its "aftertouch" as controller 74 (its manual, page 52).
    #[must_use]
    pub fn named(name: &str) -> Self {
        let deeper = if name.to_ascii_lowercase().contains("osmose") {
            Deeper::Slide
        } else {
            Deeper::Pressure
        };
        Self {
            parser: Parser::default(),
            deeper,
        }
    }

    /// The message that ends with `byte`.
    pub fn read(&mut self, byte: u8) -> Option<Message> {
        let Message { channel, says } = self.parser.read(byte)?;
        let says = match (self.deeper, says) {
            (Deeper::Slide, Says::Pressure(_)) => return None,
            (Deeper::Slide, Says::Control { controller, value }) if controller.get() == SLIDE => {
                Says::Pressure(value)
            }
            (Deeper::Slide | Deeper::Pressure, says) => says,
        };
        Some(Message { channel, says })
    }
}

/// A message, and the sample at which it acts. One that arrives after its sample acts at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sent {
    pub at: Sample,
    pub message: Message,
}

/// The messages that may wait for the audio thread.
pub const WAITING: usize = 1024;

/// The most events that one message makes: each of [`Mpe`]'s is three at most here.
const MOST: usize = 3 * Mpe::MOST;

/// Of the length of a string: near where the hammers strike.
const STRUCK: f32 = 0.12;

/// What the hands do, as what happens to the strings.
#[derive(Clone, Copy, Debug)]
pub struct Hands {
    mpe: Mpe,
    zones: [Wide; Channel::COUNT],
}

impl Default for Hands {
    fn default() -> Self {
        Self {
            mpe: Mpe::default(),
            zones: [Wide::REST; Channel::COUNT],
        }
    }
}

fn share(part: U7) -> Share {
    Share::nearest(f32::from(part.get()) / 127.0)
}

/// The hammer's own place in the middle, nearer to the end below it, and up to the half of the string above it.
fn touch(slide: U7) -> Touch {
    let (near, half) = (*Place::RANGE.start(), *Place::RANGE.end());
    let from = f32::from(slide.get()) - 64.0;
    if slide == U7::MIDDLE {
        Touch::Hammer
    } else if from < 0.0 {
        Touch::At(Place::nearest(STRUCK + (STRUCK - near) * from / 64.0))
    } else {
        Touch::At(Place::nearest(STRUCK + (half - STRUCK) * from / 63.0))
    }
}

impl Hands {
    /// Takes `message`, and gives `to` what happens to the strings, in order. A note that the 88 keys do not have is nothing.
    pub fn hear(&mut self, message: Message, to: &mut impl FnMut(Event)) {
        let Self { mpe, zones } = self;
        mpe.hear(message, &mut |event| match event {
            mpe::Event::Strike {
                channel,
                note,
                velocity,
            } => {
                if let Some(key) = Key::midi(note.get()) {
                    // The slowest that a keyboard can say is a key that threw no hammer.
                    let hammer = match velocity.get() {
                        1 => Hammer::Stays,
                        velocity => Hammer::Flies(Speed::midi(velocity)),
                    };
                    to(Event::Down {
                        key,
                        finger: finger(channel),
                        hammer,
                    });
                }
            }
            mpe::Event::Release {
                channel,
                note,
                velocity,
            } => {
                if let Some(key) = Key::midi(note.get()) {
                    // The middle, which a keyboard says that does not measure it, and all above are at once.
                    let slowness = Share::nearest(1.0 - f32::from(velocity.get()) / 64.0);
                    to(Event::Up {
                        key,
                        finger: finger(channel),
                        slowness,
                    });
                }
            }
            mpe::Event::LetGo(channel) => to(Event::LetGo(finger(channel))),
            mpe::Event::Hand { channel, hand } => {
                let finger = finger(channel);
                to(Event::Bend {
                    finger,
                    by: Bend::nearest(hand.bend),
                });
                to(Event::Press {
                    finger,
                    depth: share(hand.pressure),
                });
                to(Event::Slide {
                    finger,
                    to: touch(hand.slide),
                });
            }
            // There is one instrument, with one pedal and one lever for all its strings. The zones share them: the pedal is as
            // deep as the deepest, and the levers add.
            mpe::Event::Zone { manager, wide } => {
                zones[manager.index()] = wide;
                let bend = zones.iter().map(|zone| zone.bend).sum();
                let pedal = zones.iter().map(|zone| zone.pedal).max();
                to(Event::BendAll(Bend::nearest(bend)));
                to(Event::Pedal(share(pedal.unwrap_or(U7::ZERO))));
            }
        });
    }
}

/// The finger of a channel: there are as many.
fn finger(channel: Channel) -> Finger {
    Finger::ALL[channel.index()]
}

/// The strings on the audio clock, and the end of the queue by which the messages come.
pub struct Played<C: Clock> {
    hands: Hands,
    strings: Strings<C>,
    sent: Read<C, Queue<Sent, WAITING>>,
    /// What happens at this sample. Its room is made once.
    now: Vec<Event>,
}

/// How many events one sample takes. Messages that would make more act at the next one.
const ROOM: usize = 4 * MOST;

impl<C: Clock> Played<C> {
    #[must_use]
    pub fn new(strings: Strings<C>, sent: Read<C, Queue<Sent, WAITING>>) -> Self {
        Self {
            hands: Hands::default(),
            strings,
            sent,
            now: Vec::with_capacity(ROOM),
        }
    }
}

impl<C: Clock> Machine for Played<C> {
    type Clock = C;
    type In<'t> = ();
    type Out = [f32; 2];

    fn step(&mut self, t: Tick<C>, (): ()) -> [f32; 2] {
        self.now.clear();
        while self.now.len() + MOST <= ROOM
            && let Some(sent) = self.sent.pop_if(t, |sent| sent.at.0 <= t.n())
        {
            let now = &mut self.now;
            self.hands.hear(sent.message, &mut |event| now.push(event));
        }
        self.strings.step(t, &self.now)
    }
}

#[cfg(test)]
mod tests {
    use clocked::{Runner, laws, queue};
    use strings::{Performance, Player, Rate};

    use super::*;
    use crate::stepped::{Beside, Stepped};

    fn events(name: &str, bytes: &[u8]) -> Vec<Event> {
        let (mut keyboard, mut hands, mut events) =
            (Keyboard::named(name), Hands::default(), vec![]);
        for message in bytes.iter().filter_map(|&byte| keyboard.read(byte)) {
            hands.hear(message, &mut |event| events.push(event));
        }
        events
    }

    fn pressed(events: &[Event]) -> Vec<f32> {
        let depth = |event: &Event| {
            if let Event::Press { depth, .. } = event {
                Some(depth.get())
            } else {
                None
            }
        };
        events.iter().filter_map(depth).collect()
    }

    #[test]
    fn a_key_pressed_deeper_is_the_same_on_every_keyboard() {
        let (pressure, slide) = ([0xD1, 127], [0xB1, 74, 127]);
        assert_eq!(pressed(&events("Any", &pressure)), [1.0]);
        assert_eq!(pressed(&events("Any", &slide)), [0.0]);
        assert_eq!(pressed(&events("Osmose Port 1", &pressure)), []);
        assert_eq!(pressed(&events("Osmose Port 1", &slide)), [1.0]);
    }

    #[test]
    fn a_keyboard_says_how_the_hammer_flies() {
        let hammer = |velocity| match events("Any", &[0x91, 60, velocity])[..] {
            [Event::Down { hammer, .. }] => hammer,
            ref events => panic!("{events:?}"),
        };
        assert_eq!(hammer(1), Hammer::Stays);
        assert_eq!(hammer(52), Hammer::Flies(Speed::new(1.0).expect("a speed")));
        assert_eq!(
            hammer(127),
            Hammer::Flies(Speed::new(8.0).expect("a speed"))
        );
        assert_eq!(events("Any", &[0x91, 20, 90, 0x91, 109, 90]), []);
    }

    /// Two zones share the one pedal and the one lever.
    #[test]
    fn the_deepest_pedal_counts_and_the_levers_add() {
        let zones = [0xB0, 101, 0, 100, 6, 6, 5, 0xBF, 101, 0, 100, 6, 6, 5];
        let both = [0xB0, 64, 127, 0xBF, 64, 9, 0xE0, 127, 127, 0xEF, 127, 127];
        let events = events("Any", &[&zones[..], &both].concat());
        let last = [Event::BendAll(Bend::nearest(4.0)), Event::Pedal(Share::ALL)];
        assert_eq!(events[events.len() - 2..], last);
    }

    /// What arrives from the keyboard sounds as the list of what it does, each at its own sample, wherever the blocks are cut.
    /// And the audio thread allocates nothing.
    #[test]
    fn a_message_acts_at_its_sample() {
        let bytes: [(u32, &[u8]); 7] = [
            (0, &[0xB0, 64, 127, 0x91, 40, 90]),
            (701, &[0x92, 64, 110, 0xE2, 9, 70]),
            (1999, &[0xD2, 80]),
            (2000, &[0x82, 64, 10]),
            (2001, &[0xB0, 64, 0, 0x81, 40, 0]),
            (3500, &[0x93, 70, 1, 0xD3, 127]),
            (
                4100,
                &[
                    0xD0, 1, 0xD0, 2, 0xD0, 3, 0xD0, 4, 0xD0, 5, 0xD0, 6, 0xD0, 7, 0xD0, 8,
                ],
            ),
        ];
        let (mut write, read) = queue::<Beside, Stepped, _, WAITING>();
        let rate = Rate::new(48_000).expect("a rate");
        let mut played = Played::new(Strings::new(rate), read);
        let (mut beside, mut runner) = (Runner::new(Beside), Runner::new(Stepped));
        let (mut keyboard, mut hands, mut list) =
            (Keyboard::named("Any"), Hands::default(), vec![]);
        for (at, bytes) in bytes {
            for message in bytes.iter().filter_map(|&byte| keyboard.read(byte)) {
                let sent = Sent {
                    at: Sample(at.into()),
                    message,
                };
                assert_eq!(write.push(beside.tick(), sent), Ok(()));
                hands.hear(message, &mut |event| list.push((at as usize, event)));
            }
        }
        let mut out = vec![[0.0; 2]; 8000];
        let ((), made) = laws::allocations(|| {
            let mut left = &mut out[..];
            for cut in [1, 128, 77, 700].into_iter().cycle() {
                let (block, rest) = left.split_at_mut(cut.min(left.len()));
                runner.run(&mut played, &[(); 700][..block.len()], block);
                left = rest;
                if left.is_empty() {
                    break;
                }
            }
        });
        assert_eq!(made, 0);
        let performance = Performance::new(list);
        let mut want = vec![[0.0; 2]; out.len()];
        Player::new(rate, &performance).block(&mut want);
        assert!(want[4000..].iter().any(|[left, _]| left.abs() > 1e-4));
        assert_eq!(out, want);
    }
}
