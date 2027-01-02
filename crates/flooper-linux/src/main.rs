//! flooper: record a loop of the microphone or of the strings and add to it, with the mouse or from the keys.
//!
//! The space bar presses the disc, `s` stops, `u` and `c` press the button at the left and the one in the corner, and the
//! arrows to the left and to the right choose what is played; escape quits. The strings are played from MIDI keyboards.

use std::process::ExitCode;
use std::sync::Arc;

use flooper::log::Run;
use flooper_linux::panel::Microphone;
use flooper_linux::sides::Sides;
use flooper_linux::still::Typst;
use flooper_linux::wire::{Wired, wired};
use flooper_linux::{device, window};

fn main() -> ExitCode {
    let typst = match Typst::of_desktop() {
        Ok(typst) => typst,
        Err(error) => {
            eprintln!("flooper: {error}");
            return ExitCode::FAILURE;
        }
    };
    let Wired {
        sound,
        panel,
        typesetter,
        mic,
        hands,
        beat,
    } = wired(typst);
    let sides = Arc::new(Sides::new(sound, mic, beat));
    let streams = match device::open(&sides) {
        Ok(streams) => streams,
        Err(error) => {
            eprintln!("flooper: {error}");
            return ExitCode::FAILURE;
        }
    };
    let microphone = match &streams.input {
        Ok(_) => Microphone::There,
        Err(error) => {
            eprintln!("flooper: {error}");
            Microphone::Missing
        }
    };
    let runs = window::run(panel, typesetter, microphone, hands, Arc::clone(&sides));
    drop(streams);
    let deadlines = &sides.deadlines;
    println!(
        "{} blocks, {} missed their deadline, the longest took {:?}",
        deadlines.blocks(),
        deadlines.missed(),
        deadlines.worst()
    );
    match runs {
        Ok(runs) => {
            for Run { presses, .. } in &runs {
                println!("{} decisions in the log", presses.len());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("flooper: {error}");
            ExitCode::FAILURE
        }
    }
}
