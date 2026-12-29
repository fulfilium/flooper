//! One string of a key and its hammer, written in the language of circuits: the equations of [`crate::bank`],
//! [`crate::contact`] and [`crate::math`] for the first eight partials. Its samples are those of that Rust, bit for bit. The
//! instrument does not play it: `docs/strings.md` says what is missing for that.

use circuits::numbers::Signal;
use circuits::{On, choose, delay};
use clocked::Clock;
use diagram::{Words, Written, named};

use crate::bank::Bank;
use crate::key::Unison;
use crate::{Key, Rate, Speed};

/// The clock of the samples.
pub struct Sound;
impl Clock for Sound {}

type Wide<'p> = Signal<'p, Sound, f64>;
type Function = On<Sound, f64, f64>;
type Power = On<Sound, (f64, f64), f64>;

/// What a hammer is made of, `give` of the string that it touches, and how long a sample is.
type Felt<S> = (S, S, S, S, S);
const FELT: Felt<&str> = ("mass", "root", "half", "give", "second");

/// What of a string stays the same from strike to strike.
pub type Numbers = ([f32; 8], [f32; 8], [f32; 8], f32, Felt<f64>);
/// What goes in at a sample. The last is the speed of a hammer that is thrown at that sample, or zero.
pub type Given = (Numbers, f64);
/// What the hammer does: `push`, `force`, `pressed` and `speed`.
type Blow<S> = (S, S, S, S);
const BLOW: Blow<&str> = ("push", "force", "pressed", "speed");
type Hammer = On<Sound, (Felt<f64>, f64, f64), Blow<f64>>;
/// What comes out at a sample: what is heard, and the named values on the way.
pub type Heard = (
    f32,
    f32,
    f64,
    Blow<f64>,
    [f32; 8],
    [f32; 8],
    [f32; 8],
    [f32; 8],
);
/// The circuit of one string.
pub type Lone = On<Sound, Given, Heard>;

/// The strings of the looper are as quiet as this, and `flooper::loud` is where they get their volume. A power of two leaves
/// each bit of a sample but those of its exponent.
const LOUD: f32 = 128.0;

fn exp() -> Written<Function> {
    let words = &[
        ("x", "Any number."),
        ("whole", "How many times two is multiplied by itself."),
        ("r", "What is left of x after that."),
        (
            "series",
            "e to the power r, by the first terms of its series.",
        ),
        ("out", "e to the power x."),
    ];
    Written::<Function>::new("exp", words, ("x", "out"), |p, x| {
        named! { p;
            let whole = (x / std::f64::consts::LN_2 + 0.5).floor();
            let r = x - whole * std::f64::consts::LN_2;
            let series = (1..13)
                .rev()
                .fold(1.0 + 1.0 * r / 13.0, |y, n| 1.0 + y * r / f64::from(n));
        }
        series.scale(whole)
    })
}

fn ln() -> Written<Function> {
    let words = &[
        ("x", "A number above zero."),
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
        ("whole", "How often x was halved."),
        ("out", "The natural logarithm of x."),
    ];
    Written::<Function>::new("ln", words, ("x", "out"), |p, x| {
        named! { p;
            let near = x.scale(0.0 - x.exponent());
            let above = near.above(std::f64::consts::SQRT_2);
            let m = choose(above, near / 2.0, near);
            let part = (m - 1.0) / (m + 1.0);
            let q = part * part;
            let series = (0..11)
                .rev()
                .fold(0.0 * q + 1.0 / 23.0, |y, n| y * q + 1.0 / f64::from(2 * n + 1));
            let whole = choose(above, x.exponent() + 1.0, x.exponent());
        }
        whole * std::f64::consts::LN_2 + 2.0 * part * series
    })
}

fn power() -> Written<Power> {
    let words = &[
        ("x", "A number above zero."),
        ("y", "Any number."),
        ("out", "x to the power y."),
    ];
    let (exp, ln) = (exp(), ln());
    Written::<Power>::new("power", words, (("x", "y"), "out"), |p, (x, y)| {
        p.call(&exp, y * p.call(&ln, x))
    })
}

