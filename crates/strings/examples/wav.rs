//! Writes four files to listen to: single notes over the range, a slow chord with the pedal, what fingers do, and the hard
//! performance.
//!
//! `cargo run --release -p strings --example wav target/strings`

use std::fs;
use std::path::Path;

use strings::{
    Bend, Event, Finger, Hammer, Key, Performance, Place, Player, Rate, Share, Speed, Touch, hard,
};

const RATE: u32 = 48_000;

/// Events by the second.
#[derive(Default)]
struct Page(Vec<(f32, Event)>);

impl Page {
    fn note(&mut self, second: f32, number: u8, finger: u8, speed: f32, long: f32) {
        let hammer = Speed::new(speed).map_or(Hammer::Stays, Hammer::Flies);
        self.0.push((
            second,
            Event::Down {
                key: key(number),
                finger: by(finger),
                hammer,
            },
        ));
        self.0.push((
            second + long,
            Event::Up {
                key: key(number),
                finger: by(finger),
                slowness: Share::NONE,
            },
        ));
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn performance(mut self) -> Performance {
        self.0.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.0
            .into_iter()
            .map(|(second, event)| ((second * RATE as f32) as usize, event))
            .collect()
    }
}

fn key(number: u8) -> Key {
    Key::midi(number).expect("a key")
}

fn by(finger: u8) -> Finger {
    Finger::new(finger).expect("a finger")
}

fn share(part: f32) -> Share {
    Share::new(part.clamp(0.0, 1.0)).expect("a share")
}

/// Every C and F sharp, soft, middling and loud.
fn notes() -> (Performance, usize) {
    let mut page = Page::default();
    let mut at = 0.0;
    for number in (24..=108).step_by(6) {
        for speed in [0.4, 1.5, 5.0] {
            page.note(at, number, 0, speed, 1.6);
            at += 2.0;
        }
    }
    (page.performance(), 92)
}

/// One chord from the bottom up, slowly, and what rings of it.
fn chord() -> (Performance, usize) {
    let mut page = Page::default();
    page.0.push((0.0, Event::Pedal(share(1.0))));
    for (n, number) in (0_u8..).zip([26, 38, 45, 54, 57, 62, 66, 73, 81]) {
        page.note(
            0.2 + 0.7 * f32::from(n),
            number,
            n,
            0.9 + 0.1 * f32::from(n),
            0.5,
        );
    }
    page.0.push((18.0, Event::Pedal(share(0.0))));
    (page.performance(), 20)
}

/// What a key says after it is struck: a bend up and back, a shaken note, a bow by pressing deeper, a bow that slides, and a
/// key that is pressed too slowly to strike and then answers a loud note.
fn fingers() -> (Performance, usize) {
    let mut page = Page::default();
    let steps = |from: f32, long: f32| {
        (0_u8..200).map(move |n| (from + long * f32::from(n) / 200.0, f32::from(n) / 200.0))
    };
    page.note(0.0, 57, 1, 2.0, 3.5);
    for (at, part) in steps(0.5, 2.0) {
        let up = 2.0 * (1.0 - (2.0 * part - 1.0).abs());
        page.0.push((
            at,
            Event::Bend {
                finger: by(1),
                by: Bend::semitones(up).expect("a bend"),
            },
        ));
    }
    page.note(4.0, 64, 2, 2.0, 3.5);
    for (at, part) in steps(4.5, 2.5) {
        let shaken = 0.4 * part * (part * 80.0).sin();
        page.0.push((
            at,
            Event::Bend {
                finger: by(2),
                by: Bend::semitones(shaken).expect("a bend"),
            },
        ));
    }
    page.note(8.0, 50, 3, 1.0, 5.0);
    for (at, part) in steps(8.8, 4.0) {
        let deep = 1.0 - (2.0 * part - 1.0).abs();
        page.0.push((
            at,
            Event::Press {
                finger: by(3),
                depth: share(deep),
            },
        ));
    }
    page.note(14.0, 45, 4, 0.0, 6.0);
    for (at, part) in steps(14.1, 5.5) {
        page.0.push((
            at,
            Event::Press {
                finger: by(4),
                depth: share(6.0 * part.min(1.0 - part)),
            },
        ));
        let to = Touch::At(Place::new(0.06 + 0.4 * part).expect("a place"));
        page.0.push((at, Event::Slide { finger: by(4), to }));
    }
    page.note(21.0, 48, 5, 0.0, 5.0);
    page.note(22.0, 60, 6, 5.0, 0.3);
    (page.performance(), 27)
}

fn write(path: &Path, (performance, seconds): &(Performance, usize)) {
    let rate = Rate::new(RATE).expect("a rate");
    let mut sound = vec![[0.0; 2]; seconds * RATE as usize];
    Player::new(rate, performance).block(&mut sound);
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
    let peak = sound
        .iter()
        .flatten()
        .fold(0.0_f32, |most, x| most.max(x.abs()));
    println!(
        "{}: {seconds} s, the greatest sample is {peak:.3}",
        path.display()
    );
}

fn main() {
    let to = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/strings".into());
    let to = Path::new(&to);
    fs::create_dir_all(to).expect("the directory is there");
    write(&to.join("notes.wav"), &notes());
    write(&to.join("chord.wav"), &chord());
    write(&to.join("fingers.wav"), &fingers());
    let rate = Rate::new(RATE).expect("a rate");
    write(
        &to.join("hard.wav"),
        &(hard::performance(rate), hard::SECONDS),
    );
}
