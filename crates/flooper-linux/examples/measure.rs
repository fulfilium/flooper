//! A minute of play with no sound card, its blocks paced as a card paces them, and the window's side on a thread of its
//! own: keys pressed at times unrelated to the blocks, and frames painted at 60 Hz. Prints how many blocks missed their
//! deadline, how long a press takes to reach the first block that sounds it, and how many allocations the audio blocks
//! made.
//!
//! `cargo run --release -p flooper-linux --example measure [seconds]`

use std::thread;
use std::time::{Duration, Instant};

use clocked::laws::{self, Counting};
use clocked::{Periodic, Queue, Runner, Write};
use flooper::face::{Face, Spot};
use flooper::keyboard::Keyboards;
use flooper::log::{Instrument, Late, Phase, Sample, Source};
use flooper::sound::{MIC, Sound};
use flooper_linux::canvas::Screen;
use flooper_linux::clocks::{Capture, Card, Deadlines, Frame};
use flooper_linux::keyboards::Midi;
use flooper_linux::panel::{Given, Microphone, Panel, Target, Touch};
use flooper_linux::paper::{Light, Paper};
use flooper_linux::still::{Part, Still, Typesetter, Typst, beside};
use flooper_linux::wire::{Wired, wired};
use scene::{Time, Typeset};

#[global_allocator]
static COUNTING: Counting = Counting;

const BLOCK: usize = 256;

/// The size of the window on a screen with two pixels for a point.
const WIDE: u32 = 780;
const HIGH: u32 = 1_360;

/// The places that are pressed in turn. Each press changes where the loop is.
const SCRIPT: [Spot; 7] = [
    Spot::Disc,
    Spot::Stop,
    Spot::Disc,
    Spot::Disc,
    Spot::Disc,
    Spot::Stop,
    Spot::Corner,
];

/// Seconds between presses, which is no multiple of a block or a frame.
const GAP: f64 = 0.7137;

fn at(start: Instant, seconds: f64) -> Instant {
    start + Duration::from_secs_f64(seconds)
}

fn sleep_until(due: Instant) {
    if let Some(wait) = due.checked_duration_since(Instant::now()) {
        thread::sleep(wait);
    }
}

fn tone(n: u64) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let seconds = (n % 480_000) as f32 / 48_000.0;
    (seconds * 440.0 * std::f32::consts::TAU).sin()
}

/// When the run starts and ends.
#[derive(Clone, Copy)]
struct Pace {
    start: Instant,
    end: Instant,
}

/// Frames at 60 Hz and a press every [`GAP`] seconds, each frame painted as the window paints it. Answers when each press was
/// made, and how long each frame took.
fn window_side(
    mut panel: Panel,
    typesetter: Typesetter,
    pace: Pace,
) -> (Vec<Instant>, Vec<Duration>) {
    let mut frames = Runner::new(Frame);
    let typeset = beside(typesetter);
    let mut pixels = vec![0; (WIDE * HIGH) as usize];
    let paper = Paper {
        light: Light::Day,
        wide: WIDE,
    };
    let keyboards = Midi::of(&Keyboards::default());
    let (mut pressed, mut took) = (Vec::new(), Vec::new());
    let (mut next_press, mut frame) = (0_u32, 0_u32);
    sleep_until(pace.start);
    loop {
        let press_due = at(pace.start, 0.5 + GAP * f64::from(next_press));
        let frame_due = at(pace.start, f64::from(frame) / 60.0);
        let (due, touch) = if press_due < frame_due {
            let spot = SCRIPT[usize::try_from(next_press).unwrap_or(0) % SCRIPT.len()];
            (press_due, Some(Touch::Key(Target::Act(spot))))
        } else {
            (frame_due, None)
        };
        if due >= pace.end {
            return (pressed, took);
        }
        sleep_until(due);
        let before = Instant::now();
        let now = Time::from_nanos(
            u64::try_from(before.duration_since(pace.start).as_nanos()).unwrap_or(0),
        );
        let given = Given {
            now,
            touch,
            paper,
            microphone: Microphone::There,
            keyboards,
            missed: 0,
        };
        frames.step(&mut panel, given);
        let _ = typeset.try_send(());
        panel.paint(&mut Screen::new(&mut pixels, WIDE as usize, paper));
        if touch.is_some() {
            pressed.push(before);
            next_press += 1;
        } else {
            took.push(before.elapsed());
            frame += 1;
        }
    }
}