fn positive(x: Wide<'_>) -> Wide<'_> {
    choose(x.above(0.0), x, 0.0)
}

const HAMMER: Words = &[
    ("mass", "The mass of the hammer, in kilograms."),
    ("root", "How hard the felt is."),
    (
        "half",
        "How much harder the felt gets when it is pressed in.",
    ),
    (
        "give",
        "How much speed a push of one newton second gives the string where the hammer strikes.",
    ),
    ("second", "How long a sample is, in seconds."),
    (
        "strike",
        "The speed of a hammer that is thrown at this sample, in metres a second. Zero when none is.",
    ),
    (
        "string",
        "The speed of the string where the hammer strikes, in metres a second.",
    ),
    ("struck", "Whether a hammer is thrown at this sample."),
    (
        "flies",
        "Whether the hammer moves. It is caught two millimetres behind the string.",
    ),
    (
        "speed",
        "The speed of the hammer, in metres a second, towards the string. Its weight pulls it back.",
    ),
    (
        "deep",
        "How far the felt is pressed in when the sample begins, in metres.",
    ),
    (
        "wound",
        "How much the felt is wound up like a spring when the sample begins. Half its square is energy, in joules.",
    ),
    ("closing", "How fast hammer and string come together."),
    ("moved", "How much a push changes that speed."),
    (
        "middle",
        "How far the felt is pressed in in the middle of the sample, if nothing pushed.",
    ),
    ("touches", "Whether the hammer touches the string."),
    ("stiff", "How stiff the felt is at that depth."),
    (
        "slope",
        "How much of the force comes from the speed, not the depth.",
    ),
    (
        "pull",
        "The force between them, if the felt could also pull. Below zero, it lets go.",
    ),
    ("force", "The force between hammer and string, in newtons."),
    (
        "push",
        "The force times the length of the sample: what the string gets and the hammer loses.",
    ),
    (
        "mean",
        "How fast hammer and string come together, after half the push.",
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
        "How far the felt is pressed in when the sample ends, in metres. Below zero, how far the hammer is from the string.",
    ),
];

fn hammer() -> Written<Hammer> {
    let power = power();
    let names = ((FELT, "strike", "string"), BLOW);
    Written::<Hammer>::new("hammer", HAMMER, names, |p, (felt, strike, string)| {
        let (mass, root, half, give, second) = felt;
        named! { p;
            let struck = strike.above(0.0);
        }
        p.feedback(
            (delay(false), delay(0.0), delay(0.0), delay(0.0)),
            |(flew, left, pressed, winding)| {
                named! { p;
                    let flies = choose(struck, true, flew);
                    let speed = choose(struck, strike, left) - 9.81 * second;
                    let deep = choose(struck, 0.0, pressed);
                    let wound = choose(struck, 0.0, winding);
                    let closing = speed - string;
                    let moved = 1.0 / mass + give;
                    let middle = deep + 0.5 * second * closing;
                    let touches = choose(flies, middle.above(0.0), false);
                    let stiff = choose(touches, root * p.call(&power, (middle, half)), 0.0);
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

/// One string that a hammer strikes: eight partials, each a pair of numbers that turns, and the bridge that they pull.
#[must_use]
pub fn lone() -> Written<Lone> {
    let words = &[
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
            "How well the string and the bridge reach each other.",
        ),
        (
            "strike",
            "Your press: the speed of the hammer at the sample when it is thrown, in metres a second.",
        ),
        ("v", "How fast each partial moves when the sample begins."),
        (
            "hit",
            "How far each partial is out, after the bridge pulled it back.",
        ),
        ("turn", "How fast each partial moves after its turn."),
        ("s", "How far each partial is out after its turn."),
        ("bridged", "The pull of all partials on the bridge."),
        (
            "out",
            "That pull, made loud enough for a loudspeaker. This is what you hear.",
        ),
    ];
    let hammer = hammer();
    let given = (("cos", "sin", "touch", "bridge", FELT), "strike");
    let heard = ("out", "bridged", "string", BLOW, "v", "hit", "turn", "s");
    Written::<Lone>::new("string", words, (given, heard), |p, (numbers, strike)| {
        let (cos, sin, touch, bridge, felt) = numbers;
        p.feedback(
            (delay(0.0), delay(0.0), delay(0.0_f32)),
            |(v, s, bridged)| {
                named! { p;
                    let v = v;
                    let hit = s - (bridge * bridged).each();
                    let turn = v * cos - hit * sin;
                    let s = v * sin + hit * cos;
                    let string = (touch * turn).sum().wide();
                }
                let blow = p.call(&hammer, (felt, strike, string));
                let (push, ..) = blow;
                let next = turn + touch * push.narrow().each();
                named! { p; let bridged = bridge * s.sum(); }
                (
                    (next, s, bridged),
                    (bridged * LOUD, bridged, string, blow, v, hit, turn, s),
                )
            },
        )
    })
}

/// The numbers of the first string of `key` when no damper lies on it.
#[must_use]
pub fn numbers(key: Key, rate: Rate) -> Numbers {
    Unison::alone(key, &mut Bank::<Sound>::new(), f64::from(rate.get())).1
}

/// What goes in at a sample at which no hammer is thrown, or at which one is.
#[must_use]
pub fn given(numbers: Numbers, strike: Option<Speed>) -> Given {
    (numbers, strike.map_or(0.0, |speed| f64::from(speed.get())))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use clocked::Runner;
    use diagram::{Diagram, written};
    use wasmi::{Engine, Linker, Module, Store};

    use super::*;

    const BLOCK: usize = 128;

    /// The samples of the compiled circuit for these inputs.
    fn compiled(inputs: impl ExactSizeIterator<Item = Given>) -> Vec<u32> {
        let written_string = lone();
        let compiled = written_string.circuit.compile();
        let [clock] = &compiled.clocks[..] else {
            panic!("one clock")
        };
        let engine = Engine::default();
        let module = Module::new(&engine, &compiled.bytes).expect("valid");
        let mut store = Store::new(&engine, ());
        let instance = Linker::new(&engine)
            .instantiate_and_start(&mut store, &module)
            .expect("needs nothing");
        let memory = instance.get_memory(&store, "memory").expect("exported");
        let block = instance
            .get_typed_func::<(i32, i32, i32), ()>(&store, "0")
            .expect("exported");
        memory.grow(&mut store, 2).expect("there is more");
        let whole = |size: usize| i32::try_from(size).expect("a size");
        let input = compiled.state.len();
        let output = (input + BLOCK * clock.inputs.size).next_multiple_of(16);
        let (_, out) = clock.outputs.rows[0];
        let inputs: Vec<Given> = inputs.collect();
        let mut heard = vec![];
        for inputs in inputs.chunks(BLOCK) {
            let records: Vec<u8> = inputs
                .iter()
                .flat_map(|given| written(given, &clock.inputs))
                .collect();
            memory.data_mut(&mut store)[input..][..records.len()].copy_from_slice(&records);
            let ticks = whole(inputs.len());
            block
                .call(&mut store, (whole(input), whole(output), ticks))
                .expect("nothing in it traps");
            let records = memory.data(&store)[output..].chunks(clock.outputs.size);
            heard.extend(records.take(inputs.len()).map(|record| {
                u32::from_le_bytes(record[out..][..4].try_into().expect("four bytes"))
            }));
        }
        heard
    }

    #[test]
    fn the_compiled_string_gives_the_samples_of_the_rust() {
        for (key, rate) in [(57, 48_000), (57, 44_100), (33, 48_000), (81, 48_000)] {
            let key = Key::midi(key).expect("on the keyboard");
            let rate = Rate::new(rate).expect("a rate");
            // A soft stroke, a hard one while that rings, and one while its hammer is still on the string.
            let speed = |t| {
                let speed = match t {
                    200 => 0.5,
                    9_001 => 5.0,
                    9_050 => 2.0,
                    _ => return None,
                };
                Speed::new(speed)
            };
            let second = 1.0 / f64::from(rate.get());
            let mut bank = Bank::<Sound>::new();
            let (mut unison, numbers) = Unison::alone(key, &mut bank, f64::from(rate.get()));
            let (mut runner, mut force) = (Runner::new(Sound), 0.0);
            let rust: Vec<u32> = (0..48_000)
                .map(|t| {
                    if let Some(speed) = speed(t) {
                        unison.strike(speed);
                    }
                    force = unison.step(runner.tick(), &mut bank, force, second);
                    unison.looked(&mut bank);
                    (LOUD * force).to_bits()
                })
                .collect();
            let heard = compiled((0..48_000).map(|t| given(numbers, speed(t))));
            let apart = rust
                .iter()
                .zip(&heard)
                .position(|(rust, heard)| rust != heard);
            assert_eq!(apart, None, "{key:?} at {rate:?}");
        }
    }

    #[test]
    fn each_name_has_its_words() {
        fn look(diagram: &Diagram) {
            // The names that go in, and the first word of each line that is an equation.
            let (head, equations) = diagram.text.split_once('\n').expect("equations");
            let (_, inputs) = head.split_once('(').expect("inputs");
            let (inputs, _) = inputs.split_once(')').expect("inputs");
            let names = inputs.split(", ").chain(equations.lines().flat_map(|line| {
                let (names, _) = line.split_once('=').expect("an equation");
                names.trim().trim_matches(['(', ')']).split(", ")
            }));
            let bare = |name: &str| {
                name.split(['[', ':'])
                    .next()
                    .unwrap_or(name)
                    .trim()
                    .to_owned()
            };
            let names: BTreeSet<String> = names.map(bare).collect();
            let words = diagram.words.iter().map(|(name, _)| (*name).to_owned());
            assert_eq!(names, words.collect(), "{}", diagram.name);
            for call in &diagram.calls {
                look(&call.diagram);
            }
        }
        look(&lone().diagram);
    }
}
