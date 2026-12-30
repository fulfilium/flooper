//! The strings and the hammers of some keys, or of all, written in the language of circuits: the equations of [`crate::bank`],
//! [`crate::contact`] and [`crate::math`]. Their samples are those of that Rust times 128, bit for bit until a partial comes near
//! [`FLOOR`], because the Rust looks for such partials only once in 512 samples. With many keys that is so if their pulls are added
//! in the order of the circuit's `sum`; the looper has another. The instrument does not play it:
//! `docs/strings.md` says what is missing for that.

use circuits::numbers::{Circuit, Signal};
use circuits::{On, Spans, choose, delay, latest, named};
use clocked::Clock;

use crate::bank::{Bank, FLOOR};
use crate::contact::Head;
use crate::key::{Hand, Unison, Whole};
use crate::math::LANES;
use crate::scale::strung;
use crate::{Finger, Key, Rate};

/// What a definition is, and each name in its equations, in plain English.
pub struct Words {
    pub definition: &'static str,
    pub is: &'static str,
    pub names: &'static [(&'static str, &'static str)],
}

/// The clock of the samples.
pub struct Sound;
impl Clock for Sound {}

/// The clock of the [`Numbers`]. It ticks when they are given, and they hold until its next tick.
pub struct Tuning;
impl Clock for Tuning {}

type Wide<'p> = Signal<'p, Sound, f64>;

/// What a hammer is made of, `give` of the string that it touches, and how long a sample is.
type Felt<S> = (S, S, S, S, S);
const FELT: Felt<&str> = ("mass", "root", "half", "give", "second");

/// What of the strings and hammers stays the same from strike to strike: `cos`, `sin` and `touch` of each place, `bridge` of
/// each string, and what each key's hammer is made of. A place is one partial of one string, or none, and then it is zero.
pub type Numbers<const PLACES: usize, const STRINGS: usize, const KEYS: usize> = (
    [f32; PLACES],
    [f32; PLACES],
    [f32; PLACES],
    [f32; STRINGS],
    Felt<[f64; KEYS]>,
);
/// What the hammer does: `push`, `force`, `pressed` and `speed`.
type Blow<S> = (S, S, S, S);
const BLOW: Blow<&str> = ("push", "force", "pressed", "speed");
type Hammer = On<Sound, (Felt<f64>, f64, f64), Blow<f64>>;
/// The circuit of the strings and hammers of some keys. At a sample the speed of each key's hammer that is thrown at that
/// sample goes in, or zero, and what is heard comes out.
pub type Struck<const PLACES: usize, const STRINGS: usize, const KEYS: usize> = (
    On<Sound, [f64; KEYS], f32>,
    On<Tuning, Numbers<PLACES, STRINGS, KEYS>, ()>,
);

/// The strings of the looper are as quiet as this, and `flooper::loud` is where they get their volume. A power of two leaves
/// each bit of a sample but those of its exponent.
const LOUD: f32 = 128.0;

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
                ((flew, left, pressed, winding), (push, force, pressed, speed))
            },
        )
    })
}

type Trim = On<Sound, (f32, f32), (f32, f32)>;

const TRIM: Words = Words {
    definition: "trim",
    is: "A partial that is far too faint to hear becomes zero. A processor is slow with numbers that are almost zero, and quick with zero.",
    names: &[
        (
            "after",
            "How fast each partial moves after the push of the hammer.",
        ),
        ("s", "How far each partial is out after its turn."),
        (
            "fast",
            "How fast each partial moves when the sample ends, or zero.",
        ),
        (
            "far",
            "How far each partial is out when the sample ends, or zero.",
        ),
    ],
};

/// A comparison and no square: the square of a number is subnormal long before the number is.
fn trimmed(x: Signal<'_, Sound, f32>) -> Signal<'_, Sound, f32> {
    let faint = choose(x.below(FLOOR), x.above(-FLOOR), false);
    choose(faint, 0.0, x)
}

/// What [`crate::bank::trim`] does, at each sample.
fn trim() -> Circuit<Trim> {
    let names = (("after", "s"), ("fast", "far"));
    Circuit::<Trim>::new("trim", names, |_, (after, s)| (trimmed(after), trimmed(s)))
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
        ("v", "How fast each partial moves when the sample begins."),
        (
            "kick",
            "How far the bridge moves the partials of each string. All strings pulled it.",
        ),
        (
            "hit",
            "How far each partial is out, after the bridge moved it.",
        ),
        ("turn", "How fast each partial moves after its turn."),
        ("s", "How far each partial is out after its turn."),
        (
            "after",
            "How fast each partial moves after the push of the hammer.",
        ),
        ("bridged", "The pull of all strings on the bridge."),
        (
            "out",
            "That pull, made loud enough for a loudspeaker. This is what you hear.",
        ),
    ],
};

