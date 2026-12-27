//! The strings, played from keyboards. A driver's thread reads the bytes of [`Keyboards`], gives what each says the sample at which it
//! acts, and sends it to the audio thread, where [`Played`] keeps what the hands do and moves the strings.

use clocked::{Clock, Machine, Queue, Read, Tick};
use mpe::{Channel, Message, Mpe, Parser, Says, U7, Wide};
use strings::{Bend, Event, Finger, Hammer, Key, Place, Share, Speed, Strings};

use crate::log::{Instrument, Sample};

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
#[derive(Clone, Debug)]
struct Keyboard {
    /// What the system calls it.
    name: String,
    parser: Parser,
    deeper: Deeper,
}

/// The last words of the names of an Osmose's ports that do not say what is played: its manual (page 15) tells to use the first
/// port alone.
const BESIDE: [&str; 8] = [
    "engine",
    "interface",
    "control",
    "haken",
    "2",
    "3",
    "4",
    "5",
];

/// How Windows begins the name of each port of a device but the first, before the number.
const NOT_FIRST: &str = "midiin";

impl Keyboard {
    /// The keyboard whose port the system calls `name`, which its maker's may stand before, unless the port is one
    /// beside its keys. An Osmose sends its "aftertouch" as controller 74 (its manual, page 52).
    fn named(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        let mut words = lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty());
        let deeper = if !lower.contains("osmose") {
            Deeper::Pressure
        } else if words.clone().any(|word| word.starts_with(NOT_FIRST))
            || words.next_back().is_some_and(|last| BESIDE.contains(&last))
        {
            return None;
        } else {
            Deeper::Slide
        };
        Some(Self {
            name: name.to_owned(),
            parser: Parser::default(),
            deeper,
        })
    }

    /// The message that ends with `byte`.
    fn read(&mut self, byte: u8) -> Option<Message> {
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

/// One of the keyboards that play at once, each with sixteen fingers of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line(u8);

impl Line {
    pub const COUNT: usize = Finger::COUNT / Channel::COUNT;

    #[must_use]
    pub fn new(line: u8) -> Option<Self> {
        (usize::from(line) < Self::COUNT).then_some(Self(line))
    }

    #[must_use]
    pub fn number(self) -> u8 {
        self.0
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }

    /// The finger of a channel.
    fn finger(self, channel: Channel) -> Finger {
        Finger::ALL[self.index() * Channel::COUNT + channel.index()]
    }
}

/// What the audio thread is told of a keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Says(Message),
    /// It is gone, or it may be that some of its messages were lost. It holds nothing any more.
    Leaves,
    /// All hands leave it, and it stays as it was set.
    Rests,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Told {
    pub line: Line,
    pub what: What,
}

/// What became of a port that the system told of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plugged {
    Plays,
    /// It was there already.
    Known,
    /// It is not where the keys of its keyboard are heard.
    Beside,
    /// [`Line::COUNT`] keyboards play.
    TooMany,
}

/// The keyboards that a driver listens to, by the names `P` that the system gives their ports.
pub struct Keyboards<P>([Option<(P, Keyboard)>; Line::COUNT]);

impl<P> Default for Keyboards<P> {
    fn default() -> Self {
        Self([const { None }; Line::COUNT])
    }
}

impl<P: PartialEq> Keyboards<P> {
    fn line(&mut self, port: &P) -> Option<(Line, &mut Option<(P, Keyboard)>)> {
        let mut lines = (0..).map(Line).zip(&mut self.0);
        lines.find(|(_, slot)| slot.as_ref().is_some_and(|(known, _)| known == port))
    }

    pub fn has(&mut self, port: &P) -> bool {
        self.line(port).is_some()
    }

