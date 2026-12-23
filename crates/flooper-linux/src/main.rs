//! flooper: record, overdub and play a loop of four seconds, from the keys or the mouse.
//!
//! r record, s stop, o overdub, p play; the up and down arrows set the gain; escape quits.

use std::process::ExitCode;

use flooper::clocks::{Card, Device};
use flooper::log::Decision;
use flooper_linux::wire::{Wired, wired};
use flooper_linux::{device, window};

fn main() -> ExitCode {
    let Wired {
        sound,
        writer,
        panel,
        typesetter,
        mic,
    } = wired::<Card<Device>>();
    let running = writer.spawn();
    let streams = match device::open(sound, Card::new(), mic) {
        Ok(streams) => streams,
        Err(error) => {
            eprintln!("flooper: {error}");
            drop(running.stop());
            return ExitCode::FAILURE;
        }
    };
    let deadlines = streams.deadlines.clone();
    let shown = window::run(panel, typesetter, deadlines.clone());
    drop(streams);
    let writer = running.stop();
    println!(
        "{} blocks, {} missed their deadline, the longest took {:?}",
        deadlines.blocks(),
        deadlines.missed(),
        deadlines.worst()
    );
    println!("{} decisions in the log", writer.log().entries().len());
    for entry in writer.log().entries() {
        if let Decision::Length { len, audio } = entry.decision {
            println!(
                "sample {}: a loop of {len} samples, blob {audio:?}",
                entry.at.0
            );
        }
    }
    match shown {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("flooper: {error}");
            ExitCode::FAILURE
        }
    }
}
