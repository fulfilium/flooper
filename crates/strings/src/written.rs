//! The strings and the hammers of some keys, or of all, written in the language of circuits: the equations of [`crate::bank`],
//! [`crate::contact`] and [`crate::math`]. Their samples are those of that Rust times 128, bit for bit until a key falls still or
//! a partial comes near [`FLOOR`], while no finger's place moves under a flying hammer: both look for still keys and for faint partials once in [`LOOK`], but the circuit at all
//! keys in one sample and the looper at each key in its turn.
//! With many keys that is so if their pulls are added in the order of the circuit's `sum`; the looper has another. The
//! instrument does not play it: `docs/strings.md` says what is missing for that.
//!
//! The dampers, the bends and the finger's place move in Rust. A [`Tuner`] has the strings of the Rust under the hands, and
//! gives the circuit the numbers of each piece of their way.

use circuits::numbers::{Circuit, Signal};
use circuits::{On, Spans, choose, delay, latest, named};
use clocked::Clock;

use crate::bank::{Bank, FLOOR, LOOK};
use crate::contact::Head;
use crate::key::{Hands, Unison};
use crate::math::{LANES, Lane};
use crate::scale::strung;
use crate::{Event, Finger, Hammer as Thrown, Key, Rate, Share, Speed, key};

/// What a definition is, and each name in its equations, in plain English.
pub struct Words {
    pub definition: &'static str,
    pub is: &'static str,
    pub names: &'static [(&'static str, &'static str)],
}

/// The clock of the samples.
pub struct Sound;
impl Clock for Sound {}

/// The clock of the [`Numbers`]. It ticks when a [`Tuner`] says, before a sample, and what it gives the samples holds until
/// its next tick: once when the numbers are others, and at every sample while a damper, a bend or a finger moves.
pub struct Tuning;
impl Clock for Tuning {}

type Wide<'p> = Signal<'p, Sound, f64>;

/// What a hammer is made of, `give` of the string that it touches, and how long a sample is.
type Felt<S> = (S, S, S, S, S);
const FELT: Felt<&str> = ("mass", "root", "half", "give", "second");

/// Where the factors of the rotations are and where they go: `cos` and `sin` of each place, how far each of them goes in one
/// sample, whether each key is `moving` (its damper, its bend or its finger), its `piece`, which changes each time a piece
/// of its way begins, and whether it is `worked`: its factors at this tick can differ from those of the tick before. Where it
/// is not, no factor is worked out.
///
/// While a key stands still its `cos` and `sin` are the factors. While it moves they are where the piece begins, and at the
/// n-th tick of the piece the factor is that with the slope added n times.
pub type Way<const PLACES: usize, const KEYS: usize> = (
    [f32; PLACES],
    [f32; PLACES],
    [f32; PLACES],
    [f32; PLACES],
    [bool; KEYS],
    [bool; KEYS],
    [bool; KEYS],
);

/// What of the strings and hammers no sample works out: the [`Way`] of their factors, `touch` of each place, `bridge` of each
/// string, what each key's hammer is made of, and whether each key is `open`: no damper is meant to lie wholly on its strings. A
/// place is one partial of one string, or none, and then it is zero.
pub type Numbers<const PLACES: usize, const STRINGS: usize, const KEYS: usize> = (
    Way<PLACES, KEYS>,
    [f32; PLACES],
    [f32; STRINGS],
    Felt<[f64; KEYS]>,
    [bool; KEYS],
);
/// What the hammer does: `push`, `force`, `pressed` and `speed`, and whether it `flies`.
type Blow<S, T> = (S, S, S, S, T);
const BLOW: Blow<&str, &str> = ("push", "force", "pressed", "speed", "flies");
type Hammer = On<Sound, (Felt<f64>, f64, f64), Blow<f64, bool>>;
/// Which keys are worked out: from each key's strike, whether it went on moving, and whether it is open.
type Sounding<const KEYS: usize> =
    On<Sound, ([f64; KEYS], [bool; KEYS], [bool; KEYS]), [bool; KEYS]>;
/// The circuit of the strings and hammers of some keys. At a sample the speed of each key's hammer that is thrown at that
/// sample goes in, or zero, and what is heard comes out.
pub type Struck<const PLACES: usize, const STRINGS: usize, const KEYS: usize> = (
    On<Sound, [f64; KEYS], (f32, [bool; KEYS])>,
    On<Tuning, Numbers<PLACES, STRINGS, KEYS>, ()>,
);

/// The strings of the looper are as quiet as this, and `flooper::loud` is where they get their volume. A power of two leaves
/// each bit of a sample but those of its exponent.
const LOUD: f32 = 128.0;

/// A key whose partials have less than this, as the sum of the squares of how fast they move and how far they are out, is still
/// when it is looked at: the square of what the Rust compares the greatest of them with.
const QUIET: f32 = key::QUIET * key::QUIET;

const EXP: Words = Words {
    definition: "exp",
    is: "The number e to a power.",
    names: &[
        ("x", "Any number."),
        (
            "whole",
            "How often series is doubled to give out. Below zero, how often it is halved.",
        ),
        ("r", "What is left of x without the logarithm of that."),
        (
            "series",
            "e to the power r, by the first terms of its series.",
        ),
        ("out", "e to the power x."),
    ],
};

const LN: Words = Words {
    definition: "ln",
    is: "The natural logarithm.",
    names: &[
        (
            "x",
            "A number. It has a logarithm only above zero, and not so near to it that digits are lost.",
        ),
        (
            "near",
            "x, halved or doubled until it lies between one and two.",
        ),
        ("above", "Whether that is nearer to two."),
        (
            "m",
            "x, halved or doubled until it is as near to one as it can be.",
        ),
        ("part", "How far m is from one, against their sum."),
        ("q", "The square of part."),
        (
            "series",
            "The logarithm of m over twice part, by the first terms of its series.",
        ),
        (
            "whole",
            "How often x is halved to give m. Below zero, how often it is doubled.",
        ),
        ("out", "The natural logarithm of x."),
    ],
};

const POWER: Words = Words {
    definition: "power",
    is: "A number to a power, by a logarithm.",
    names: &[
        (
            "x",
            "A number. It is raised here by its logarithm, so only above zero, and not so near to it that digits are lost.",
        ),
        ("y", "Any number."),
        ("out", "x to the power y."),
    ],
};

