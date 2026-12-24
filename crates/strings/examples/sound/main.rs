//! Whether it sounds as it should: partials, decays, brightness, dampers, strings that nobody struck, neighbour keys and
//! clicks, measured from the samples that come out, beside published values. It prints them and draws the charts of
//! `docs/strings.md`.
//!
//! `cargo run --release -p strings --example sound docs/strings`

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

mod chart;

use std::f64::consts::PI;
use std::path::Path;

use chart::{Axis, COLOURS, Mark, Scale, Series, chart};
use strings::{Bend, Event, Finger, Hammer, Key, Performance, Player, Rate, Share, Speed};

const RATE: f64 = 48_000.0;

fn at(second: f64) -> usize {
    (second * RATE) as usize
}

fn finger() -> Finger {
    Finger::new(0).expect("a finger")
}

fn down(number: u8, speed: f32) -> Event {
    let hammer = Speed::new(speed).map_or(Hammer::Stays, Hammer::Flies);
    Event::Down {
        key: Key::midi(number).expect("a key"),
        finger: finger(),
        hammer,
    }
}

fn up(number: u8) -> Event {
    Event::Up {
        key: Key::midi(number).expect("a key"),
        finger: finger(),
        slowness: Share::NONE,
    }
}

/// What both ears hear, added.
fn play(seconds: f64, events: &[(usize, Event)]) -> Vec<f64> {
    let rate = Rate::new(RATE as u32).expect("a rate");
    let mut out = vec![[0.0; 2]; at(seconds)];
    Player::new(rate, &Performance::new(events.to_vec())).block(&mut out);
    out.iter()
        .map(|[left, right]| f64::from(left + right) / 2.0)
        .collect()
}

fn note(number: u8, speed: f32, seconds: f64) -> Vec<f64> {
    play(seconds, &[(0, down(number, speed))])
}

/// How much of a sine of `hertz` is in the sound, as its amplitude, through a window that falls to nothing at both ends.
fn amount(sound: &[f64], hertz: f64) -> f64 {
    let (turn, long) = (2.0 * PI * hertz / RATE, sound.len() as f64);
    let (mut re, mut im) = (0.0, 0.0);
    for (n, x) in sound.iter().enumerate() {
        let n = n as f64;
        let window = 1.0 - (2.0 * PI * n / long).cos();
        let (sin, cos) = (turn * n).sin_cos();
        re += x * window * cos;
        im += x * window * sin;
    }
    2.0 * re.hypot(im) / long
}

fn decibels(part: f64) -> f64 {
    20.0 * part.log10()
}

/// The top of the peak nearest to `hertz`, looked for as far as `reach` on either side.
fn peak(sound: &[f64], hertz: f64, reach: f64) -> f64 {
    let (mut best, mut reach) = (hertz, reach);
    while reach > 0.002 {
        let tries = (-8..=8).map(|n| best + reach * f64::from(n) / 8.0);
        best = tries
            .map(|hertz| (hertz, amount(sound, hertz)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("some tries")
            .0;
        reach /= 4.0;
    }
    best
}

/// The partials as they are found: each one is looked for where the two before it point.
fn partials(sound: &[f64], first: f64, most: usize) -> Vec<f64> {
    let first = peak(sound, first, first * 0.03);
    let mut found = vec![first];
    while found.len() < most {
        let before = found.len().checked_sub(2).map_or(0.0, |n| found[n]);
        let next = 2.0 * found[found.len() - 1] - before;
        if next > 9_500.0 {
            break;
        }
        // The peak is a few hertz wide, so the first look is that fine.
        let near = (-20..=20)
            .map(|n| next + f64::from(n) * first * 0.01)
            .map(|hertz| (hertz, amount(sound, hertz)));
        let near = near
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("some tries")
            .0;
        found.push(peak(sound, near, first * 0.01));
    }
    found
}

/// The seconds in which a line through the levels falls by 60 dB.
fn falls(levels: &[[f64; 2]]) -> f64 {
    let long = levels.len() as f64;
    let mean = |i: usize| levels.iter().map(|level| level[i]).sum::<f64>() / long;
    let (t, l) = (mean(0), mean(1));
    let slope = levels.iter().map(|[x, y]| (x - t) * (y - l)).sum::<f64>()
        / levels.iter().map(|[x, _]| (x - t).powi(2)).sum::<f64>();
    -60.0 / slope
}

fn equal_tempered(number: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(number) - 69.0) / 12.0)
}

