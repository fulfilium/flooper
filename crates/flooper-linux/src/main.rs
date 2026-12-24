//! flooper: record a loop and add to it, with the mouse or from the keys.
//!
//! The space bar presses the disc, `s` stops, `u` and `c` press the button at the left and the one in the corner; escape
//! quits.

use std::process::ExitCode;

use flooper::log::{Phase, Run};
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
    } = wired(typst);
    let streams = match device::open(sound, mic) {
        Ok(streams) => streams,
        Err(error) => {
            eprintln!("flooper: {error}");
            return ExitCode::FAILURE;
        }
    };
    let deadlines = streams.deadlines.clone();
    let runs = window::run(panel, typesetter, deadlines.clone());
    drop(streams);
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
            println!("the loop: {:?}", Phase::of(&runs));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("flooper: {error}");
            ExitCode::FAILURE
        }
    }
}
