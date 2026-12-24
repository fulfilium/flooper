//! Plays the strings from the MIDI keyboards of this machine, until the line is ended with Enter.
//!
//! `cargo run --release -p flooper-linux --example strings`

use std::error::Error;
use std::time::Instant;

use clocked::{Pipe, Runner, latest, queue};
use flooper::keyboard::Played;
use flooper::log::Sample;
use flooper::loud::{Loud, VOLUME};
use flooper_linux::clocks::{Card, RATE};
use flooper_linux::device::{MOST, speaker};
use flooper_linux::keyboards::{Beat, Ends, listen};
use strings::{Rate, Strings};

fn main() -> Result<(), Box<dyn Error>> {
    let (sent, taken) = queue();
    let (mut told, beat) = latest(Beat::start());
    let rate = Rate::new(RATE.hertz()).ok_or("the strings do not play at the card's rate")?;
    let strings = Played::new(Strings::new(rate), taken);
    let mut strings = Pipe(strings, Loud::new(RATE, VOLUME));
    let mut audio = Runner::new(Card);
    let mut made = 0;
    listen(Ends { sent, beat })?;
    let speaker = speaker(move |out| {
        made += out.len() as u64;
        let beat = Beat {
            moment: Instant::now(),
            next: Sample(made),
            long: u32::try_from(out.len()).expect("a block of the card"),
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
