//! A minute of play with no sound card, its blocks paced as a card paces them, and the window's side on a thread of its
//! own: keys pressed at times unrelated to the blocks, and frames painted at 60 Hz. Prints how many blocks missed their
//! deadline, how long a press takes to reach the first block that sounds it, and how many allocations the audio blocks
//! made. Then it makes the blocks of a full tape that plays while a layer is recorded, as fast as it can: of the microphone,
//! and of the strings with all 88 ringing.
//!
//! `cargo run --release -p flooper-linux --example measure [seconds]`

use std::thread;
use std::time::{Duration, Instant};

use clocked::laws::{self, Counting};
use clocked::{Periodic, Queue, Runner, Write};
use flooper::face::{Face, Spot};
use flooper::keyboard::Keyboards;
use flooper::log::{Instrument, Late, Phase, Press, Pressed, Sample, Source, TAPE};
use flooper::sound::{MIC, Order, Sound};
use flooper::stepped::Driver;
use flooper_linux::canvas::Screen;
use flooper_linux::clocks::{Capture, Card, Deadlines, Frame, STRUNG};
use flooper_linux::device::{Microphone, Stands};
use flooper_linux::keyboards::Midi;
use flooper_linux::panel::{Given, Panel, Target, Touch};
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

/// How long the card plays a block.
#[allow(clippy::cast_precision_loss)]
fn lasts() -> Duration {
    Duration::from_secs_f64(BLOCK as f64 / f64::from(Card::RATE))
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
    let keyboards = Midi::of(&[]);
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
            sound: Stands::Open(Microphone::There(Late::NONE)),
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
    let lasts = lasts();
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

/// The blocks of a layer, ten seconds long, that `plays` gives over a loop as long as the tape, and how long each took. All strings are
/// struck as it begins and ring in the pedal. After three seconds the fifteen fingers that still hold a key bend and bow, each a hundred times a second and more, and after
/// eight they and the pedal come up and all dampers fall. With the microphone nobody hears it.
fn layer(plays: Instrument) -> Vec<Duration> {
    const BLOCKS: u16 = 1_875;
    let mut driver = Driver::new(STRUNG, 0);
    let (mic, mut out) = ([0.25; BLOCK], [0.0; BLOCK]);
    let source = match plays {
        Instrument::Microphone => Source::Microphone(Late::NONE),
        Instrument::Strings => Source::Strings,
    };
    let decided = |at, press| {
        let at = Sample(at);
        Order::Decided(Pressed { at, press, source })
    };
    for order in [Order::Plays(plays), decided(0, Press::Record)] {
        driver.send(order).expect("the queue is empty");
    }
    for _ in 0..=TAPE / BLOCK {
        driver.block(&mic, &mut out);
    }
    let now = driver.reading().at.0 + 1;
    driver.send(decided(now, Press::Overdub)).expect("room");

    let mut keyboards = Keyboards::default();
    keyboards.plug((), "a keyboard");
    let mut took = Vec::new();
    for block in 0..BLOCKS {
        let bytes: Vec<u8> = match block {
            0 => [0xB0, 64, 127]
                .into_iter()
                .chain((21..109).flat_map(|note| [0x91 + note % 15, note, 127]))
                .collect(),
            // Fifteen keys stay down, one for each finger, and the pedal holds the other strings.
            10 => (36..109)
                .flat_map(|note| [0x81 + note % 15, note, 64])
                .collect(),
            560..1_500 => {
                let way = u8::try_from(block * 7 % 128).expect("below 128");
                (0..15)
                    .flat_map(|finger| [0xE1 + finger, way, 60 + way % 8, 0xD1 + finger, way])
                    .collect()
            }
            1_500 => (21..36)
                .flat_map(|note| [0x81 + note % 15, note, 64])
                .chain([0xB0, 64, 0])
                .collect(),
            _ => Vec::new(),
        };
        for told in keyboards.read(&(), &bytes) {
            driver.hear(told).expect("room");
        }
        let before = Instant::now();
        driver.block(&mic, &mut out);
        took.push(before.elapsed());
    }
    took
}

/// Prints how long the blocks of a [`layer`] took, in three runs, and with each block at its best of them. What else the machine did is
/// not in all three.
fn layers(plays: Instrument) {
    let runs = [(); 3].map(|()| layer(plays));
    let best: Vec<Duration> = (0..runs[0].len())
        .filter_map(|n| runs.iter().map(|run| run[n]).min())
        .collect();
    println!(
        "a layer of the {} over {} s of loop:",
        plays.name().to_lowercase(),
        TAPE / Card::RATE as usize
    );
    let runs = runs.iter().map(|run| ("one run", run));
    for (name, took) in runs.chain([("each block at its best of the three", &best)]) {
        let mut sorted: Vec<(Duration, usize)> = took.iter().copied().zip(0..).collect();
        sorted.sort_unstable();
        let (worst, block) = sorted[sorted.len() - 1];
        let late = took.iter().filter(|&&took| took > lasts()).count();
        println!(
            "  {name}: {} µs in the middle, {} µs for 999 of 1000, {} µs the longest, which was block {block}; {late} took longer than they last",
            sorted[sorted.len() / 2].0.as_micros(),
            sorted[(sorted.len() - 1) * 999 / 1_000].0.as_micros(),
            worst.as_micros(),
        );
    }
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
    for plays in Instrument::ALL {
        layers(plays);
    }
}