/// Bensa, Bilbao, Kronland-Martinet and Smith 2003, Table I: the length, the speed and the stiffness of C2, C4 and C7.
const BENSA: [(u8, &str, f64, f64, f64); 3] = [
    (36, "C2", 1.23, 160.9, 0.58),
    (60, "C4", 0.63, 329.6, 1.25),
    (96, "C7", 0.10, 418.6, 1.24),
];

fn stretched() -> String {
    println!(
        "partials: how far the last one found is above a whole multiple, in cents, and what was published"
    );
    let mut series = Vec::new();
    for ((number, name, length, speed, stiff), colour) in BENSA.into_iter().zip(COLOURS) {
        let sound = note(number, 5.0, 1.5);
        let found = partials(&sound[at(0.05)..], equal_tempered(number), 40);
        let published = (stiff * PI / (speed * length)).powi(2);
        let above = |n: f64, times: f64| 1200.0 * (times / n).log2();
        let of = |n: f64| {
            above(
                n,
                n * ((1.0 + published * n * n) / (1.0 + published)).sqrt(),
            )
        };
        let here: Vec<_> = (1_u32..)
            .zip(&found)
            .map(|(n, hertz)| [f64::from(n), above(f64::from(n), hertz / found[0])])
            .collect();
        let [n, cents] = here[here.len() - 1];
        println!(
            "  {name}: partial {n} is {cents:.1} above, and {:.1} as published",
            of(n)
        );
        let there = here.iter().map(|&[n, _]| [n, of(n)]).collect();
        series.push(Series {
            name: format!("{name}, here"),
            colour,
            mark: Mark::Dots,
            points: here,
        });
        series.push(Series {
            name: "Bensa 2003".into(),
            colour,
            mark: Mark::Dashes,
            points: there,
        });
    }
    let x = Axis {
        name: "partial",
        scale: Scale::Even,
        ticks: &[0.0, 10.0, 20.0, 30.0, 40.0],
    };
    let y = Axis {
        name: "above a whole multiple, in cents",
        scale: Scale::Even,
        ticks: &[0.0, 100.0, 200.0, 300.0],
    };
    chart("How far the partials are stretched", &x, &y, &series)
}

/// Martin 1947, as Burred draws it: the seconds of the first and of the second slope, for 60 dB.
const FIRST: [[f64; 2]; 7] = [
    [50.0, 14.0],
    [95.0, 7.5],
    [190.0, 5.0],
    [370.0, 3.3],
    [750.0, 5.2],
    [1500.0, 2.4],
    [2900.0, 0.9],
];
const SECOND: [[f64; 2]; 5] = [
    [50.0, 28.0],
    [95.0, 22.0],
    [190.0, 16.0],
    [370.0, 11.0],
    [750.0, 5.0],
];

fn slopes() -> String {
    println!("decays: the seconds for 60 dB of the first partial, at first and later");
    let (mut firsts, mut seconds) = (Vec::new(), Vec::new());
    for number in (30..=96).step_by(6) {
        let sound = note(number, 2.0, 18.0);
        let hertz = peak(
            &sound[..at(1.0)],
            equal_tempered(number),
            equal_tempered(number) * 0.03,
        );
        let levels: Vec<_> = sound
            .windows(at(0.15))
            .step_by(at(0.05))
            .enumerate()
            .map(|(n, part)| [n as f64 * 0.05, decibels(amount(part, hertz))])
            .collect();
        let top = levels[0][1];
        let until = |down: f64| {
            levels
                .iter()
                .position(|level| level[1] < top - down)
                .unwrap_or(levels.len())
        };
        let (first, second) = (
            falls(&levels[..until(12.0)]),
            falls(&levels[until(30.0)..until(70.0)]),
        );
        println!("  key {number}, {hertz:.0} Hz: {first:.1} s, then {second:.1} s");
        firsts.push([hertz, first]);
        seconds.push([hertz, second]);
    }
    let x = Axis {
        name: "first partial, in hertz",
        scale: Scale::Parts,
        ticks: &[40.0, 100.0, 200.0, 400.0, 1000.0, 2000.0, 4000.0],
    };
    let y = Axis {
        name: "seconds for 60 dB",
        scale: Scale::Parts,
        ticks: &[0.3, 1.0, 3.0, 10.0, 30.0, 50.0],
    };
    let series = [
        ("at first, here", Mark::Dots, 0, firsts),
        ("at first, Martin 1947", Mark::Dashes, 0, FIRST.to_vec()),
        ("later, here", Mark::Dots, 1, seconds),
        ("later, Martin 1947", Mark::Dashes, 1, SECOND.to_vec()),
    ];
    let series = series.map(|(name, mark, colour, points)| Series {
        name: name.into(),
        colour: COLOURS[colour],
        mark,
        points,
    });
    chart("A note falls fast and then slowly", &x, &y, &series)
}