    /// The words for a person, of each that is listened to.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let plugged = self.0.iter().flatten();
        plugged.map(|(_, keyboard)| keyboard.name.clone()).collect()
    }

    /// Listens to `port`, whose words for a person are `name`.
    pub fn plug(&mut self, port: P, name: &str) -> Plugged {
        if self.has(&port) {
            return Plugged::Known;
        }
        let Some(keyboard) = Keyboard::named(name) else {
            return Plugged::Beside;
        };
        let Some(free) = self.0.iter_mut().find(|slot| slot.is_none()) else {
            return Plugged::TooMany;
        };
        *free = Some((port, keyboard));
        Plugged::Plays
    }

    /// What `bytes` of `port` say; nothing when nobody listens to it.
    pub fn read(&mut self, port: &P, bytes: &[u8]) -> impl Iterator<Item = Told> {
        let mut heard = self.line(port);
        bytes.iter().filter_map(move |&byte| {
            let (line, slot) = heard.as_mut()?;
            let (_, keyboard) = slot.as_mut()?;
            let what = What::Says(keyboard.read(byte)?);
            Some(Told { line: *line, what })
        })
    }

    /// `port` is gone.
    pub fn unplug(&mut self, port: &P) -> Option<Told> {
        let (line, slot) = self.line(port)?;
        *slot = None;
        Some(Told {
            line,
            what: What::Leaves,
        })
    }

    /// All that is held is let go. The keyboards are listened to as before.
    pub fn let_go(&self) -> impl Iterator<Item = Told> {
        let lines = (0..).map(Line).zip(&self.0);
        lines.filter_map(|(line, slot)| {
            slot.as_ref().map(|_| Told {
                line,
                what: What::Rests,
            })
        })
    }

    /// All are gone.
    pub fn clear(&mut self) -> impl Iterator<Item = Told> {
        let lines = (0..).map(Line).zip(&mut self.0);
        lines.filter_map(|(line, slot)| {
            slot.take().map(|_| Told {
                line,
                what: What::Leaves,
            })
        })
    }
}

/// What a keyboard says, and the sample at which it acts. What arrives after its sample acts at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sent {
    pub at: Sample,
    pub told: Told,
}

/// How much may wait for the audio thread.
pub const WAITING: usize = 256;

/// The most events that one of them makes: each of [`Mpe`]'s is three at most here.
const MOST: usize = 3 * Mpe::MOST;

/// What each manager says for its zone.
type Zones = [[Wide; Channel::COUNT]; Line::COUNT];

/// What the hands do, as what happens to the strings.
#[derive(Clone, Copy, Debug)]
pub struct Hands {
    lines: [Mpe; Line::COUNT],
    zones: Zones,
}

impl Default for Hands {
    fn default() -> Self {
        Self {
            lines: [Mpe::default(); Line::COUNT],
            zones: [[Wide::REST; Channel::COUNT]; Line::COUNT],
        }
    }
}

fn share(part: U7) -> Share {
    Share::nearest(f32::from(part.get()) / 127.0)
}

/// The hammer's own place in the middle, and each end of the way at an end of the numbers.
fn place(slide: U7) -> Place {
    let from = f32::from(slide.get()) - 64.0;
    Place::nearest(from / if from < 0.0 { 64.0 } else { 63.0 })
}

/// Gives `to` what `event` of a keyboard is for the strings, in order. A note that the 88 keys do not have is nothing.
fn strung(line: Line, zones: &mut Zones, event: mpe::Event, to: &mut impl FnMut(Event)) {
    match event {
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
                    finger: line.finger(channel),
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
                // Keyboards that do not measure it say 64, as MIDI asks, or 0. Both are at once, and so is all above 64.
                let slowness = match velocity {
                    U7::ZERO => Share::NONE,
                    velocity => Share::nearest(1.0 - f32::from(velocity.get()) / 64.0),
                };
                to(Event::Up {
                    key,
                    finger: line.finger(channel),
                    slowness,
                });
            }
        }
        mpe::Event::LetGo(channel) => to(Event::LetGo(line.finger(channel))),
        mpe::Event::Hand { channel, hand } => {
            let finger = line.finger(channel);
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
                to: place(hand.slide),
            });
        }
        // There is one instrument, with one pedal and one lever for all its strings. All zones share them: the pedal is as
        // deep as the deepest, and the levers add.
        mpe::Event::Zone { manager, wide } => {
            zones[line.index()][manager.index()] = wide;
            let bend = zones.iter().flatten().map(|zone| zone.bend).sum();
            let pedal = zones.iter().flatten().map(|zone| zone.pedal).max();
            to(Event::BendAll(Bend::nearest(bend)));
            to(Event::Pedal(share(pedal.unwrap_or(U7::ZERO))));
        }
    }
}

