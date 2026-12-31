//! The strings of one key: a view on their part of the bank, with the hammer, the finger and the damper that reach them.

use std::ops::Range;

use clocked::{Clock, Tick};

use crate::bank::{Bank, Course, Factors, LOOK, PIECE, Pose};
use crate::contact::{Bow, Flight, Head};
use crate::event::{Bend, Event, Finger, Hammer as Thrown, Key, Place, Share, Speed};
use crate::math::exp;
use crate::places::Places;
use crate::scale::strung;

/// Which fingers hold the key, and which of them the strings hear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Free,
    By { heard: Finger, others: Places },
}

/// What a finger does to the strings that it holds, now or later.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    pub bend: Bend,
    pub depth: Share,
    pub place: Place,
}

impl Hand {
    pub const REST: Self = Self {
        bend: Bend::NONE,
        depth: Share::NONE,
        place: Place::HAMMER,
    };
}

/// What reaches all strings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whole {
    pub bend: Bend,
    pub pedal: Share,
}

impl Whole {
    pub const REST: Self = Self {
        bend: Bend::NONE,
        pedal: Share::NONE,
    };
}

/// What the hands do now: what each finger does, and what reaches all strings.
#[derive(Clone, Copy)]
pub struct Hands {
    fingers: [Hand; Finger::COUNT],
    whole: Whole,
}

impl Hands {
    pub const REST: Self = Self {
        fingers: [Hand::REST; Finger::COUNT],
        whole: Whole::REST,
    };

    /// What `event` does to `strings`, which are those of some keys, or of all. When it throws a hammer at the strings of one
    /// of these keys, answers their place and the hammer's speed: throwing it is the caller's part.
    pub fn hear(&mut self, event: Event, strings: &mut [Unison]) -> Option<(usize, Speed)> {
        let whole = self.whole;
        let at = |key| strings.iter().position(|strings| strings.key == key);
        match event {
            Event::Down {
                key,
                finger,
                hammer,
            } => {
                let at = at(key)?;
                strings[at].down(finger, self.fingers[finger.index()], whole);
                if let Thrown::Flies(speed) = hammer {
                    return Some((at, speed));
                }
            }
            Event::Up {
                key,
                finger,
                slowness,
            } => {
                let at = at(key)?;
                strings[at].up(finger, slowness, &self.fingers, whole);
            }
            Event::LetGo(finger) => {
                for strings in strings {
                    strings.up(finger, Share::NONE, &self.fingers, whole);
                }
            }
            Event::Bend { finger, by } => self.hand(finger, strings, |hand| hand.bend = by),
            Event::Press { finger, depth } => {
                self.hand(finger, strings, |hand| hand.depth = depth);
            }
            Event::Slide { finger, to } => self.hand(finger, strings, |hand| hand.place = to),
            Event::BendAll(bend) => self.all(Whole { bend, ..whole }, strings),
            Event::Pedal(pedal) => self.all(Whole { pedal, ..whole }, strings),
        }
        None
    }

    fn hand(&mut self, finger: Finger, strings: &mut [Unison], change: impl FnOnce(&mut Hand)) {
        let hand = &mut self.fingers[finger.index()];
        let before = *hand;
        change(hand);
        if *hand == before {
            return;
        }
        for strings in strings {
            if strings.hears(finger) {
                strings.hear(*hand, self.whole);
            }
        }
    }