fn positive(x: Wide<'_>) -> Wide<'_> {
    choose(x.above(0.0), x, 0.0)
}

const HAMMER: Words = Words {
    definition: "hammer",
    is: "A hammer of felt that flies at the strings of a key, is pressed against them, and falls back.",
    names: &[
        ("mass", "The mass of the hammer, in kilograms."),
        ("root", "How hard the felt is."),
        (
            "half",
            "How much harder the felt gets when it is pressed in.",
        ),
        (
            "give",
            "How much speed a push of one newton second gives the strings where the hammer strikes.",
        ),
        ("second", "How long a sample is, in seconds."),
        (
            "strike",
            "The speed of a hammer that is thrown at this sample, in metres a second. Zero when none is.",
        ),
        (
            "swing",
            "The speed of the strings where the hammer strikes, in metres a second.",
        ),
        ("struck", "Whether a hammer is thrown at this sample."),
        (
            "flies",
            "Whether the hammer moves. It is caught two millimetres behind the strings.",
        ),
        (
            "speed",
            "The speed of the hammer, in metres a second, towards the strings. Its weight pulls it back.",
        ),
        (
            "deep",
            "How far the felt is pressed in when the sample begins, in metres.",
        ),
        (
            "wound",
            "How much the felt is wound up like a spring when the sample begins. Half its square is energy, in joules.",
        ),
        ("closing", "How fast hammer and strings come together."),
        ("moved", "How much a push changes that speed."),
        (
            "middle",
            "How far the felt is pressed in in the middle of the sample, if nothing pushed.",
        ),
        ("touches", "Whether the hammer touches the strings."),
        ("stiff", "How stiff the felt is at that depth."),
        (
            "slope",
            "How much of the force comes from the speed, not the depth.",
        ),
        (
            "pull",
            "The force between them, if the felt could also pull. Below zero, it lets go.",
        ),
        ("force", "The force between hammer and strings, in newtons."),
        (
            "push",
            "The force times the length of the sample: what the strings get and the hammer loses.",
        ),
        (
            "mean",
            "How fast hammer and strings come together, after half the push.",
        ),
        (
            "turned",
            "How much the felt would be wound up when the sample ends, if it could also be wound the other way.",
        ),
        (
            "winding",
            "How much the felt is wound up when the sample ends.",
        ),
        (
            "pressed",
            "How far the felt is pressed in when the sample ends, in metres. Below zero, how far the hammer is from the strings. It is zero again when the hammer is caught.",
        ),
    ],
};

fn hammer() -> Circuit<Hammer> {
    let names = ((FELT, "strike", "swing"), BLOW);
    Circuit::<Hammer>::new("hammer", names, |p, (felt, strike, swing)| {
        let (mass, root, half, give, second) = felt;
        named! {
            let struck = strike.above(0.0);
        }
        p.feedback(
            (delay(false), delay(0.0), delay(0.0), delay(0.0)),
            |(flew, left, pressed, winding)| {
                named! {
                    let flies = choose(struck, true, flew);
                    let speed = choose(struck, strike, left) - 9.81 * second;
                    let deep = choose(struck, 0.0, pressed);
                    let wound = choose(struck, 0.0, winding);
                    let closing = speed - swing;
                    let moved = 1.0 / mass + give;
                    let middle = deep + 0.5 * second * closing;
                    let touches = choose(flies, middle.above(0.0), false);
                    let stiff = choose(touches, root * middle.power(half), 0.0);
                    let slope = 0.5 * stiff * stiff * second + 0.15 * stiff * wound;
                    let pull = (stiff * wound + slope * closing) / (1.0 + 0.5 * moved * second * slope);
                    let force = positive(pull);
                    let push = force * second;
                    let mean = closing - 0.5 * moved * push;
                    let turned = wound + stiff * second * mean;
                    let winding = choose(touches, positive(turned), 0.0);
                    let pressed = choose(flies, deep + second * mean, 0.0);
                }
                let left = choose(flies, speed - push / mass, 0.0);
                let flew = choose(flies, pressed.above(-0.002), false);
                (
                    (flew, left, pressed, winding),
                    (push, force, pressed, speed, flies),
                )
            },
        )
    })
}

type Trim = On<Sound, (f32, f32, bool), (f32, f32)>;

const TRIM: Words = Words {
    definition: "trim",
    is: "A partial that is far too faint to hear becomes zero. A processor is slow with numbers that are almost zero, and quick with zero.",
    names: &[
        ("due", "Whether faint partials become zero at this sample."),
        (
            "after",
            "How fast each partial moved after the push of the hammer, in the sample before.",
        ),
        (
            "s",
            "How far each partial was out after its turn, in the sample before.",
        ),
        (
            "fast",
            "How fast each partial moves when this sample begins. When due, a faint one is zero.",
        ),
        (
            "far",
            "How far each partial is out when this sample begins. When due, a faint one is zero.",
        ),
    ],
};

/// A comparison and no square: the square of a number is subnormal long before the number is.
fn trimmed(x: Signal<'_, Sound, f32>) -> Signal<'_, Sound, f32> {
    let faint = choose(x.below(FLOOR), x.above(-FLOOR), false);
    choose(faint, 0.0, x)
}

/// What [`crate::bank::trim`] does, at the samples that are `due`.
fn trim() -> Circuit<Trim> {
    let names = (("after", "s", "due"), ("fast", "far"));
    Circuit::<Trim>::new("trim", names, |_, (after, s, due)| {
        (
            choose(due, trimmed(after), after),
            choose(due, trimmed(s), s),
        )
    })
}

type Slide = On<Tuning, (bool, f32, f32, bool, bool), f32>;

/// What a caller of [`Tuner::next`] does with the clock [`Tuning`] before the first of the samples it names.
#[derive(Clone, Copy)]
pub enum Tick<'t, N> {
    /// No tick: nothing moves and no number is another.
    No,
    /// A tick with the numbers as they are: a key moves.
    Again,
    /// A tick with these numbers.
    Others(&'t N),
}

const SLIDE: Words = Words {
    definition: "slide",
    is: "A factor of a partial's turn, which goes in a straight line while the damper moves.",
    names: &[
        (
            "worked",
            "Whether the factors of the key can be others than at the last tick. Where they cannot, they stay.",
        ),
        ("walked", "The factor of the tick before."),
        ("anew", "The factor as it is worked out, where it is."),
        (
            "from",
            "The factor while the damper stands still, and where a piece of its way begins while it moves.",
        ),
        (
            "slope",
            "How far the factor goes in one sample while the damper moves.",
        ),
        ("moving", "Whether the damper moves."),
        ("begins", "Whether a piece of the way begins at this tick."),
        ("factor", "The factor from this tick on."),
    ],
};

/// What [`Bank::turn`] does to the factors of the rotations: it adds the slope before each turn. So the clock of this ticks
/// at every sample while a damper or a bend moves.
fn slide() -> Circuit<Slide> {
    let names = (("worked", "from", "slope", "moving", "begins"), "factor");
    Circuit::<Slide>::new(
        "slide",
        names,
        |p, (worked, from, slope, moving, begins)| {
            p.feedback(delay(0.0_f32), |walked| {
                named! {
                    let walked = walked;
                    let anew = choose(moving, choose(begins, from, walked) + slope, from);
                    let factor = choose(worked, anew, walked);
                }
                (factor, factor)
            })
        },
    )
}

const SOUNDING: Words = Words {
    definition: "sounding",
    is: "Which keys sound. A key that does not is still, and nothing of its strings is worked out.",
    names: &[
        (
            "strike",
            "Your press: the speed of the hammer at the sample when it is thrown, in metres a second.",
        ),
        (
            "moved",
            "Whether, in the last sample, the key went on moving.",
        ),
        (
            "open",
            "Whether the damper is off the strings, at least in part, so that they can ring with the others.",
        ),
        (
            "moves",
            "Whether the key moves of itself: your hammer is thrown now, or it was still moving.",
        ),
        ("any", "Whether some key moves of itself."),
        (
            "sounds",
            "Whether the key sounds: it moves of itself, or it is open while some key does.",
        ),
    ],
};

fn sounding<const KEYS: usize>() -> Circuit<Sounding<KEYS>> {
    let names = (("strike", "moved", "open"), "sounds");
    Circuit::<Sounding<KEYS>>::new("sounding", names, |_, (strike, moved, open)| {
        named! {
            let moves = choose(strike.above(0.0), true, moved);
            let any = choose(moves, 1.0_f32, 0.0).sum().above(0.0);
        }
        choose(moves, true, choose(open, any.each(), false))
    })
}

const STRINGS: Words = Words {
    definition: "strings",
    is: "The strings of a key, and the hammer that strikes them.",
    names: &[
        (
            "cos",
            "How far each partial turns in a sample, and how much it loses: the part that stays.",
        ),
        (
            "sin",
            "The same: the part that goes over from speed to place, and back.",
        ),
        (
            "touch",
            "How well the hammer reaches each partial from where it strikes.",
        ),
        (
            "bridge",
            "How well each string and the bridge reach each other.",
        ),
        (
            "strike",
            "Your press: the speed of the hammer at the sample when it is thrown, in metres a second.",
        ),
        (
            "open",
            "Whether the damper is off the strings, at least in part, so that they can ring with the others.",
        ),
        (
            "sounds",
            "Whether the strings are worked out now. When they are not, they are still.",
        ),
        (
            "kick",
            "How far the bridge moves the partials of each string. All strings pulled it.",
        ),
        (
            "after",
            "How fast each partial moved after the push of the hammer, in the sample before.",
        ),
        ("v", "How fast each partial moves when the sample begins."),
        (
            "energy",
            "How strongly the strings move as the sample begins: the squares of how fast each partial moves and how far it is out, added up. It is read only when due.",
        ),
        (
            "hit",
            "How far each partial is out, after the bridge moved it.",
        ),
        ("turn", "How fast each partial moves after its turn."),
        ("s", "How far each partial is out after its turn."),
        (
            "moved",
            "Whether the key goes on moving: its hammer flies, or a look, when due, finds more energy than a still key has. Between two looks a key that sounds goes on moving.",
        ),
        ("bridged", "The pull of all strings on the bridge."),
        ("awake", "Whether some key sounds."),
        ("count", "The count of samples as the sample begins."),
        (
            "counted",
            "The count as the sample ends: one more, or 0 again when it has gone all the way round. It stays 0 while no key sounds.",
        ),
        (
            "due",
            "Whether the strings are looked at in this sample: faint partials become zero, and each key learns whether it still moves. It is when the count is 0.",
        ),
        (
            "out",
            "That pull, made loud enough for a loudspeaker. This is what you hear.",
        ),
    ],
};

/// The words of each definition that the page shows: those here, and `exp`, `ln` and `power` of `circuits::numbers`.
pub const WORDS: [Words; 8] = [STRINGS, SLIDE, SOUNDING, HAMMER, TRIM, POWER, EXP, LN];

/// Which places belong to which string, and which strings to which key.
pub struct Stringing<const PLACES: usize, const STRINGS: usize, const KEYS: usize> {
    keys: [Key; KEYS],
    /// The string of each place, the key of each string, and the key of each place: the first two, one after the other.
    string: Spans<PLACES, STRINGS>,
    key: Spans<STRINGS, KEYS>,
    whose: Spans<PLACES, KEYS>,
}

/// The strings of some keys under the hands, as the Rust has them, but no string of them turns and no hammer flies: only their
/// factors, `touch` and `give` go where the hands ask, by the Rust's own [`Bank::aim`], [`Bank::arrive`] and [`Bank::touch`],
/// a piece at a time.
///
/// The circuit's push meets the `touch` of the sample after the hammer's: while the place of a key's finger moves with a hammer on
/// the string, the samples are not the Rust's (`docs/strings.md`, "The strings under the hands").
pub struct Tuner<const PLACES: usize, const STRINGS: usize, const KEYS: usize> {
    places: [usize; KEYS],
    bank: Bank<Sound>,
    unisons: [Unison; KEYS],
    hands: Hands,
    /// As they were given last.
    numbers: Numbers<PLACES, STRINGS, KEYS>,
}

impl<const PLACES: usize, const STRINGS: usize, const KEYS: usize> Tuner<PLACES, STRINGS, KEYS> {
    /// The numbers from the next sample on, if no hand acts before it.
    #[must_use]
    pub fn numbers(&self) -> &Numbers<PLACES, STRINGS, KEYS> {
        &self.numbers
    }

    /// What `event` does to the strings. When it throws a hammer at one of these keys, answers the key's place among them
    /// and the hammer's speed: that is the circuit's `strike` of the next sample.
    pub fn hear(&mut self, event: Event) -> Option<(usize, Speed)> {
        self.hands.hear(event, &mut self.unisons)
    }

    /// Writes into the numbers where the factors of the `k`th key are and how they go, its `touch` and its `give`.
    fn give(&mut self, k: usize) {
        let unison = &self.unisons[k];
        let ((cos, sin, cos_slope, sin_slope, moving, ..), touch, _, felt, _) = &mut self.numbers;
        felt.3[k] = unison.give;
        moving[k] = unison.left() > 0;
        let mut from: usize = (0..k)
            .map(|k| self.unisons[k].courses.len() * self.places[k])
            .sum();
        for course in &unison.courses {
            for (group, at) in course.groups.clone().zip((from..).step_by(LANES)) {
                let (c, s, t) = self.bank.group(group);
                let (to_cos, to_sin) = if moving[k] {
                    self.bank.slopes(group)
                } else {
                    (Lane::default(), Lane::default())
                };
                cos[at..][..LANES].copy_from_slice(&c);
                sin[at..][..LANES].copy_from_slice(&s);
                touch[at..][..LANES].copy_from_slice(&t);
                cos_slope[at..][..LANES].copy_from_slice(&to_cos);
                sin_slope[at..][..LANES].copy_from_slice(&to_sin);
            }
            from += self.places[k];
        }
    }

    /// The next samples, at most `most` of them, which is above 0: how many they are, and what the clock [`Tuning`] does before
    /// the first of them. While a key moves they are one. No hand may act before the last of them has passed. `sounded` is
    /// which keys the circuit worked out in its last sample, and none before the first: the others are silent, so as in the
    /// Rust's [`Unison::wake`] their dampers, bends and places are at once where they were asked to be.
    pub fn next(
        &mut self,
        most: u32,
        sounded: [bool; KEYS],
    ) -> (u32, Tick<'_, Numbers<PLACES, STRINGS, KEYS>>) {
        let mut changed = false;
        let mut given = [false; KEYS];
        let mut samples = most;
        for (k, sounded) in sounded.into_iter().enumerate() {
            let unison = &mut self.unisons[k];
            let settled = !sounded && unison.settle(&mut self.bank);
            let begins = unison.due();
            if begins {
                unison.go(&mut self.bank);
            }
            let (left, open) = (unison.left(), unison.answers());
            // A piece begins, the last one has ended, or a silent key is where it was asked to be.
            if begins || settled || (left == 0 && self.numbers.0.4[k]) {
                self.numbers.0.5[k] ^= begins;
                self.give(k);
                (given[k], changed) = (true, true);
            }
            changed |= self.numbers.4[k] != open;
            self.numbers.4[k] = open;
        }
        let moves = self.numbers.0.4.contains(&true);
        if moves {
            samples = 1;
        }
        // Worked are the keys that move and those given now. With no tick nobody reads it, and the numbers keep the last.
        if changed || moves {
            let worked = std::array::from_fn(|k| given[k] || self.numbers.0.4[k]);
            changed |= self.numbers.0.6 != worked;
            self.numbers.0.6 = worked;
        }
        for unison in &mut self.unisons {
            unison.pass(samples, &mut self.bank);
        }
        let tick = match (changed, moves) {
            (true, _) => Tick::Others(&self.numbers),
            (false, true) => Tick::Again,
            (false, false) => Tick::No,
        };
        (samples, tick)
    }
}

/// How many places each string of this key has. A partial that a slow rate leaves out has one too, and full lanes are fast.
fn places(key: Key) -> usize {
    strung(key).partials(f64::INFINITY).next_multiple_of(LANES)
}

impl<const PLACES: usize, const STRINGS: usize, const KEYS: usize>
    Stringing<PLACES, STRINGS, KEYS>
{
    /// `None` when these keys have another number of strings or places.
    #[must_use]
    pub fn new(keys: [Key; KEYS]) -> Option<Self> {
        let wires = keys.map(|key| strung(key).wires.len());
        let whose = keys.map(|key| strung(key).wires.len() * places(key));
        let strings = keys.iter().zip(wires);
        let strings: Vec<usize> = strings
            .flat_map(|(&key, wires)| std::iter::repeat_n(places(key), wires))
            .collect();
        Some(Self {
            keys,
            string: Spans::new("string", strings.try_into().ok()?)?,
            key: Spans::new("key", wires)?,
            whose: Spans::new("whose", whose)?,
        })
    }

    /// The strings of these keys under the hands. Before the first sample the keys of `held` are down and the pedal is at
    /// `pedal`, and their dampers are where that asks them to be.
    #[must_use]
    pub fn tuner(
        &self,
        rate: Rate,
        held: [bool; KEYS],
        pedal: Share,
    ) -> Tuner<PLACES, STRINGS, KEYS> {
        let second = 1.0 / f64::from(rate.get());
        let mut bank = Bank::new();
        let mut unisons = self
            .keys
            .map(|key| Unison::new(key, &mut bank, f64::from(rate.get())));
        let mut hands = Hands::REST;
        let held = self.keys.into_iter().zip(held).filter(|&(_, held)| held);
        let downs = held.map(|(key, _)| Event::Down {
            key,
            finger: Finger::ALL[0],
            hammer: Thrown::Stays,
        });
        for event in std::iter::once(Event::Pedal(pedal)).chain(downs) {
            hands.hear(event, &mut unisons);
        }
        for unison in &mut unisons {
            unison.wake(0, &mut bank);
        }
        let zero = [0.0; PLACES];
        let still = [false; KEYS];
        let way = (zero, zero, zero, zero, still, still, still);
        let mut numbers: Numbers<PLACES, STRINGS, KEYS> = (
            way,
            zero,
            [0.0; STRINGS],
            [[0.0; KEYS]; 5].into(),
            unisons.each_ref().map(Unison::answers),
        );
        let (_, _, bridges, felt, _) = &mut numbers;
        let mut strings = bridges.iter_mut();
        for (k, unison) in unisons.iter().enumerate() {
            let Head { mass, root, half } = unison.head;
            (felt.0[k], felt.1[k], felt.2[k], felt.4[k]) = (mass, root, half, second);
            for (course, bridge) in unison.courses.iter().zip(&mut strings) {
                *bridge = course.bridge;
            }
        }
        let mut tuner = Tuner {
            places: self.keys.map(places),
            bank,
            unisons,
            hands,
            numbers,
        };
        for k in 0..KEYS {
            tuner.give(k);
        }
        tuner
    }

    /// The strings of these keys, and a hammer for each key. A partial is a pair of numbers that turns, and all strings pull
    /// one bridge, which moves each of them a sample later.
    #[must_use]
    pub fn struck(&self) -> Circuit<Struck<PLACES, STRINGS, KEYS>> {
        let (sounding, hammer, trim, slide) = (sounding(), hammer(), trim(), slide());
        // What the clock of the numbers gives has these names, and what a sample hears of it has the short ones.
        let felt = ("new_mass", "new_root", "new_half", "new_give", "new_second");
        let way = (
            "new_cos",
            "new_sin",
            "new_cos_slope",
            "new_sin_slope",
            "new_moving",
            "new_piece",
            "new_worked",
        );
        let numbers = (way, "new_touch", "new_bridge", felt, "new_open");
        Circuit::<Struck<PLACES, STRINGS, KEYS>>::new(
            "strings",
            (("strike", ("out", "sounds")), (numbers, ())),
            |p, (strike, (way, touch, bridge, (mass, root, half, give, second), open))| {
                let (from_cos, from_sin, cos_slope, sin_slope, moving, piece, worked) = way;
                named! {
                    let touch = latest(0.0).of(touch);
                    let bridge = latest(0.0).of(bridge);
                    let mass = latest(0.0).of(mass);
                    let root = latest(0.0).of(root);
                    let half = latest(0.0).of(half);
                    let give = latest(0.0).of(give);
                    let second = latest(0.0).of(second);
                    let open = latest(false).of(open);
                }
                let felt = (mass, root, half, give, second);
                named! {
                    let before = delay(false).of(piece);
                    let begins = choose(piece, choose(before, false, true), before);
                }
                // The first tick has no factor to keep.
                named! {
                    let kept = delay(false).of(p.always(true));
                    let works = choose(kept, worked, true);
                }
                let (worked, moving) = (works.along(&self.whose), moving.along(&self.whose));
                let begins = begins.along(&self.whose);
                named! {
                    let cos = latest(0.0).of(p.call_each(&slide, (worked, from_cos, cos_slope, moving, begins)));
                    let sin = latest(0.0).of(p.call_each(&slide, (worked, from_sin, sin_slope, moving, begins)));
                }
                let out = p.feedback(
                    (
                        (delay(0.0), delay(0.0), delay(0.0_f32), delay(0.0_f32)),
                        (delay(false), delay(0.0_f32)),
                    ),
                    |((turned, out_before, pushed, bridged), (moved, counted_before))| {
                        let sounds = p.call(&sounding, (strike, moved, open));
                        // Of each partial, the truth of its key.
                        let heard = sounds.along(&self.whose);
                        named! {
                            // Named first: a loop over the strings, which would keep two loops over the partials apart.
                            let kick = bridge * bridged.each();
                            // The hammer's push of the sample before goes into the speed here, so that one loop over the partials does all.
                            let after = turned + touch * pushed.along(&self.whose);
                        }
                        named! {
                            let awake = choose(sounds, 1.0_f32, 0.0).sum().above(0.0);
                            let count = counted_before;
                            let counted = choose(awake, choose(count.below(LOOK as f32 - 1.0), count + 1.0, 0.0), 0.0);
                            let due = count.below(1.0);
                        }
                        let (fast, far) = p.call_each(&trim, (after, out_before, due.each()));
                        named! {
                            let v = fast;
                            let energy = choose(heard, v * v + far * far, 0.0).sums(&self.whose);
                            let hit = far - kick.along(&self.string);
                            let turn = choose(heard, v * cos - hit * sin, 0.0);
                            let s = choose(heard, v * sin + hit * cos, 0.0);
                            // The choice stands around the product: `touch * 0` is no constant for the compiler.
                            let swing = choose(heard, touch * turn, 0.0).sums(&self.whose).wide();
                        }
                        let (push, .., flies) = p.call_each(&hammer, (felt, strike, swing));
                        let push = push.narrow();
                        named! {
                            let moved = choose(flies, true, choose(due.each(), energy.above(QUIET), sounds));
                            let bridged = (bridge * s.sums(&self.string)).sums(&self.key).sum();
                        }
                        (((turn, s, push, bridged), (moved, counted)), (bridged * LOUD, sounds))
                    },
                );
                (out, ())
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use clocked::Runner;
    use wasmi::{Engine, Linker, Module, Store};

    use super::*;
    use crate::{Bend, Place};

    /// What comes at a sample: what the hands do, and which keys are open where a case says so in place of the dampers.
    struct Sample<const KEYS: usize> {
        events: Vec<Event>,
        open: Option<[bool; KEYS]>,
    }

    fn finger(n: usize) -> Finger {
        Finger::ALL[n]
    }

    /// `finger` takes the key of this MIDI number, and throws its hammer when a speed is given.
    fn down(number: u8, by: usize, speed: Option<f32>) -> Event {
        let hammer = speed.map_or(Thrown::Stays, |speed| {
            Thrown::Flies(Speed::new(speed).expect("a speed"))
        });
        Event::Down {
            key: key(number),
            finger: finger(by),
            hammer,
        }
    }

    fn up(number: u8, by: usize, slowness: f32) -> Event {
        Event::Up {
            key: key(number),
            finger: finger(by),
            slowness: Share::new(slowness).expect("a share"),
        }
    }

    /// Keys that are held all the time, with the strikes and the open keys of each sample: a strike is the finger that holds
    /// the key going down again.
    fn held<const KEYS: usize>(
        keys: [Key; KEYS],
        played: impl Iterator<Item = ([f32; KEYS], [bool; KEYS])>,
    ) -> Vec<Sample<KEYS>> {
        let sample = |(speeds, open): ([f32; KEYS], _)| Sample {
            events: keys
                .into_iter()
                .zip(speeds)
                .filter(|&(_, speed)| speed > 0.0)
                .map(|(key, speed)| down(key.number(), 0, Some(speed)))
                .collect(),
            open: Some(open),
        };
        played.map(sample).collect()
    }

    /// The speed of each key's hammer that is thrown at a sample, as the circuit takes it, with what `hear` does with each event.
    fn strikes<const KEYS: usize>(
        events: &[Event],
        mut hear: impl FnMut(Event) -> Option<(usize, Speed)>,
    ) -> [f64; KEYS] {
        let mut strike = [0.0; KEYS];
        for &event in events {
            if let Some((k, speed)) = hear(event) {
                strike[k] = f64::from(speed.get());
            }
        }
        strike
    }

    /// The samples of the compiled circuit, with the numbers of a tuner under which every key starts held, and whether the
    /// circuit then remembers what it did before the first.
    fn compiled<const PLACES: usize, const STRINGS: usize, const KEYS: usize>(
        stringing: &Stringing<PLACES, STRINGS, KEYS>,
        rate: Rate,
        played: &[Sample<KEYS>],
    ) -> (Vec<f32>, bool) {
        let compiled = stringing.struck().compile();
        let [sound, tuning] = &compiled.clocks[..] else {
            panic!("two clocks")
        };
        let engine = Engine::default();
        let module = Module::new(&engine, &compiled.bytes).expect("valid");
        let mut store = Store::new(&engine, ());
        let instance = Linker::new(&engine)
            .instantiate_and_start(&mut store, &module)
            .expect("needs nothing");
        let memory = instance.get_memory(&store, "memory").expect("exported");
        let [tick, tune] = ["0", "1"].map(|clock| {
            instance
                .get_typed_func::<(i32, i32, i32), ()>(&store, clock)
                .expect("exported")
        });
        let input = compiled.free;
        let output = (input + sound.inputs.size.max(tuning.inputs.size)).next_multiple_of(16);
        let end = output + sound.outputs.size;
        memory
            .grow(&mut store, end.div_ceil(1 << 16) as u64)
            .expect("there is more");
        let whole = |size: usize| i32::try_from(size).expect("a size");
        let mut tuner = stringing.tuner(rate, [true; KEYS], Share::NONE);
        let mut numbers = *tuner.numbers();
        let (mut left, mut given) = (0, None);
        let mut sounded = [false; KEYS];
        let mut first = Vec::new();
        let samples = played.iter().enumerate().map(|(t, sample)| {
            let strike = strikes::<KEYS>(&sample.events, |event| tuner.hear(event));
            if left == 0 {
                let to_event = played[t + 1..]
                    .iter()
                    .position(|next| !next.events.is_empty());
                let most = to_event.map_or(u32::MAX, |samples| samples as u32 + 1);
                let (samples, told) = tuner.next(most, sounded);
                match told {
                    Tick::No => {}
                    Tick::Again => given = None,
                    Tick::Others(new) => (numbers, given) = (*new, None),
                }
                left = samples;
            }
            left -= 1;
            let mut record = numbers;
            record.4 = sample.open.unwrap_or(record.4);
            if given != Some(record) {
                let bytes = &mut memory.data_mut(&mut store)[input..output];
                compiled.write::<Tuning, _>(record, bytes);
                tune.call(&mut store, (whole(input), whole(output), 1))
                    .expect("nothing in it traps");
                if first.is_empty() {
                    first = memory.data(&store)[..compiled.state.len()].to_vec();
                }
                given = Some(record);
            }
            let bytes = &mut memory.data_mut(&mut store)[input..output];
            compiled.write::<Sound, _>(strike, bytes);
            tick.call(&mut store, (whole(input), whole(output), 1))
                .expect("nothing in it traps");
            let (heard, sounds) = compiled.read::<Sound, _>(&memory.data(&store)[output..end]);
            sounded = sounds;
            heard
        });
        let samples = samples.collect();
        (samples, memory.data(&store).starts_with(&first))
    }

    /// What a key does in a sample.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Does {
        /// It is still: nothing of its strings turns.
        Sleeps,
        /// Its hammer is thrown or flies, or it goes on moving: it sounded, and no look has found it still since.
        Moves,
        /// It was not moving and is open, and another key moves.
        Answers,
    }

    /// The samples of the Rust for these keys, called by the rule of the circuit, and what each key does in each.
    fn rust<const PLACES: usize, const STRINGS: usize, const KEYS: usize>(
        stringing: &Stringing<PLACES, STRINGS, KEYS>,
        rate: Rate,
        played: &[Sample<KEYS>],
    ) -> (Vec<f32>, Vec<[Does; KEYS]>) {
        let second = 1.0 / f64::from(rate.get());
        let mut bank = Bank::new();
        let mut unisons = stringing
            .keys
            .map(|key| Unison::new(key, &mut bank, f64::from(rate.get())));
        let mut hands = Hands::REST;
        for key in stringing.keys {
            hands.hear(down(key.number(), 0, None), &mut unisons);
        }
        for unison in &mut unisons {
            unison.wake(0, &mut bank);
        }
        let (mut runner, mut force) = (Runner::new(Sound), 0.0);
        let mut moved = [false; KEYS];
        let mut counted = 0;
        let mut slept = [true; KEYS];
        let samples = played.iter().map(|sample| {
            let tick = runner.tick();
            let strike = strikes::<KEYS>(&sample.events, |event| hands.hear(event, &mut unisons));
            // As a key that wakes in the Rust.
            for (unison, slept) in unisons.iter_mut().zip(slept) {
                if slept {
                    unison.settle(&mut bank);
                }
            }
            let open = sample
                .open
                .unwrap_or(unisons.each_ref().map(Unison::answers));
            let of_itself: [bool; KEYS] = std::array::from_fn(|k| strike[k] > 0.0 || moved[k]);
            let any = of_itself.contains(&true);
            let does = std::array::from_fn(|k| match (of_itself[k], open[k] && any) {
                (true, _) => Does::Moves,
                (false, true) => Does::Answers,
                (false, false) => Does::Sleeps,
            });
            let awake = does.iter().any(|does| *does != Does::Sleeps);
            let due = counted == 0;
            counted = if awake { (counted + 1) % LOOK } else { 0 };
            // The circuit adds the pulls of the keys in eight lanes, and then the lanes.
            let mut lanes = [-0.0; LANES];
            for (k, unison) in unisons.iter_mut().enumerate() {
                let groups = unison.courses[0].groups.start
                    ..unison.courses.last().expect("a course").groups.end;
                lanes[k % LANES] += match does[k] {
                    Does::Sleeps => {
                        unison.sleep(&mut bank);
                        // Its way goes on.
                        if unison.due() {
                            unison.go(&mut bank);
                        }
                        if unison.left() > 0 {
                            bank.slide(groups);
                            unison.pass(1, &mut bank);
                        }
                        moved[k] = false;
                        0.0
                    }
                    Does::Moves | Does::Answers => {
                        if strike[k] > 0.0 {
                            unison.strike(Speed::new(strike[k] as f32).expect("a speed"));
                        }
                        let flies = unison.fed();
                        // Of the strings as the sample begins, and between two looks a key that sounds goes on moving.
                        moved[k] = flies || !due || bank.squares(groups.clone()) > QUIET;
                        let pull = unison.step(tick, &mut bank, force, second);
                        if counted == 0 {
                            bank.trim(groups);
                        }
                        pull
                    }
                };
            }
            force = lanes.into_iter().sum();
            slept = does.map(|does| does == Does::Sleeps);
            (LOUD * force, does)
        });
        samples.unzip()
    }

    /// The circuit of these keys gives the samples of the Rust. Answers what each key did.
    fn law<const PLACES: usize, const STRINGS: usize, const KEYS: usize>(
        stringing: &Stringing<PLACES, STRINGS, KEYS>,
        rate: u32,
        played: &[Sample<KEYS>],
    ) -> (bool, Vec<[Does; KEYS]>) {
        let rate = Rate::new(rate).expect("a rate");
        let (heard, rests) = compiled(stringing, rate, played);
        let (rust, does) = rust(stringing, rate, played);
        let apart = rust
            .iter()
            .zip(heard)
            .position(|(rust, heard)| rust.to_bits() != heard.to_bits());
        assert_eq!(apart, None, "{:?} at {rate:?}", stringing.keys);
        (rests, does)
    }

    /// For each key a soft stroke, a hard one while that rings, and one while its hammer is still on the string.
    fn strokes<const KEYS: usize>(t: usize) -> [f32; KEYS] {
        std::array::from_fn(|k| {
            [(0, 0.5), (1_801, 5.0), (1_850, 2.0)]
                .into_iter()
                .find_map(|(at, speed)| (t == at + 200 + 7 * k).then_some(speed))
                .unwrap_or(0.0)
        })
    }

    fn key(number: u8) -> Key {
        Key::midi(number).expect("on the keyboard")
    }

    fn all() -> Stringing<10_344, 236, 88> {
        let keys: Vec<Key> = Key::all().collect();
        Stringing::new(keys.try_into().expect("88")).expect("the sizes of all keys")
    }

    fn of<const PLACES: usize, const STRINGS: usize, const KEYS: usize>(
        keys: [u8; KEYS],
    ) -> Stringing<PLACES, STRINGS, KEYS> {
        Stringing::new(keys.map(key)).expect("the sizes of these keys")
    }

    #[test]
    fn the_compiled_strings_of_a_key_give_the_samples_of_the_rust() {
        fn one<const PLACES: usize, const STRINGS: usize>(number: u8, rate: u32, samples: usize) {
            let stringing = of::<PLACES, STRINGS, 1>([number]);
            let played = (0..samples).map(|t| (strokes(t), [true]));
            law(&stringing, rate, &held(stringing.keys, played));
        }
        // One string that moves in two directions, two strings, and three.
        one::<320, 2>(24, 48_000, 24_000);
        one::<192, 2>(40, 48_000, 24_000);
        one::<120, 3>(57, 48_000, 48_000);
        one::<120, 3>(57, 44_100, 48_000);
        // At 16 kHz some of its places have no partial.
        one::<120, 3>(57, 16_000, 24_000);
    }

    #[test]
    fn the_compiled_strings_of_all_keys_give_the_samples_of_the_rust() {
        let stringing = all();
        // Every third key has its damper on the strings, and it goes up half way.
        let open = |t: usize| std::array::from_fn(|k| k % 3 != 0 || t >= 2_000);
        law(
            &stringing,
            48_000,
            &held(stringing.keys, (0..4_000).map(|t| (strokes(t), open(t)))),
        );
    }

    #[test]
    fn keys_that_sleep_and_wake_give_the_samples_of_the_rust() {
        let stringing = of::<192, 12, 4>([57, 105, 107, 108]);
        // A high key is touched so softly that in its first samples the strings get less than what counts as motion. Then a low
        // key rings on, a high one is struck while it does, and the high one again when it is still.
        let speed = |t, k| match (t, k) {
            (10, 1) => 1.0 / 512.0,
            (100, 0) => 0.5,
            (200 | 60_000, 1) => 0.25,
            _ => 0.0,
        };
        // Of the two keys that nothing strikes, one is open from the start, and the damper of the other goes up later.
        let open = |t| [false, false, true, t >= 3_000];
        let played = (0..64_000).map(|t| (std::array::from_fn(|k| speed(t, k)), open(t)));
        let (_, does) = law(&stringing, 48_000, &held(stringing.keys, played));
        let first = |k: usize, when: &dyn Fn(usize, Does, Does) -> bool| {
            (1..does.len()).find(|&t| when(t, does[t - 1][k], does[t][k]))
        };
        let others_move = |t: usize, k| (0..4).any(|j| j != k && does[t][j] == Does::Moves);
        let damped_sleeps = first(1, &|t, was, is| {
            was == Does::Moves && is == Does::Sleeps && others_move(t, 1)
        });
        let hammer_wakes = first(1, &|t, was, is| {
            was == Does::Sleeps && is == Does::Moves && speed(t, 1) > 0.0
        });
        let damper_wakes = first(3, &|t, was, is| {
            was == Does::Sleeps && is == Does::Answers && !open(t - 1)[3] && open(t)[3]
        });
        let stroke_wakes = first(2, &|t, was, is| {
            was == Does::Sleeps && is == Does::Answers && speed(t, 1) > 0.0
        });
        let events = [damped_sleeps, hammer_wakes, damper_wakes, stroke_wakes];
        assert!(events.iter().all(Option::is_some), "{events:?}");
    }

    #[test]
    fn a_key_whose_damper_falls_after_the_bridge_pulled_it_moves_until_a_look() {
        // The second key is struck so softly that the first, which only answers, stays far below what counts as motion.
        let stringing = of::<48, 6, 2>([107, 108]);
        let played = |damped: usize| {
            let played = (0..1_000).map(move |t| {
                (
                    [0.0, if t == 10 { 1.0 / 512.0 } else { 0.0 }],
                    [t < damped, true],
                )
            });
            held(stringing.keys, played)
        };
        let rate = Rate::new(48_000).expect("a rate");
        let (heard, _) = rust(&stringing, rate, &played(usize::MAX));
        // The first pull is the first sound. In the next sample the first key has sounded, so it goes on moving.
        let damped = heard.iter().position(|&out| out != 0.0).expect("a sound") + 2;
        let (_, does) = law(&stringing, 48_000, &played(damped));
        // The stroke woke the keyboard, so the looks are whole counts of samples after it.
        let look = 10 + LOOK as usize;
        assert!(damped < look);
        assert_eq!(does[10][0], Does::Answers);
        assert_eq!(does[damped][0], Does::Moves);
        assert_eq!(does[look][0], Does::Moves);
        assert_eq!(does[look + 1][0], Does::Sleeps);
    }

    #[test]
    fn partials_near_the_floor_become_zero_when_those_of_the_rust_do() {
        // So soft a stroke that all it gives is near [`FLOOR`]: in a louder sound a partial that small is lost in the sum.
        let played = (0..3_000).map(|t| ([if t == 0 { 1.0 / 4_096.0 } else { 0.0 }], [true]));
        let stringing = of::<120, 3, 1>([57]);
        law(&stringing, 48_000, &held(stringing.keys, played));
    }

    #[test]
    fn a_struck_key_comes_to_rest() {
        let played = (0..100_000).map(|t| ([if t == 0 { 5.0 } else { 0.0 }], [true]));
        let one = of::<24, 3, 1>([108]);
        let (rests, does) = law(&one, 48_000, &held(one.keys, played));
        assert!(rests);
        assert_eq!(does.last(), Some(&[Does::Sleeps]));
        // Beside a key that only answers: both are looked at in one sample, so neither keeps the other awake.
        let played = (0..100_000).map(|t| ([0.0, if t == 0 { 5.0 } else { 0.0 }], [true; 2]));
        let two = of::<48, 6, 2>([107, 108]);
        let (rests, does) = law(&two, 48_000, &held(two.keys, played));
        assert!(rests);
        assert_eq!(does.last(), Some(&[Does::Sleeps; 2]));
    }

    #[test]
    fn dampers_that_fall_give_the_samples_of_the_rust() {
        let pedal = |share| Event::Pedal(Share::new(share).expect("a share"));
        // Two keys with dampers on one and on three strings, and one with no damper, which answers them.
        let stringing = of::<336, 8, 3>([40, 57, 105]);
        let events = |t| match t {
            100 => vec![down(40, 0, Some(2.0)), down(57, 0, Some(2.0))],
            // One comes up at once and one slowly.
            2_000 => vec![up(40, 0, 0.0), up(57, 0, 1.0)],
            // New strokes catch the one that came up first on its way.
            2_300 | 6_020 => vec![down(40, 0, Some(2.0))],
            // The other is struck again when it has long been still.
            60_000 => vec![down(57, 0, Some(2.0))],
            // Under a half pedal the damper of the other comes to lie half down, and that of the first when it comes up.
            4_000 => vec![pedal(0.5)],
            4_010 => vec![up(40, 0, 0.5)],
            6_000 | 9_500 => vec![pedal(0.0)],
            6_021 => vec![up(40, 0, 1.0)],
            9_000 => vec![pedal(1.0)],
            _ => Vec::new(),
        };
        let played: Vec<Sample<3>> = (0..62_000)
            .map(|t| Sample {
                events: events(t),
                open: None,
            })
            .collect();
        let (_, does) = law(&stringing, 48_000, &played);
        // The other key slept, so its stroke wakes it.
        assert_eq!(does[59_999][1], Does::Sleeps);
        law(&stringing, 44_100, &played);

        // All dampers of the keyboard fall in one sample.
        let stringing = all();
        let played: Vec<Sample<88>> = (0..1_600)
            .map(|t| Sample {
                events: match t {
                    0..88 => vec![down(stringing.keys[t].number(), 0, Some(2.0))],
                    600 => stringing.keys.map(|key| up(key.number(), 0, 0.0)).to_vec(),
                    _ => Vec::new(),
                },
                open: None,
            })
            .collect();
        law(&stringing, 48_000, &played);
    }

    #[test]
    fn bends_give_the_samples_of_the_rust() {
        let bend = |by, semitones| Event::Bend {
            finger: finger(by),
            by: Bend::semitones(semitones).expect("a bend"),
        };
        let bend_all = |semitones| Event::BendAll(Bend::semitones(semitones).expect("a bend"));
        let slide = |by, place| Event::Slide {
            finger: finger(by),
            to: Place::new(place).expect("a place"),
        };
        let stringing = of::<336, 8, 3>([40, 57, 105]);
        let events = |t| match t {
            // Each of two keys has a finger of its own, and the one that held them from the start lets them go.
            0 => vec![up(40, 0, 0.0), up(57, 0, 0.0)],
            100 => vec![down(40, 1, Some(2.0)), down(57, 2, Some(2.0))],
            // The bend of one finger, then of all, and another bend of all while the strings are on the way.
            1_000 => vec![bend(1, 1.5)],
            3_000 => vec![bend_all(-2.0)],
            3_200 => vec![bend_all(0.5)],
            5_000 => vec![down(57, 2, Some(3.0))],
            // A second finger takes the key, with what it did before, and leaves it to the first one.
            6_000 => vec![bend(4, -1.0), slide(4, -0.5), down(57, 4, None)],
            6_500 => vec![up(57, 4, 0.0)],
            // A finger slides with no hammer on the string, and strikes where it then is, when `touch` keeps still again.
            6_600 => vec![slide(2, 0.6)],
            7_800 => vec![down(57, 2, Some(2.0))],
            // A bend while a damper falls.
            8_000 => vec![up(40, 1, 1.0)],
            8_100 => vec![bend_all(3.0)],
            9_000 => vec![up(57, 2, 0.0)],
            // A silent key is bent, by all and by a finger that holds nothing yet, and then struck.
            150_000 => vec![bend_all(-1.0), bend(5, 2.0), slide(5, 0.3)],
            150_200 => vec![down(40, 5, Some(2.0))],
            // The finger lets all keys go.
            151_000 => vec![Event::LetGo(finger(5))],
            _ => Vec::new(),
        };
        let played: Vec<Sample<3>> = (0..152_000)
            .map(|t| Sample {
                events: events(t),
                open: None,
            })
            .collect();
        let (_, does) = law(&stringing, 48_000, &played);
        assert_eq!(does[150_199][0], Does::Sleeps);
        law(&stringing, 44_100, &played);

        // All 88 keys, struck one a sample, and the bend of all never pauses.
        let stringing = all();
        let played: Vec<Sample<88>> = (0..1_600)
            .map(|t| Sample {
                events: match t {
                    0..88 => vec![down(stringing.keys[t].number(), 0, Some(2.0))],
                    _ if t % 128 == 0 => vec![bend_all((t / 128 % 5) as f32 - 2.0)],
                    _ => Vec::new(),
                },
                open: None,
            })
            .collect();
        law(&stringing, 48_000, &played);
    }
}
