//! Plays the strings from the MIDI keyboards of this machine, until the line is ended with Enter.
//!
//! `cargo run --release -p flooper-linux --example strings`

use std::error::Error;
use std::time::Instant;

use clocked::{Runner, latest, queue};
use flooper::keyboard::Played;
use flooper::log::Sample;
use flooper_linux::clocks::{Card, RATE};
use flooper_linux::device::{MOST, speaker};
use flooper_linux::keyboards::{Beat, Ends, listen};
use strings::{Rate, Strings};

fn main() -> Result<(), Box<dyn Error>> {
    let (sent, taken) = queue();
    let start = Beat {
        next: Sample(0),
        moment: Instant::now(),
    };
    let (mut told, beat) = latest(start);
    let rate = Rate::new(RATE.hertz()).ok_or("the strings do not play at the card's rate")?;
    let (mut strings, mut audio) = (Played::new(Strings::new(rate), taken), Runner::new(Card));
    let mut made = 0;
    listen(Ends { sent, beat })?;
    let speaker = speaker(move |out| {
        made += out.len() as u64;
        let beat = Beat {
            next: Sample(made),
            moment: Instant::now(),
        };
        told.put(audio.tick(), beat);
        audio.run(&mut strings, &[(); MOST][..out.len()], out);
    })?;
    println!("play; Enter ends it");
    std::io::stdin().read_line(&mut String::new())?;
    let deadlines = &speaker.deadlines;
    println!(
        "{} blocks, {} missed their deadline, the longest took {:?}",
        deadlines.blocks(),
        deadlines.missed(),
        deadlines.worst()
    );
    Ok(())
}