/// The words of each definition that the page shows: those here, and `exp`, `ln` and `power` of `circuits::numbers`.
pub const WORDS: [Words; 6] = [STRINGS, HAMMER, TRIM, POWER, EXP, LN];

/// Which places belong to which string, and which strings to which key.
pub struct Stringing<const PLACES: usize, const STRINGS: usize, const KEYS: usize> {
    keys: [Key; KEYS],
    /// The string of each place, the key of each string, and the key of each place: the first two, one after the other.
    string: Spans<PLACES, STRINGS>,
    key: Spans<STRINGS, KEYS>,
    whose: Spans<PLACES, KEYS>,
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

    /// The keys as the instrument has them, each held down, so that no damper lies on its strings.
    fn held(&self, rate: Rate) -> (Bank<Sound>, [Unison; KEYS]) {
        let mut bank = Bank::new();
        let unisons = self.keys.map(|key| {
            let mut unison = Unison::new(key, &mut bank, f64::from(rate.get()));
            unison.down(Finger::ALL[0], Hand::REST, Whole::REST);
            unison.wake(0, &mut bank);
            unison
        });
        (bank, unisons)
    }

    /// The numbers of these keys when no damper lies on them.
    #[must_use]
    pub fn numbers(&self, rate: Rate) -> Numbers<PLACES, STRINGS, KEYS> {
        let (bank, unisons) = self.held(rate);
        let zero = [0.0; PLACES];
        let (mut cos, mut sin, mut touch) = (zero, zero, zero);
        let mut bridges = [0.0; STRINGS];
        let mut felt = [[0.0; KEYS]; 5];
        let mut strings = bridges.iter_mut();
        let mut from = 0;
        for (k, (unison, key)) in unisons.iter().zip(self.keys).enumerate() {
            let Head { mass, root, half } = unison.head;
            let second = 1.0 / f64::from(rate.get());
            for (all, own) in felt.iter_mut().zip([mass, root, half, unison.give, second]) {
                all[k] = own;
            }
            for (course, bridge) in unison.courses.iter().zip(&mut strings) {
                *bridge = course.bridge;
                for (group, at) in course.groups.clone().zip((from..).step_by(LANES)) {
                    let (c, s, t) = bank.group(group);
                    cos[at..][..LANES].copy_from_slice(&c);
                    sin[at..][..LANES].copy_from_slice(&s);
                    touch[at..][..LANES].copy_from_slice(&t);
                }
                from += places(key);
            }
        }
        (cos, sin, touch, bridges, felt.into())
    }

