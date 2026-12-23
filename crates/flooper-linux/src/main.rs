//! flooper: record a loop and add to it, from the keys or the mouse.
//!
//! r record, s stop, o overdub, p play; escape quits.

use std::process::ExitCode;

use flooper::log::{Phase, Run};
use flooper_linux::wire::{Wired, wired};
use flooper_linux::{device, window};

fn main() -> ExitCode {
    let Wired {
        sound,
        panel,
        typesetter,
        mic,
    } = wired();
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