fn brightness() -> String {
    println!("brightness of C4: the mean height of what sounds, in hertz");
    let found = partials(&note(60, 5.0, 1.0), equal_tempered(60), 24);
    let series = [(0.5, 3), (1.0, 2), (2.0, 1), (5.0, 0)].map(|(speed, colour)| {
        let sound = note(60, speed, 1.0);
        let sizes: Vec<_> = found.iter().map(|&hertz| amount(&sound, hertz)).collect();
        let mean = found
            .iter()
            .zip(&sizes)
            .map(|(f, a)| f * a * a)
            .sum::<f64>()
            / sizes.iter().map(|a| a * a).sum::<f64>();
        println!(
            "  a hammer of {speed} m/s: {mean:.0}, and {:.0} dB for all",
            decibels(sizes.iter().map(|a| a * a).sum::<f64>().sqrt())
        );
        let points = (1_u32..)
            .zip(&sizes)
            .map(|(n, a)| [f64::from(n), decibels(a / sizes[0])])
            .collect();
        Series {
            name: format!("{speed} m/s"),
            colour: COLOURS[colour],
            mark: Mark::Line,
            points,
        }
    });
    let x = Axis {
        name: "partial of C4",
        scale: Scale::Even,
        ticks: &[0.0, 4.0, 8.0, 12.0, 16.0, 20.0, 24.0],
    };
    let y = Axis {
        name: "against the first partial, in dB",
        scale: Scale::Even,
        ticks: &[-120.0, -100.0, -80.0, -60.0, -40.0, -20.0, 0.0],
    };
    chart(
        "A harder strike is brighter, not only louder",
        &x,
        &y,
        &series,
    )
}

fn size(sound: &[f64]) -> f64 {
    (sound.iter().map(|x| x * x).sum::<f64>() / sound.len() as f64).sqrt()
}

fn dampers() {
    println!("dampers: how long the sound takes to fall by 40 dB after the finger leaves");
    for number in [24, 36, 48, 60, 72, 84] {
        let sound = play(4.0, &[(0, down(number, 2.0)), (at(1.0), up(number))]);
        let before = size(&sound[at(0.9)..at(1.0)]);
        let parts = sound[at(1.0)..]
            .chunks(at(0.02))
            .position(|part| size(part) < before * 0.01)
            .expect("it falls");
        println!("  key {number}: {:.2} s", parts as f64 * 0.02);
    }
}

fn answers() {
    println!(
        "C3 is held and was not struck; C4 is struck and left. Half a second later, the partials of C3 are, in dB:"
    );
    let page = |hold: bool| {
        [
            (0, down(48, 0.0)),
            (at(0.1), down(60, 5.0)),
            (at(0.4), up(60)),
        ][usize::from(!hold)..]
            .to_vec()
    };
    let c3 = partials(&note(48, 5.0, 1.5), equal_tempered(48), 8);
    for (words, hold) in [("held", true), ("not held", false)] {
        let sound = play(2.0, &page(hold));
        let levels: Vec<_> = c3
            .iter()
            .map(|&hertz| format!("{:.0}", decibels(amount(&sound[at(0.9)..], hertz))))
            .collect();
        println!("  {words}: {}", levels.join(" "));
    }
}