    fn all(&mut self, whole: Whole, strings: &mut [Unison]) {
        if self.whole == whole {
            return;
        }
        self.whole = whole;
        for strings in strings {
            strings.lift(whole);
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Hammer {
    Rests,
    Flies(Flight),
}

#[derive(Clone, Copy, Debug)]
enum Rub {
    Off,
    On(Bow),
}

/// How the strings go to the pose that was asked.
#[derive(Clone, Copy, Debug)]
enum Way {
    There,
    /// The samples that are left of a piece.
    Going(u32),
}

/// What the strings were when they were looked at last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Or something woke or fed them after that.
    Sounds,
    Quiet,
}

/// The greatest `|v|` or `|s|` of a string that nobody hears. The softest strike of a pianist makes thousands of times as much.
pub(crate) const QUIET: f32 = 3.0e-7;
/// The seconds in which all but `1/e` of the way to a bend or a place is gone, and the distance that is gone at once.
const SETTLES: f64 = 0.0019;
const NEAR: f32 = 1.0e-3;
/// The ends of the way of a finger, as parts of the length: nearer to the end none fits.
const END: f32 = 0.02;
const MIDDLE: f32 = 0.5;
/// The seconds in which a damper falls when the pedal or the finger leaves at once, and how many more when the finger leaves
/// slowly. It rises in one piece: a key lifts it before its hammer lands.
const FALLS: (f32, f32) = (0.01, 0.1);

#[derive(Clone)]
pub struct Unison {
    key: Key,
    pub courses: Vec<Course>,
    groups: Range<usize>,
    pub head: Head,
    /// Where the hammer strikes when no finger lies elsewhere, as a part of the length.
    struck: f32,
    /// How much of a damper lies on the strings when nothing holds it: one, or none where there is no damper.
    damper: f32,
    held: Held,
    /// The bend of the finger that holds the strings, or held them last.
    bend: f32,
    hammer: Hammer,
    rub: Rub,
    /// Where the strings are at the end of the piece that runs.
    pose: Pose,
    asked: Pose,
    way: Way,
    /// The part of a way that one piece goes.
    nearer: f32,
    /// How far a damper falls in one piece, when it falls fast, and how far this one does now.
    fast: f32,
    falls: f32,
    /// How much speed an impulse of one gives the strings at the finger.
    pub give: f64,
    look: u32,
    level: Level,
}

impl Unison {
    pub fn new<C: Clock>(key: Key, bank: &mut Bank<C>, rate: f64) -> Self {
        let strung = strung(key);
        let courses = bank.add(&strung, rate);
        let groups = courses[0].groups.start..courses[courses.len() - 1].groups.end;
        let struck = strung.struck as f32;
        let damper = if key.damped() { 1.0 } else { 0.0 };
        let pose = Pose {
            bend: 0.0,
            damper,
            place: struck,
        };
        let piece = f64::from(PIECE) / rate;
        let fast = piece as f32 / FALLS.0;
        let mut made = Self {
            key,
            courses,
            groups,
            head: Head::new(&strung),
            struck,
            damper,
            held: Held::Free,
            bend: 0.0,
            hammer: Hammer::Rests,
            rub: Rub::Off,
            pose,
            asked: pose,
            way: Way::There,
            nearer: 1.0 - exp(-piece / SETTLES) as f32,
            fast,
            falls: fast,
            give: 0.0,
            look: LOOK,
            level: Level::Quiet,
        };
        made.place(bank);
        made
    }

    /// At rest, the strings silent and as they were made.
    pub fn reset<C: Clock>(&mut self, bank: &mut Bank<C>) {
        self.held = Held::Free;
        self.bend = 0.0;
        self.hammer = Hammer::Rests;
        self.rub = Rub::Off;
        self.falls = self.fast;
        self.level = Level::Quiet;
        self.ask(Whole::REST, Place::HAMMER);
        self.place(bank);
        bank.silence(self.groups.clone());
    }

    /// Puts the strings where they were asked to be, at once: nobody hears it.
    fn place<C: Clock>(&mut self, bank: &mut Bank<C>) {
        self.pose = self.asked;
        self.way = Way::There;
        bank.aim(self.groups.clone(), self.pose);
        bank.arrive(self.groups.clone());
        self.give = bank.touch(&self.courses, self.pose.place);
    }

    fn ask(&mut self, whole: Whole, place: Place) {
        let place = place.get();
        let to = if place < 0.0 {
            self.struck - END
        } else {
            MIDDLE - self.struck
        };
        self.asked = Pose {
            bend: self.bend + whole.bend.get(),
            damper: match self.held {
                Held::Free => self.damper * (1.0 - whole.pedal.get()),
                Held::By { .. } => 0.0,
            },
            place: self.struck + to * place,
        };
    }

    pub fn hears(&self, finger: Finger) -> bool {
        matches!(self.held, Held::By { heard, .. } if heard == finger)
    }

    pub fn level(&self) -> Level {
        self.level
    }

    pub fn modes(&self) -> usize {
        self.courses.iter().map(|course| course.partials).sum()
    }

    /// Whether the damper lets the strings answer the others.
    pub fn answers(&self) -> bool {
        self.asked.damper < 1.0
    }

    /// Whether a hammer or a finger can move the strings.
    pub fn fed(&self) -> bool {
        matches!(self.hammer, Hammer::Flies(_)) || matches!(self.rub, Rub::On(_))
    }

    /// `finger` takes the key, also from others.
    pub fn down(&mut self, finger: Finger, hand: Hand, whole: Whole) {
        let mut others = match self.held {
            Held::Free => Places::NONE,
            Held::By { heard, mut others } => {
                others.add(heard.index());
                others
            }
        };
        others.remove(finger.index());
        self.held = Held::By {
            heard: finger,
            others,
        };
        self.hear(hand, whole);
    }

    pub fn strike(&mut self, speed: Speed) {
        self.hammer = Hammer::Flies(Flight::new(speed));
        self.level = Level::Sounds;
    }

    /// `finger` leaves the key, if it held it. The strings hear another one that does, whose hand is in `hands`.
    pub fn up(&mut self, finger: Finger, slowness: Share, hands: &[Hand], whole: Whole) {
        let Held::By { heard, mut others } = self.held else {
            return;
        };
        if heard != finger {
            others.remove(finger.index());
            self.held = Held::By { heard, others };
            return;
        }
        if let Some(next) = others.places().next() {
            others.remove(next);
            let heard = Finger::ALL[next];
            self.held = Held::By { heard, others };
            self.hear(hands[next], whole);
            return;
        }
        self.held = Held::Free;
        self.rub = Rub::Off;
        self.lift(whole);
        self.falls = self.fast * FALLS.0 / (FALLS.0 + FALLS.1 * slowness.get());
    }

    /// The finger that the strings hear is now `hand`.
    pub fn hear(&mut self, hand: Hand, whole: Whole) {
        self.bend = hand.bend.get();
        self.rub = if hand.depth == Share::NONE {
            Rub::Off
        } else {
            self.level = Level::Sounds;
            Rub::On(Bow::new(hand.depth))
        };
        self.ask(whole, hand.place);
    }

    /// The pedal or the bend of all is now `whole`.
    pub fn lift(&mut self, whole: Whole) {
        let before = self.asked;
        self.ask(whole, Place::HAMMER);
        self.asked.place = before.place;
        if self.asked.damper > before.damper {
            self.falls = self.fast;
        }
    }

    /// The strings were left out and are not any more.
    pub fn wake<C: Clock>(&mut self, at: usize, bank: &mut Bank<C>) {
        self.level = Level::Sounds;
        // Not all on the same sample.
        self.look = LOOK - 5 * at as u32;
        self.settle(bank);
    }

    /// Puts strings that are silent where they were asked to be, at once, if they are not there. Answers whether it did.
    pub fn settle<C: Clock>(&mut self, bank: &mut Bank<C>) -> bool {
        let away = self.pose != self.asked;
        if away {
            self.place(bank);
        }
        away
    }

    /// Whether the next piece of the way begins at this sample.
    pub fn due(&self) -> bool {
        matches!(self.way, Way::There) && self.pose != self.asked
    }

    /// The samples of the piece that runs which are still to come: none when the strings are where they were sent.
    pub fn left(&self) -> u32 {
        match self.way {
            Way::There => 0,
            Way::Going(left) => left,
        }
    }

    /// `samples` of the piece that runs have passed, no more than are [left](Unison::left). After the last one the factors
    /// arrive.
    #[inline]
    pub fn pass<C: Clock>(&mut self, samples: u32, bank: &mut Bank<C>) {
        if let Way::Going(left) = self.way {
            self.way = if left <= samples {
                bank.arrive(self.groups.clone());
                Way::There
            } else {
                Way::Going(left - samples)
            };
        }
    }

    /// The next piece of the way.
    pub fn go<C: Clock>(&mut self, bank: &mut Bank<C>) {
        let nearer = |at: f32, to: f32| {
            if (to - at).abs() < NEAR {
                to
            } else {
                at + self.nearer * (to - at)
            }
        };
        let place = nearer(self.pose.place, self.asked.place);
        if place.to_bits() != self.pose.place.to_bits() {
            self.give = bank.touch(&self.courses, place);
        }
        self.pose = Pose {
            bend: nearer(self.pose.bend, self.asked.bend),
            damper: self.asked.damper.min(self.pose.damper + self.falls),
            place,
        };
        bank.aim(self.groups.clone(), self.pose);
        self.way = Way::Going(PIECE);
    }

    /// One sample: the bridge's `force` of the last one, a turn, and the hand. Answers the force on the bridge.
    #[inline]
    pub fn step<C: Clock>(
        &mut self,
        tick: Tick<C>,
        bank: &mut Bank<C>,
        force: f32,
        second: f64,
    ) -> f32 {
        if self.due() {
            self.go(bank);
        }
        let factors = match self.way {
            Way::There => Factors::Still,
            Way::Going(_) => Factors::Moving,
        };
        let mut answer = 0.0;
        for course in &self.courses {
            answer += course.bridge
                * bank.turn(tick, course.groups.clone(), course.bridge * force, factors);
        }
        self.pass(1, bank);
        if let Hammer::Flies(flight) = self.hammer {
            let string = bank.speed(self.groups.clone());
            let (impulse, flight) = flight.step(&self.head, string, self.give, second);
            bank.push(self.groups.clone(), impulse);
            self.hammer = flight.map_or(Hammer::Rests, Hammer::Flies);
        }
        if let Rub::On(bow) = self.rub {
            let string = bank.speed(self.groups.clone());
            bank.push(self.groups.clone(), bow.step(string, self.give, second));
        }
        answer
    }

    /// Counts a sample, and at the last one before the next look answers what the strings are.
    #[inline]
    pub fn looked<C: Clock>(&mut self, bank: &mut Bank<C>) -> Option<Level> {
        self.look -= 1;
        if self.look > 0 {
            return None;
        }
        self.look = LOOK;
        let quiet = bank.trim(self.groups.clone()) < QUIET && !self.fed();
        self.level = if quiet { Level::Quiet } else { Level::Sounds };
        Some(self.level)
    }

    /// Left out until something can be heard again.
    pub fn sleep<C: Clock>(&mut self, bank: &mut Bank<C>) {
        bank.silence(self.groups.clone());
    }
}
