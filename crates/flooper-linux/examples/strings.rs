//! Plays the strings from the MIDI keyboards of this machine, until the line is ended with Enter.
//!
//! `cargo run --release -p flooper-linux --example strings`

use std::error::Error;
use std::time::Instant;

use clocked::{Pipe, Runner, latest, queue};
use flooper::keyboard::Played;
use flooper::log::{Instrument, Sample};
use flooper::loud::{Loud, VOLUME};
use flooper_linux::clocks::{Card, STRUNG};
use flooper_linux::device::{MOST, speaker};
use flooper_linux::keyboards::{Beat, Ends, listen};
use strings::Strings;

fn main() -> Result<(), Box<dyn Error>> {
    let (sent, taken) = queue();
    let (mut told, beat) = latest(Beat::start());
    let strings = Played::new(Strings::new(STRUNG), taken);
    let mut strings = Pipe(strings, Loud::new(STRUNG, VOLUME));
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
        audio.run(&mut strings, &[Instrument::Strings; MOST][..out.len()], out);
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