fn neighbours() -> String {
    let levels: Vec<_> = (21..=108)
        .map(|number| [f64::from(number), decibels(size(&note(number, 2.0, 0.5)))])
        .collect();
    let steps: Vec<_> = levels
        .windows(2)
        .map(|two| (two[1][1] - two[0][1]).abs())
        .collect();
    let mean = steps.iter().sum::<f64>() / steps.len() as f64;
    let most = steps.iter().fold(0.0_f64, |most, &step| most.max(step));
    println!("neighbour keys at 2 m/s differ by {mean:.1} dB in the mean and {most:.1} dB at most");
    let x = Axis {
        name: "key, as MIDI counts them",
        scale: Scale::Even,
        ticks: &[20.0, 40.0, 60.0, 80.0, 100.0, 110.0],
    };
    let y = Axis {
        name: "of the first half second, in dB of full scale",
        scale: Scale::Even,
        ticks: &[-80.0, -70.0, -60.0, -50.0, -40.0, -30.0],
    };
    let series = [Series {
        name: "a hammer of 2 m/s".into(),
        colour: COLOURS[0],
        mark: Mark::Dots,
        points: levels,
    }];
    chart("How loud each key is", &x, &y, &series)
}

/// The greatest eighth difference, in dB of what a full-scale sine at half the rate has: what is above ten kilohertz, where
/// A3 has no partial, and next to nothing of what is below.
fn edge(sound: &[f64]) -> f64 {
    let mut rest = sound.to_vec();
    for _ in 0..8 {
        rest = rest.windows(2).map(|two| two[1] - two[0]).collect();
    }
    decibels(rest.iter().fold(0.0_f64, |most, x| most.max(x.abs())) / 256.0)
}

fn clicks() {
    println!(
        "clicks, a second after a strike of A3 at 2 m/s: the highest sounds in 0.4 s, in dB of full scale"
    );
    let bend = |by| Event::Bend {
        finger: finger(),
        by: Bend::semitones(by).expect("a bend"),
    };
    let press = |by| Event::Press {
        finger: finger(),
        depth: Share::new(by).expect("a share"),
    };
    let steps = |event: &dyn Fn(f32) -> Event| {
        (0_u8..40)
            .map(|n| (at(1.0 + f64::from(n) * 0.01), event(f32::from(n) / 40.0)))
            .collect()
    };
    let hands: [(&str, Vec<(usize, Event)>); 5] = [
        ("nothing", Vec::new()),
        (
            "a bend of two semitones, in 40 steps",
            steps(&|part| bend(2.0 * part)),
        ),
        (
            "a bend of two semitones at once",
            vec![(at(1.0), bend(2.0))],
        ),
        ("the finger leaves", vec![(at(1.0), up(57))]),
        ("the finger presses deeper, in 40 steps", steps(&press)),
    ];
    for (words, hand) in hands {
        let sound = play(1.4, &[vec![(0, down(57, 2.0))], hand].concat());
        println!("  {words}: {:.0}", edge(&sound[at(1.0)..]));
    }
}

/// How much is where no partial is: a string whose partials end far below half the rate and that bends up over it.
fn folded() {
    let bend = Event::Bend {
        finger: finger(),
        by: Bend::semitones(24.0).expect("a bend"),
    };
    let sound = play(1.5, &[(0, bend), (0, down(84, 5.0))]);
    let found = partials(&sound[at(0.05)..], 4.0 * equal_tempered(84), 2);
    let first = amount(&sound[at(0.05)..], found[0]);
    let below = (1..100)
        .map(|n| amount(&sound[at(0.05)..], found[0] * f64::from(n) * 0.009))
        .fold(0.0, f64::max);
    println!(
        "C6 bent up by two octaves: the greatest sound below its first partial is {:.0} dB under it",
        decibels(first / below)
    );
}

fn main() {
    let to = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "docs/strings".into());
    let to = Path::new(&to);
    std::fs::create_dir_all(to).expect("the directory is there");
    let draw =
        |name: &str, svg: String| std::fs::write(to.join(name), svg).expect("the chart is written");
    draw("partials.svg", stretched());
    draw("decays.svg", slopes());
    draw("brightness.svg", brightness());
    draw("levels.svg", neighbours());
    dampers();
    answers();
    clicks();
    folded();
}
