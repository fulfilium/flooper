//! What a browser is compared with, written into a directory: a microphone, decisions that come late, what a keyboard says, and the samples
//! that the stepped driver makes of them. `scripts/scene.sh` calls it.
//!
//! `microphone.wav` is the same noise for the browser's false microphone, `microphone.f32` and `out.f32` are samples as
//! little-endian floats, and `messages.json` holds what the page tells the audio thread: the samples before which something arrives, and the bytes of each
//! order, or `told` as the bytes of what a keyboard says.
//!
//! `hard.json` has the hard performance of the strings, which `web/e2e/strings.test.ts` measures in the looper.
//!
//! `cargo run -p flooper --example stepped <directory>`

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::num::NonZeroU32;
use std::path::PathBuf;

use clocked::Crosses;
use flooper::keyboard::{Keyboards, Plugged, Told};
use flooper::log::{Instrument, Late, Log, Opened, Press, Rate, Sample, Session, Wall};
use flooper::sound::Order;
use flooper::stepped::{Sent, play};
use strings::{Bend, Event, Finger, Hammer, Rate as Strung, hard};

const RATE: u32 = 48_000;

/// The samples of a browser's block, before which its messages arrive.
const BLOCK: usize = 128;

const MICROPHONE: Instrument = Instrument::Microphone;
const STRINGS: Instrument = Instrument::Strings;

/// How late the device is: most of what comes late for the output is early for the tape.
fn late() -> Late {
    Late::clamped(1_850)
}

/// Each press, the sample it was made at, what the person plays from there on, and how much later it arrives: from at once to most of a
/// second.
const PRESSES: [(usize, Press, Instrument, usize); 14] = [
    (20_011, Press::Record, MICROPHONE, 0),
    (97_350, Press::Play, STRINGS, 1_900),
    (150_001, Press::Overdub, STRINGS, 2_100),
    (270_777, Press::Play, MICROPHONE, 40_000),
    (330_000, Press::Overdub, MICROPHONE, 700),
    (333_000, Press::Play, MICROPHONE, 6_000),
    (345_000, Press::Undo, MICROPHONE, 3_000),
    (365_000, Press::PutBack, MICROPHONE, 900),
    (400_003, Press::Stop, MICROPHONE, 1_800),
    (430_000, Press::Play, STRINGS, 1_800),
    (520_500, Press::Record, STRINGS, 47_000),
    (600_123, Press::Overdub, MICROPHONE, 1_500),
    (700_000, Press::Play, STRINGS, 1_500),
    (780_000, Press::Undo, STRINGS, 1_500),
];

/// When a keyboard says what: a chord with the pedal down that is bent and bowed, and later short notes.
const PLAYED: [(usize, &[u8]); 9] = [
    (90_000, &[0xB0, 64, 127]),
    (160_000, &[0x91, 48, 100, 0x92, 55, 90, 0x93, 64, 80]),
    (200_000, &[0xE1, 0, 72, 0xD2, 90, 0xB3, 74, 20]),
    (240_000, &[0x81, 48, 64, 0x82, 55, 64, 0x83, 64, 64]),
    (300_000, &[0xB0, 64, 0]),
    (530_000, &[0x91, 60, 110]),
    (560_000, &[0x81, 60, 64, 0x92, 67, 70]),
    (650_000, &[0x82, 67, 64]),
    (800_000, &[0x91, 36, 120]),
];

/// Sixteen-bit noise, so that the file of the false microphone holds it exactly.
fn noise(n: u32) -> i16 {
    let mixed = n.wrapping_add(1).wrapping_mul(0x9e37_79b1).rotate_left(15);
    let [low, high, ..] = mixed.wrapping_mul(0x85eb_ca77).to_be_bytes();
    i16::from_le_bytes([low, high])
}

/// The noise as strokes, five to a second, some louder than others: it never repeats, and it looks like something played.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn struck(n: u32) -> i16 {
    let (stroke, since) = (n / 9_600, (n % 9_600) as f32 / 9_600.0);
    let loud = [0.8, 0.2, 0.45, 0.12, 0.6][stroke as usize % 5];
    (f32::from(noise(n)) * (loud * (1.0 - since).powi(3) + 0.01) / 2.0) as i16
}

/// The hard performance of the strings, as an MPE keyboard says it: the block before which each part of it arrives, and its bytes.
// Each number is in the range of a byte of MIDI before it is one.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn hard() -> Vec<(usize, [u8; 3])> {
    let channel = |finger: Finger| finger.index() as u8 + 1;
    let seven = |part: f32| (127.0 * part) as u8;
    let bend = |by: Bend, range: f32| {
        let steps = 8_192 + (8_191.0 * by.get() / range) as i32;
        [(steps & 127) as u8, (steps >> 7) as u8]
    };
    let says = |event: Event| match event {
        Event::Down {
            key,
            finger,
            hammer,
        } => {
            let velocity = match hammer {
                Hammer::Stays => 1,
                Hammer::Flies(speed) => (52.0 + 25.0 * speed.get().log2()) as u8,
            };
            [0x90 + channel(finger), key.number(), velocity]
        }
        Event::Up { key, finger, .. } => [0x80 + channel(finger), key.number(), 64],
        Event::LetGo(finger) => [0xB0 + channel(finger), 123, 0],
        Event::Bend { finger, by } => {
            let [low, high] = bend(by, 48.0);
            [0xE0 + channel(finger), low, high]
        }
        Event::BendAll(by) => {
            let [low, high] = bend(by, 2.0);
            [0xE0, low, high]
        }
        // The last byte of a pressure begins nothing.
        Event::Press { finger, depth } => [0xD0 + channel(finger), seven(depth.get()), 0],
        Event::Slide { finger, to } => [
            0xB0 + channel(finger),
            74,
            seven(f32::midpoint(to.get(), 1.0)),
        ],
        Event::Pedal(share) => [0xB0, 64, seven(share.get())],
    };
    let performance = hard::performance(Strung::new(RATE).expect("a rate"));
    let events = performance.events().iter();
    events
        .map(|&(at, event)| (at.div_ceil(BLOCK), says(event)))
        .collect()
}

