//! The writer: the one thread that owns the log and the blobs. It appends what the audio thread decided, hashes each
//! loop it sealed and names it in the log, and gives the tape back as a spare.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use clocked::{Machine, Queue, Read, Runner, Tick, Write};

use flooper::blob::Blobs;
use flooper::clocks::Control;
use flooper::log::{Decision, Entry, Log};
use flooper::sound::{SPARES, TOLD, Told, tape};

pub struct Writer {
    log: Log,
    blobs: Blobs,
    told: Read<Control, Queue<Told, TOLD>>,
    spares: Write<Control, Queue<Box<[f32]>, SPARES>>,
    /// The spare tapes the audio thread has not been given yet.
    owed: usize,
}

impl Writer {
    #[must_use]
    pub fn new(
        told: Read<Control, Queue<Told, TOLD>>,
        spares: Write<Control, Queue<Box<[f32]>, SPARES>>,
    ) -> Self {
        Self {
            log: Log::default(),
            blobs: Blobs::default(),
            told,
            spares,
            owed: SPARES,
        }
    }

    /// Runs the writer on a thread of its own, one tick about every millisecond, until [`Running::stop`].
    #[must_use]
    pub fn spawn(mut self) -> Running {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            let mut control = Runner::new(Control);
            while !stopped.load(Ordering::Acquire) {
                control.step(&mut self, ());
                thread::sleep(Duration::from_millis(1));
            }
            // One more tick, for what was sent before the stop.
            control.step(&mut self, ());
            self
        });
        Running { stop, thread }
    }

    #[must_use]
    pub fn log(&self) -> &Log {
        &self.log
    }

    #[must_use]
    pub fn blobs(&self) -> &Blobs {
        &self.blobs
    }
}

/// Each tick gives the audio thread the spare tapes it is owed, then takes everything it has sent, in order.
impl Machine for Writer {
    type Clock = Control;
    type In<'t> = ();
    type Out = ();
    fn step(&mut self, t: Tick<Control>, (): ()) {
        while self.owed > 0
            && let Some(room) = self.spares.reserve(t)
        {
            room.put(tape());
            self.owed -= 1;
        }
        while let Some(told) = self.told.pop(t) {
            match told {
                Told::Decided(entry) => self.log.record(entry),
                Told::Sealed(seal) => {
                    let audio = self.blobs.put(&seal.tape[..seal.len.get()]);
                    self.log.record(Entry {
                        at: seal.at,
                        decision: Decision::Length {
                            len: seal.len,
                            audio,
                        },
                    });
                    // The spares are as many as the queue holds, so one comes back to a queue with room.
                    drop(self.spares.push(t, seal.tape));
                }
            }
        }
    }
}

/// A writer on its thread.
pub struct Running {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Writer>,
}

impl Running {
    /// Stops the thread and takes the writer back, with everything the audio thread sent it before.
    #[must_use]
    pub fn stop(self) -> Writer {
        self.stop.store(true, Ordering::Release);
        self.thread
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }
}