/// The audio blocks, each made when the sound card would ask for it. Prints the blocks that missed, the time they took
/// and the allocations inside them. Answers when each decision's first block begins to sound.
fn audio_side(
    mut sound: Sound<Card>,
    mut mic: Write<Capture, Queue<f32, MIC>>,
    pace: Pace,
) -> Vec<Instant> {
    let deadlines = Deadlines::default();
    let (mut audio, mut capture) = (Runner::new(Card), Runner::new(Capture));
    let mut sounded = Vec::new();
    let mut out = [0.0_f32; BLOCK];
    let samples_a_block = BLOCK as u64;
    #[allow(clippy::cast_precision_loss)]
    let lasts = Duration::from_secs_f64(BLOCK as f64 / f64::from(Card::RATE));
    let (mut block, mut allocations, mut late, mut compute) = (0_u64, 0, 0_u64, Duration::ZERO);
    loop {
        #[allow(clippy::cast_precision_loss)]
        let due = at(
            pace.start,
            (block * samples_a_block) as f64 / f64::from(Card::RATE),
        );
        if due >= pace.end {
            break;
        }
        sleep_until(due);
        for (n, t) in capture.block(BLOCK).into_iter().enumerate() {
            let _ = mic.push(t, tone(block * samples_a_block + n as u64));
        }
        // The phase as it was decided, whatever the clock made of it since.
        let phase = sound.phase(Sample(0));
        let before = Instant::now();
        let ((), made) = laws::allocations(|| {
            deadlines.timed(BLOCK, || audio.run(&mut sound, &[(); BLOCK], &mut out));
        });
        let after = Instant::now();
        if sound.phase(Sample(0)) != phase {
            sounded.push(due);
        }
        allocations += made;
        compute += after - before;
        late += u64::from(after > due + lasts);
        block += 1;
    }
    println!(
        "{block} blocks of {BLOCK} samples: {} took longer to make than the {:.2} ms they last, {late} finished after \
         their deadline; the longest took {:?}",
        deadlines.missed(),
        lasts.as_secs_f64() * 1e3,
        deadlines.worst(),
    );
    #[allow(clippy::cast_precision_loss)]
    let ns_a_sample = compute.as_secs_f64() * 1e9 / (block * samples_a_block) as f64;
    println!("{ns_a_sample:.1} ns a sample, made a block at a time");
    println!("allocations inside the audio blocks: {allocations}");
    sounded
}

/// The time from each press to the first sample of the block that sounds it.
fn delays(pressed: &[Instant], sounded: &[Instant]) {
    let ms: Vec<f64> = pressed
        .iter()
        .zip(sounded)
        .map(|(&pressed, &sounded)| sounded.duration_since(pressed).as_secs_f64() * 1e3)
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    let (min, max) = ms
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), &d| (lo.min(d), hi.max(d)));
    println!(
        "{} presses, {} taken; a press reaches the first block that sounds it in {min:.2} to {max:.2} ms, {mean:.2} ms on \
         average",
        pressed.len(),
        sounded.len(),
    );
}

/// How long the frames took, those without a press.
fn frames(mut took: Vec<Duration>) {
    took.sort_unstable();
    let at = |percent: usize| took[(took.len() - 1) * percent / 100];
    println!(
        "{} frames of {} by {} pixels, drawn and painted: {:.2?} in the middle, {:.2?} for 99 of 100, {:.2?} the longest",
        took.len(),
        WIDE,
        HIGH,
        at(50),
        at(99),
        at(100)
    );
}

/// How long the disc takes to be typeset, for the first of all parts and for one after it.
fn typeset(mut typst: Typst) {
    let mut took = |phase| {
        let face = Face::of(phase, Instrument::Microphone);
        let part = Part::Disc {
            look: face.look,
            sign: face.sign,
            word: face.word,
            words: face.disc.words,
        };
        let paper = Paper {
            light: Light::Day,
            wide: WIDE,
        };
        let before = Instant::now();
        typst.typeset(Still { part, paper });
        before.elapsed()
    };
    let first = took(Phase::REST);
    let (from, source) = (Sample(0), Source::Microphone(Late::NONE));
    let next = took(Phase::Recording { from, source });
    println!(
        "the disc is typeset in {first:.2?} when it is the first part, and in {next:.2?} after another"
    );
}

fn main() {
    let seconds: f64 = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(60.0);
    let Wired {
        sound,
        panel,
        typesetter,
        mic,
        ..
    } = wired::<Card>(Typst::of_desktop().expect("the desktop has a font"));
    typeset(Typst::of_desktop().expect("the desktop has a font"));
    let start = Instant::now() + Duration::from_millis(200);
    let pace = Pace {
        start,
        end: at(start, seconds),
    };
    thread::scope(|scope| {
        let window = scope.spawn(move || window_side(panel, typesetter, pace));
        let sounded = audio_side(sound, mic, pace);
        let (pressed, took) = window.join().expect("the window's thread finishes");
        frames(took);
        delays(&pressed, &sounded);
    });
}
