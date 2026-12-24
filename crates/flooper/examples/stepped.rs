//! What a browser is compared with, written into a directory: a microphone, decisions that come late, and the samples
//! that the stepped driver makes of them. `scripts/scene.sh` calls it.
//!
//! `microphone.wav` is the same noise for the browser's false microphone, `microphone.f32` and `out.f32` are samples as
//! little-endian floats, and `decisions.json` holds each decision's bytes and the sample before which it arrives.
//!
//! `cargo run -p flooper --example stepped <directory>`

use std::fs;
use std::io;
use std::num::NonZeroU32;
use std::path::PathBuf;

use clocked::Crosses;
use flooper::log::{Late, Log, Opened, Press, Rate, Sample, Session, Wall};
use flooper::sound::Order;
use flooper::stepped::{Sent, play};

const RATE: u32 = 48_000;

/// The samples of a browser's block, before which its messages arrive.
const BLOCK: usize = 128;

/// How late the device is: most of what comes late for the output is early for the tape.
fn late() -> Late {
    Late::clamped(1_850)
}

/// Each press, the sample it was made at, and how much later it arrives: from at once to most of a second.
const PRESSES: [(usize, Press, usize); 13] = [
    (20_011, Press::Record, 0),
    (97_350, Press::Play, 1_900),
    (150_001, Press::Overdub, 2_100),
    (270_777, Press::Play, 40_000),
    (330_000, Press::Overdub, 700),
    (333_000, Press::Play, 6_000),
    (345_000, Press::Undo, 3_000),
    (365_000, Press::PutBack, 900),
    (400_003, Press::Stop, 1_800),
    (430_000, Press::Play, 1_800),
    (520_500, Press::Record, 47_000),
    (600_123, Press::Overdub, 1_500),
    (700_000, Press::Play, 1_500),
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

fn main() -> io::Result<()> {
    let Some(directory) = std::env::args_os().nth(1).map(PathBuf::from) else {
        return Err(io::Error::other("usage: stepped <directory>"));
    };
    let noise: Vec<i16> = (0..20 * RATE).map(struck).collect();
    let microphone: Vec<f32> = noise.iter().map(|&x| f32::from(x) / 32_768.0).collect();

    let rate = Rate(NonZeroU32::new(RATE).unwrap());
    let began = Wall(0);
    let mut session = Session::open(Log::default(), Opened { rate, began }, late());
    let sent: Vec<Sent> = PRESSES
        .into_iter()
        .filter_map(|(at, press, late)| {
            let arrives = (at + late).next_multiple_of(BLOCK);
            let pressed = session.press(Sample(at as u64), press)?;
            Some(Sent { arrives, pressed })
        })
        .collect();
    // The stepped driver cuts its blocks elsewhere than a browser does.
    let (out, _) = play(&microphone, &sent, &[256, 37, 1_000]);

    let decisions: Vec<String> = sent
        .iter()
        .map(|sent| {
            let mut bytes = vec![0; Order::LEN];
            Order::Decided(sent.pressed).depart(&mut bytes);
            format!(r#"{{"arrives":{},"bytes":{bytes:?}}}"#, sent.arrives)
        })
        .collect();
    fs::write(directory.join("microphone.wav"), wav(&noise))?;
    fs::write(directory.join("microphone.f32"), floats(&microphone))?;
    fs::write(directory.join("out.f32"), floats(&out))?;
    fs::write(
        directory.join("decisions.json"),
        format!("[{}]", decisions.join(",")),
    )
}
