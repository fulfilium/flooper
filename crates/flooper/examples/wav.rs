//! Writes four files to listen to: single notes over the range, a slow chord with the pedal, what fingers do, and the hard
//! performance, as loud as the looper plays them.
//!
//! `cargo run --release -p flooper --example wav target/strings`

use std::fs;
use std::path::Path;

use clocked::{Clock, Runner};
use flooper::log;
use flooper::loud::{Loud, VOLUME};
use strings::{
    Bend, Event, Finger, Hammer, Key, Page, Performance, Place, Player, Rate, Share, Speed, hard,
};

const RATE: u32 = 48_000;

/// The clock of a file.
struct File;
impl Clock for File {}

/// At a speed of 0 no hammer flies.
fn note(page: &mut Page, second: f64, number: u8, finger: usize, speed: f32, long: f64) {
    let key = Key::midi(number).expect("a key");
    let hammer = Speed::new(speed).map_or(Hammer::Stays, Hammer::Flies);
    page.note(second, key, Finger::ALL[finger], hammer, long);
}

fn share(part: f32) -> Share {
    Share::new(part.clamp(0.0, 1.0)).expect("a share")
}

/// Every C and F sharp, soft, middling and loud.
fn notes(rate: Rate) -> (Performance, usize) {
    let mut page = Page::new(rate);
    let mut at = 0.0;
    for number in (24..=108).step_by(6) {
        for speed in [0.4, 1.5, 5.0] {
            note(&mut page, at, number, 0, speed, 1.6);
            at += 2.0;
        }
    }
    (page.performance(), 92)
}

/// One chord from the bottom up, slowly, and what rings of it.
fn chord(rate: Rate) -> (Performance, usize) {
    let mut page = Page::new(rate);
    page.at(0.0, Event::Pedal(share(1.0)));
    for (n, number) in (0_u8..).zip([26, 38, 45, 54, 57, 62, 66, 73, 81]) {
        note(
            &mut page,
            0.2 + 0.7 * f64::from(n),
            number,
            usize::from(n),
            0.9 + 0.1 * f32::from(n),
            0.5,
        );
    }
    page.at(18.0, Event::Pedal(share(0.0)));
    (page.performance(), 20)
}

/// What a key says after it is struck: a bend up and back, a shaken note, a bow by pressing deeper, a bow that slides, and a
/// key that is pressed too slowly to strike and then answers a loud note.
fn fingers(rate: Rate) -> (Performance, usize) {
    let mut page = Page::new(rate);
    let steps = |from: f64, long: f64| {
        (0_u8..200).map(move |n| (from + long * f64::from(n) / 200.0, f32::from(n) / 200.0))
    };
    note(&mut page, 0.0, 57, 1, 2.0, 3.5);
    for (at, part) in steps(0.5, 2.0) {
        let up = 2.0 * (1.0 - (2.0 * part - 1.0).abs());
        page.at(
            at,
            Event::Bend {
                finger: Finger::ALL[1],
                by: Bend::semitones(up).expect("a bend"),
            },
        );
    }
    note(&mut page, 4.0, 64, 2, 2.0, 3.5);
    for (at, part) in steps(4.5, 2.5) {
        let shaken = 0.4 * part * (part * 80.0).sin();
        page.at(
            at,
            Event::Bend {
                finger: Finger::ALL[2],
                by: Bend::semitones(shaken).expect("a bend"),
            },
        );
    }
    note(&mut page, 8.0, 50, 3, 1.0, 5.0);
    for (at, part) in steps(8.8, 4.0) {
        let deep = 1.0 - (2.0 * part - 1.0).abs();
        page.at(
            at,
            Event::Press {
                finger: Finger::ALL[3],
                depth: share(deep),
            },
        );
    }
    note(&mut page, 14.0, 45, 4, 0.0, 6.0);
    for (at, part) in steps(14.1, 5.5) {
        page.at(
            at,
            Event::Press {
                finger: Finger::ALL[4],
                depth: share(6.0 * part.min(1.0 - part)),
            },
        );
        let to = Place::new(1.5 * part - 0.6).expect("a place");
        page.at(
            at,
            Event::Slide {
                finger: Finger::ALL[4],
                to,
            },
        );
    }
    note(&mut page, 21.0, 48, 5, 0.0, 5.0);
    note(&mut page, 22.0, 60, 6, 5.0, 0.3);
    (page.performance(), 27)
}

fn write(path: &Path, (performance, seconds): &(Performance, usize)) {
    let rate = Rate::new(RATE).expect("a rate");
    let mut strings = vec![[0.0; 2]; seconds * RATE as usize];
    Player::new(rate, performance).block(&mut strings);
    let mut sound = strings.clone();
    let hertz = log::Rate(RATE.try_into().expect("a rate"));
    Runner::new(File).run(&mut Loud::new(hertz, VOLUME), &strings, &mut sound);
    let data: Vec<u8> = sound
        .iter()
        .flatten()
        .flat_map(|x| x.to_le_bytes())
        .collect();
    let size = u32::try_from(data.len()).expect("a file under four gigabytes");
    let mut file = Vec::with_capacity(data.len() + 44);
    file.extend(b"RIFF");
    file.extend((size + 36).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    // 32-bit floats, two channels.
    file.extend([3_u8, 0, 2, 0]);
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 8).to_le_bytes());
    file.extend([8_u8, 0, 32, 0]);
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    file.extend(data);
    fs::write(path, file).expect("the file is written");
    let peak = |sound: &[[f32; 2]]| {
        sound
            .iter()
            .flatten()
            .fold(0.0_f32, |most, x| most.max(x.abs()))
    };
    println!(
        "{}: {seconds} s, the greatest sample is {:.3}, and {:.3} at the strings",
        path.display(),
        peak(&sound),
        peak(&strings)
    );
}

fn main() {
    let to = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/strings".into());
    let to = Path::new(&to);
    fs::create_dir_all(to).expect("the directory is there");
    let rate = Rate::new(RATE).expect("a rate");
    write(&to.join("notes.wav"), &notes(rate));
    write(&to.join("chord.wav"), &chord(rate));
    write(&to.join("fingers.wav"), &fingers(rate));
    write(
        &to.join("hard.wav"),
        &(hard::performance(rate), hard::SECONDS),
    );
}