    /// The strings of these keys, and a hammer for each key. A partial is a pair of numbers that turns, and all strings pull
    /// one bridge, which moves each of them a sample later.
    #[must_use]
    pub fn struck(&self) -> Circuit<Struck<PLACES, STRINGS, KEYS>> {
        let (hammer, trim) = (hammer(), trim());
        // What the clock of the numbers gives has these names, and what a sample hears of it has the short ones.
        let felt = ("new_mass", "new_root", "new_half", "new_give", "new_second");
        let numbers = ("new_cos", "new_sin", "new_touch", "new_bridge", felt);
        Circuit::<Struck<PLACES, STRINGS, KEYS>>::new(
            "strings",
            (("strike", "out"), (numbers, ())),
            |p, (strike, (cos, sin, touch, bridge, (mass, root, half, give, second)))| {
                named! {
                    let cos = latest(0.0).of(cos);
                    let sin = latest(0.0).of(sin);
                    let touch = latest(0.0).of(touch);
                    let bridge = latest(0.0).of(bridge);
                    let mass = latest(0.0).of(mass);
                    let root = latest(0.0).of(root);
                    let half = latest(0.0).of(half);
                    let give = latest(0.0).of(give);
                    let second = latest(0.0).of(second);
                }
                let felt = (mass, root, half, give, second);
                let out = p.feedback(
                    (delay(0.0), delay(0.0), delay(0.0_f32)),
                    |(fast, far, bridged)| {
                        named! {
                            let v = fast;
                            let kick = bridge * bridged.each();
                            let hit = far - kick.along(&self.string);
                            let turn = v * cos - hit * sin;
                            let s = v * sin + hit * cos;
                            let swing = (touch * turn).sums(&self.whose).wide();
                        }
                        let (push, ..) = p.call_each(&hammer, (felt, strike, swing));
                        named! {
                            let after = turn + touch * push.narrow().along(&self.whose);
                            let bridged = (bridge * s.sums(&self.string)).sums(&self.key).sum();
                        }
                        let (fast, far) = p.call_each(&trim, (after, s));
                        ((fast, far, bridged), bridged * LOUD)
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
    use crate::Speed;

    /// The samples of the compiled circuit, `strikes` for each, and whether it then remembers what it did before the first.
    fn compiled<const PLACES: usize, const STRINGS: usize, const KEYS: usize>(
        stringing: &Stringing<PLACES, STRINGS, KEYS>,
        rate: Rate,
        strikes: impl Iterator<Item = [f64; KEYS]>,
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
        let record = &mut memory.data_mut(&mut store)[input..output];
        compiled.write::<Tuning, _>(stringing.numbers(rate), record);
        tune.call(&mut store, (whole(input), whole(output), 1))
            .expect("nothing in it traps");
        let first = memory.data(&store)[..compiled.state.len()].to_vec();
        let samples = strikes.map(|strike| {
            let record = &mut memory.data_mut(&mut store)[input..output];
            compiled.write::<Sound, _>(strike, record);
            tick.call(&mut store, (whole(input), whole(output), 1))
                .expect("nothing in it traps");
            compiled.read::<Sound, _>(&memory.data(&store)[output..end])
        });
        let samples = samples.collect();
        (samples, memory.data(&store).starts_with(&first))
    }

    /// The samples of the Rust for these keys, `strikes` for each.
    fn rust<const PLACES: usize, const STRINGS: usize, const KEYS: usize>(
        stringing: &Stringing<PLACES, STRINGS, KEYS>,
        rate: Rate,
        strikes: impl Iterator<Item = [f64; KEYS]>,
    ) -> Vec<f32> {
        let second = 1.0 / f64::from(rate.get());
        let (mut bank, mut unisons) = stringing.held(rate);
        let (mut runner, mut force) = (Runner::new(Sound), 0.0);
        let samples = strikes.map(|strike| {
            let tick = runner.tick();
            // The circuit adds the pulls of the keys in eight lanes, and then the lanes.
            let mut lanes = [-0.0; LANES];
            for (k, (unison, speed)) in unisons.iter_mut().zip(strike).enumerate() {
                if speed > 0.0 {
                    unison.strike(Speed::new(speed as f32).expect("a speed"));
                }
                lanes[k % LANES] += unison.step(tick, &mut bank, force, second);
                unison.looked(&mut bank);
            }
            force = lanes.into_iter().sum();
            LOUD * force
        });
        samples.collect()
    }

    /// The circuit of these keys gives the samples of the Rust.
    fn law<const PLACES: usize, const STRINGS: usize, const KEYS: usize>(
        keys: [Key; KEYS],
        rate: u32,
        samples: usize,
    ) {
        let stringing = Stringing::<PLACES, STRINGS, KEYS>::new(keys).expect("the sizes of these");
        let rate = Rate::new(rate).expect("a rate");
        // For each key a soft stroke, a hard one while that rings, and one while its hammer is still on the string.
        let strikes = |t: usize| {
            std::array::from_fn(|k| {
                [(0, 0.5), (1_801, 5.0), (1_850, 2.0)]
                    .into_iter()
                    .find_map(|(at, speed)| (t == at + 200 + 7 * k).then_some(speed))
                    .unwrap_or(0.0)
            })
        };
        let strikes = || (0..samples).map(strikes);
        let (heard, _) = compiled(&stringing, rate, strikes());
        let apart = rust(&stringing, rate, strikes())
            .iter()
            .zip(heard)
            .position(|(rust, heard)| rust.to_bits() != heard.to_bits());
        assert_eq!(apart, None, "{keys:?} at {rate:?}");
    }

    fn key(number: u8) -> Key {
        Key::midi(number).expect("on the keyboard")
    }

    #[test]
    fn the_compiled_strings_of_a_key_give_the_samples_of_the_rust() {
        // One string that moves in two directions, two strings, and three.
        law::<320, 2, 1>([key(24)], 48_000, 24_000);
        law::<192, 2, 1>([key(40)], 48_000, 24_000);
        law::<120, 3, 1>([key(57)], 48_000, 48_000);
        law::<120, 3, 1>([key(57)], 44_100, 48_000);
        // At 16 kHz some of its places have no partial.
        law::<120, 3, 1>([key(57)], 16_000, 24_000);
    }

    #[test]
    fn the_compiled_strings_of_all_keys_give_the_samples_of_the_rust() {
        let keys: Vec<Key> = Key::all().collect();
        law::<10_344, 236, 88>(keys.try_into().expect("88"), 48_000, 4_000);
    }
    #[test]
    fn a_struck_key_comes_to_rest() {
        let (key, rate) = (key(108), Rate::new(48_000).expect("a rate"));
        let stringing = Stringing::<24, 3, 1>::new([key]).expect("the sizes of this key");
        let strikes = || (0..100_000).map(|t| [if t == 0 { 5.0 } else { 0.0 }]);
        let (heard, rests) = compiled(&stringing, rate, strikes());
        assert!(rests);
        let apart = rust(&stringing, rate, strikes()).into_iter().zip(heard);
        let apart = apart
            .map(|(rust, heard)| (rust - heard).abs())
            .fold(0.0, f32::max);
        assert!(apart < 1e-12, "{apart}");
    }
}