/// `samples` as a WAV file of one channel.
// Twenty seconds are far below 2^32 bytes.
#[allow(clippy::cast_possible_truncation)]
fn wav(samples: &[i16]) -> Vec<u8> {
    let bytes = 2 * samples.len() as u32;
    let words = |words: [u32; 2]| words.map(u32::to_le_bytes).concat();
    let head = [
        b"RIFF".to_vec(),
        (36 + bytes).to_le_bytes().to_vec(),
        b"WAVEfmt ".to_vec(),
        // The length of this part, then: plain numbers, one channel.
        words([16, 1 | 1 << 16]),
        words([RATE, 2 * RATE]),
        // Two bytes a frame, sixteen bits a sample.
        (2_u32 | 16 << 16).to_le_bytes().to_vec(),
        b"data".to_vec(),
        bytes.to_le_bytes().to_vec(),
    ];
    let samples = samples.iter().flat_map(|x| x.to_le_bytes());
    head.concat().into_iter().chain(samples).collect()
}

fn floats(samples: &[f32]) -> Vec<u8> {
    samples.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn bytes<T: Crosses>(message: &T) -> Vec<u8> {
    let mut bytes = vec![0; T::LEN];
    message.depart(&mut bytes);
    bytes
}

fn main() -> io::Result<()> {
    let Some(directory) = std::env::args_os().nth(1).map(PathBuf::from) else {
        return Err(io::Error::other("usage: stepped <directory>"));
    };
    let noise: Vec<i16> = (0..20 * RATE).map(struck).collect();
    let microphone: Vec<f32> = noise.iter().map(|&x| f32::from(x) / 32_768.0).collect();

    let rate = Rate(NonZeroU32::new(RATE).unwrap());
    let began = Wall(0);
    let mut session = Session::open(Log::default(), Opened { rate, began }, late());
    let mut keyboards = Keyboards::default();
    assert_eq!(keyboards.plug((), "a keyboard"), Plugged::Plays);
    let told: Vec<(usize, Told)> = PLAYED
        .into_iter()
        .flat_map(|(at, bytes)| {
            let arrives = at.next_multiple_of(BLOCK);
            let told: Vec<Told> = keyboards.read(&(), bytes).collect();
            told.into_iter().map(move |told| (arrives, told))
        })
        .collect();
    let sent: Vec<Sent> = PRESSES
        .into_iter()
        .filter_map(|(at, press, plays, late)| {
            let arrives = (at + late).next_multiple_of(BLOCK);
            session.choose(plays);
            let pressed = session.press(Sample(at as u64), press)?;
            Some(Sent { arrives, pressed })
        })
        .collect();
    // The stepped driver cuts its blocks elsewhere than a browser does.
    let strung = Strung::new(RATE).expect("a rate");
    let (out, _) = play(strung, &microphone, &told, &sent, &[256, 37, 1_000]);

    // The stepped driver hears the keyboards from the first sample on.
    let plays = bytes(&Order::Plays(STRINGS));
    let mut messages = BTreeMap::from([(0, vec![format!("{plays:?}")])]);
    for sent in &sent {
        let order = bytes(&Order::Decided(sent.pressed));
        let arrives = messages.entry(sent.arrives).or_default();
        arrives.push(format!("{order:?}"));
    }
    for (arrives, told) in &told {
        let told = format!(r#"{{"told":{:?}}}"#, bytes(told));
        messages.entry(*arrives).or_default().push(told);
    }
    let hard: Vec<String> = hard()
        .into_iter()
        .flat_map(|(block, bytes)| {
            let told: Vec<Told> = keyboards.read(&(), &bytes).collect();
            told.into_iter().map(move |told| (block, told))
        })
        .map(|(block, told)| format!("[{block},{:?}]", bytes(&told)))
        .collect();
    fs::write(directory.join("hard.json"), format!("[{}]", hard.join(",")))?;
    let messages: Vec<String> = messages
        .into_iter()
        .map(|(arrives, all)| format!(r#"{{"arrives":{arrives},"messages":[{}]}}"#, all.join(",")))
        .collect();
    fs::write(directory.join("microphone.wav"), wav(&noise))?;
    fs::write(directory.join("microphone.f32"), floats(&microphone))?;
    fs::write(directory.join("out.f32"), floats(&out))?;
    fs::write(
        directory.join("messages.json"),
        format!("[{}]", messages.join(",")),
    )
}