impl Hands {
    /// Gives `to` what happens to the strings, in order.
    pub fn hear(&mut self, Told { line, what }: Told, to: &mut impl FnMut(Event)) {
        let Self { lines, zones } = self;
        let mpe = &mut lines[line.index()];
        let mut to = |event| strung(line, zones, event, to);
        match what {
            What::Says(message) => mpe.hear(message, &mut to),
            What::Leaves => mpe.leave(&mut to),
            What::Rests => mpe.rest(&mut to),
        }
    }

    /// Tells the strings what all hands do now, when they have not heard it.
    fn tell_all(&mut self, to: &mut impl FnMut(Event)) {
        let Self { lines, zones } = self;
        for (line, mpe) in (0..).map(Line).zip(lines) {
            mpe.tell_all(&mut |event| strung(line, zones, event, to));
        }
    }
}

/// The strings on the audio clock, and the end of the queue by which the messages come.
pub struct Played<C: Clock> {
    hands: Hands,
    strings: Strings<C>,
    sent: Read<C, Queue<Sent, WAITING>>,
    /// What the person played at the sample before.
    was: Instrument,
    /// What happens at this sample. Its room is made once.
    now: Vec<Event>,
}

/// How many events one sample takes. What would make more acts at the next one.
const ROOM: usize = 4 * MOST;

impl<C: Clock> Played<C> {
    #[must_use]
    pub fn new(strings: Strings<C>, sent: Read<C, Queue<Sent, WAITING>>) -> Self {
        Self {
            hands: Hands::default(),
            strings,
            sent,
            was: Instrument::Microphone,
            now: Vec::with_capacity(ROOM),
        }
    }
}

/// It is told at each sample what the person plays. The strings hear the hands while they are it, are told what the hands do when they
/// begin to be, and are let go of when they end. A keyboard that is set or that leaves meanwhile is known all the same.
impl<C: Clock> Machine for Played<C> {
    type Clock = C;
    type In<'t> = Instrument;
    type Out = [f32; 2];

    fn step(&mut self, t: Tick<C>, plays: Instrument) -> [f32; 2] {
        self.now.clear();
        let now = &mut self.now;
        match (std::mem::replace(&mut self.was, plays), plays) {
            (Instrument::Strings, Instrument::Microphone) => {
                for line in (0..).map(Line).take(Line::COUNT) {
                    let what = What::Rests;
                    self.hands
                        .hear(Told { line, what }, &mut |event| now.push(event));
                }
            }
            (Instrument::Microphone, Instrument::Strings) => {
                self.hands.tell_all(&mut |event| now.push(event));
            }
            (Instrument::Microphone, Instrument::Microphone)
            | (Instrument::Strings, Instrument::Strings) => {}
        }
        while self.now.len() + MOST <= ROOM
            && let Some(sent) = self.sent.pop_if(t, |sent| sent.at.0 <= t.n())
        {
            match plays {
                Instrument::Microphone => self.hands.hear(sent.told, &mut |_| ()),
                Instrument::Strings => {
                    let now = &mut self.now;
                    self.hands.hear(sent.told, &mut |event| now.push(event));
                }
            }
        }
        self.strings.step(t, &self.now)
    }
}

#[cfg(test)]
mod tests {
    use clocked::{Crosses, Runner, laws, queue};
    use proptest::prelude::*;
    use strings::{Performance, Player, Rate};

    use super::*;
    use crate::stepped::{Beside, Stepped};

    fn events(name: &str, bytes: &[u8]) -> Vec<Event> {
        let (mut keyboards, mut hands, mut events) =
            (Keyboards::default(), Hands::default(), vec![]);
        assert_eq!(keyboards.plug((), name), Plugged::Plays);
        for told in keyboards.read(&(), bytes) {
            hands.hear(told, &mut |event| events.push(event));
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
        let (mut keyboards, mut hands, mut list) = (Keyboards::default(), Hands::default(), vec![]);
        assert_eq!(keyboards.plug((), "Any"), Plugged::Plays);
        for (at, bytes) in bytes {
            for told in keyboards.read(&(), bytes) {
                let sent = Sent {
                    at: Sample(at.into()),
                    told,
                };
                assert_eq!(write.push(beside.tick(), sent), Ok(()));
                hands.hear(told, &mut |event| list.push((at as usize, event)));
            }
        }
        let mut out = vec![[0.0; 2]; 8000];
        let ((), made) = laws::allocations(|| {
            let mut left = &mut out[..];
            for cut in [1, 128, 77, 700].into_iter().cycle() {
                let (block, rest) = left.split_at_mut(cut.min(left.len()));
                runner.run(
                    &mut played,
                    &[Instrument::Strings; 700][..block.len()],
                    block,
                );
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

    /// Notes, a pedal, a bend, a bow, and how far a bend reaches.
    const SAYS: [&[u8]; 9] = [
        &[0x91, 60, 110],
        &[0x81, 60, 64],
        &[0x92, 67, 90],
        &[0x82, 67, 64],
        &[0xB0, 64, 127],
        &[0xB0, 64, 0],
        &[0xE1, 9, 90],
        &[0xD1, 90],
        &[0xB1, 101, 0, 100, 0, 6, 12],
    ];

    /// The strings while these are told, and while the person plays `plays` at each sample.
    fn strings(plays: &[Instrument], told: &[Sent]) -> Vec<[f32; 2]> {
        let (mut write, read) = queue::<Beside, Stepped, _, WAITING>();
        let mut beside = Runner::new(Beside);
        for &sent in told {
            assert_eq!(write.push(beside.tick(), sent), Ok(()));
        }
        let rate = Rate::new(48_000).expect("a rate");
        let mut out = vec![[0.0; 2]; plays.len()];
        Runner::new(Stepped).run(&mut Played::new(Strings::new(rate), read), plays, &mut out);
        out
    }

    /// What a keyboard says, or nothing when it leaves and another one comes.
    type Said = (usize, usize, Option<&'static [u8]>);

    const LONG: usize = 4_000;

    /// Up to `turns` samples at which the person chooses the other instrument, and what two keyboards say.
    fn played(
        turns: impl Into<prop::collection::SizeRange>,
    ) -> impl Strategy<Value = (Vec<usize>, Vec<Said>)> {
        let bytes = prop::option::weighted(0.9, prop::sample::select(&SAYS));
        (
            prop::collection::vec(1..LONG, turns),
            prop::collection::vec((0..LONG, 0_usize..2, bytes), 0..24),
        )
            .prop_map(|(mut turns, mut said)| {
                turns.sort_unstable();
                said.sort_by_key(|&(at, ..)| at);
                (turns, said)
            })
    }

    /// What the person plays at a sample. It is the microphone at first.
    fn at(turns: &[usize], n: usize) -> Instrument {
        if turns.partition_point(|&turn| turn <= n) % 2 == 1 {
            Instrument::Strings
        } else {
            Instrument::Microphone
        }
    }

    fn is_note(bytes: &[u8]) -> bool {
        matches!(bytes[0] >> 4, 8 | 9)
    }

    /// What sounds, and what sounds of the strings alone when all hands let go where the microphone is chosen, and no note is played until
    /// the strings are.
    fn both(turns: &[usize], said: &[Said]) -> [Vec<[f32; 2]>; 2] {
        let mut keyboards = Keyboards::default();
        for port in 0..2 {
            assert_eq!(keyboards.plug(port, "Any"), Plugged::Plays);
        }
        let chosen: Vec<Instrument> = (0..LONG).map(|n| at(turns, n)).collect();
        let (mut told, mut alone, mut said) = (vec![], vec![], said.iter().peekable());
        for (n, &plays) in chosen.iter().enumerate() {
            let at = Sample(n as u64);
            let sent = |told| Sent { at, told };
            if n > 0 && (chosen[n - 1], plays) == (Instrument::Strings, Instrument::Microphone) {
                alone.extend(keyboards.let_go().map(sent));
            }
            while let Some((_, port, bytes)) = said.next_if(|&&(when, ..)| when == n) {
                let now: Vec<Told> = if let Some(bytes) = bytes {
                    keyboards.read(port, bytes).collect()
                } else {
                    let gone = keyboards.unplug(port);
                    assert_eq!(keyboards.plug(*port, "Any"), Plugged::Plays);
                    gone.into_iter().collect()
                };
                told.extend(now.iter().copied().map(sent));
                if plays == Instrument::Strings || !bytes.is_some_and(is_note) {
                    alone.extend(now.into_iter().map(sent));
                }
            }
        }
        [
            strings(&chosen, &told),
            strings(&[Instrument::Strings; LONG], &alone),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        /// The person chooses the strings and the microphone in turn. No note is heard that is played to the microphone, and all hands
        /// let go where it is chosen.
        #[test]
        fn the_hands_are_heard_with_the_strings_alone((turns, mut said) in played(0..7)) {
            said.retain(|&(n, _, bytes)| at(&turns, n) == Instrument::Strings || bytes.is_some_and(is_note));
            let [sounds, alone] = both(&turns, &said);
            prop_assert!(sounds == alone);
        }

        /// What a keyboard sets, and that it leaves and another one comes, counts whatever is chosen. Until the strings are chosen for the
        /// last time no note is played here: where strings sound, a pedal that goes down and up is heard, and then it is not told.
        #[test]
        fn a_keyboard_is_set_whatever_is_chosen((mut turns, mut said) in played(1..7)) {
            if turns.len() % 2 == 0 {
                turns.pop();
            }
            said.retain(|&(n, _, bytes)| Some(&n) >= turns.last() || !bytes.is_some_and(is_note));
            let [sounds, alone] = both(&turns, &said);
            prop_assert!(sounds == alone);
        }
    }

    #[test]
    fn an_osmose_plays_by_its_first_port() {
        let plug = |name| Keyboards::default().plug((), name);
        for name in [
            "Osmose Osmose play",
            "Osmose 61",
            "Osmose 49 Play",
            "Osmose Osmose MIDI 1",
            "Any MIDI 2",
        ] {
            assert_eq!(plug(name), Plugged::Plays, "{name}");
        }
        for name in [
            "Osmose Osmose sound engine",
            "Osmose 61 din interface",
            "Osmose daw control",
            "Osmose haken",
            "MIDIIN2 (Osmose 61)",
            " MIDIIN2 (Osmose 61)",
            "Any maker MIDIIN5 (Osmose)",
            "Osmose Osmose MIDI 2",
        ] {
            assert_eq!(plug(name), Plugged::Beside, "{name}");
        }
    }

    /// Two keyboards on the same channels: what one says of itself, and that it is gone, is nothing to the other.
    #[test]
    fn each_keyboard_has_hands_of_its_own() {
        let mut keyboards = Keyboards::default();
        for port in 0..4 {
            assert_eq!(keyboards.plug(port, "Any"), Plugged::Plays);
        }
        assert_eq!(keyboards.plug(3, "Any"), Plugged::Known);
        assert_eq!(keyboards.plug(4, "Any"), Plugged::TooMany);
        let mut hands = Hands::default();
        let mut hear = |told: Vec<Told>| {
            let mut events = vec![];
            for told in told {
                hands.hear(told, &mut |event| events.push(event));
            }
            events
        };
        // Half of one keyboard's parameter, and all of another's.
        hear(keyboards.read(&0, &[0xB1, 101, 0, 100, 0]).collect());
        hear(
            keyboards
                .read(&1, &[0xB1, 101, 0, 100, 6, 6, 3, 0xE1, 127, 127])
                .collect(),
        );
        let after = hear(keyboards.read(&0, &[6, 12, 0xE1, 127, 127]).collect());
        let bend = |finger: usize, by| Event::Bend {
            finger: Finger::ALL[finger],
            by: Bend::nearest(by),
        };
        assert!(after.contains(&bend(1, 12.0)), "{after:?}");
        let gone = hear(keyboards.unplug(&1).into_iter().collect());
        assert!(gone.contains(&Event::LetGo(Finger::ALL[17])) && gone.contains(&bend(17, 0.0)));
        assert!(!gone.contains(&Event::LetGo(Finger::ALL[1])));
        assert_eq!(keyboards.read(&1, &[0x91, 60, 9]).count(), 0);
        assert_eq!(keyboards.plug(4, "Any"), Plugged::Plays);
    }

    #[test]
    fn what_is_told_crosses() {
        let mut keyboards = Keyboards::default();
        keyboards.plug((), "Any");
        let bytes = [0x9F, 60, 1, 0x80, 60, 3, 0xB2, 74, 5, 0xD3, 99, 0xE4, 6, 7];
        let mut told: Vec<Told> = keyboards.read(&(), &bytes).collect();
        assert_eq!(told.len(), 5);
        told.extend(keyboards.unplug(&()));
        for told in told {
            let mut bytes = [0; Told::LEN];
            told.depart(&mut bytes);
            assert_eq!(Told::arrive(&bytes), Some(told));
        }
        assert_eq!(Told::arrive(&[4, 0x90, 60, 9]), None);
        assert_eq!(Told::arrive(&[0, 0x90, 200, 9]), None);
    }
}
