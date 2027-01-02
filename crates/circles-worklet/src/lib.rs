//! Many circles as the module of a browser's audio thread, which `web/circles/worklet.js` calls. The script calls [`open`]
//! first. It writes what the page says into [`message`] and calls [`arrive`] for a press, or [`hear`] for what the hands do,
//! for which there is [`room`]. For a block it writes the microphone into [`samples`] and calls [`block`], and it reads the
//! sound from the same place. [`level`] then says how loud what was played is, which the page draws.

use std::cell::RefCell;

use circles::Sample;
use circles::player::Player;
use circles::set::Pressed;
use circles::start::Start;
use circles::tape::{SHARE, Tape};
use clocked::{Crosses, Pipe, Queue, Runner, Write, queue};
use flooper::keyboard::{Played, Sent, Told, WAITING};
use flooper::log::{Instrument, Sample as At};
use flooper::loud::{Loud, VOLUME};
use flooper::stepped::{Beside, Stepped};
use flooper::tape::float;
use strings::{Rate, Strings};

/// The samples that a browser asks for at a time.
const BLOCK: usize = 128;
#[allow(clippy::cast_possible_wrap)]
const LENGTH: Sample = BLOCK as Sample;

const RATE: Rate = Rate::new(48_000).unwrap();

/// Room for each message.
const MESSAGE: usize = Pressed::LEN;
const _: () = assert!(Told::LEN <= MESSAGE);

/// What the person plays.
#[derive(Clone, Copy)]
enum Plays {
    Strings,
    /// What comes in was played to what was heard so many samples before.
    Microphone {
        late: Sample,
    },
}

struct Module {
    player: Player,
    tape: Tape,
    plays: Plays,
    strings: Pipe<Played<Stepped>, Loud<Stepped>>,
    audio: Runner<Stepped>,
    beside: Runner<Beside>,
    told: Write<Beside, Queue<Sent, WAITING>>,
    samples: [f32; BLOCK],
    message: [u8; MESSAGE],
    /// The share of the tape that the page is told next.
    share: Sample,
}

impl Module {
    fn new(start: Start) -> Module {
        let (circles, band) = start.made();
        let (told, sent) = queue();
        Module {
            tape: Tape::new(band, circles.room),
            player: Player::new(circles),
            plays: Plays::Strings,
            strings: Pipe(
                Played::new(Strings::new(RATE), sent),
                Loud::new(RATE, VOLUME),
            ),
            audio: Runner::new(Stepped),
            beside: Runner::new(Beside),
            told,
            samples: [0.0; BLOCK],
            message: [0; MESSAGE],
            share: 0,
        }
    }

    fn arrive(&mut self, at: Sample) -> bool {
        let pressed = Pressed::arrive(&self.message);
        pressed
            .map(|pressed| self.player.press(pressed, at))
            .is_some()
    }

    fn hear(&mut self) -> bool {
        // It acts at once: its sample has gone.
        Told::arrive(&self.message[..Told::LEN]).is_some_and(|told| {
            let sent = Sent { at: At(0), told };
            self.told.push(self.beside.tick(), sent).is_ok()
        })
    }

    fn block(&mut self, at: Sample) {
        let until = at + LENGTH;
        let Module { player, tape, .. } = self;
        tape.reach(until, |keep| player.needs(keep));
        let instrument = match self.plays {
            Plays::Strings => Instrument::Strings,
            Plays::Microphone { late } => {
                for (n, &x) in (at - late..).zip(&self.samples) {
                    self.tape.add(n, x);
                }
                Instrument::Microphone
            }
        };
        let mut strings = [[0.0; 2]; BLOCK];
        self.audio
            .run(&mut self.strings, &[instrument; BLOCK], &mut strings);
        // The page sounds from one place.
        let strings = strings.map(|[left, right]| f32::midpoint(left, right));
        for (n, x) in (at..).zip(strings) {
            self.tape.add(n, x);
        }
        let mut circles = [0; BLOCK];
        self.player.block(at, &self.tape, &mut circles);
        for ((out, circles), strings) in self.samples.iter_mut().zip(circles).zip(strings) {
            *out = (float(circles) + strings).tanh();
        }
    }

    /// The next share of the tape on which nothing more comes before sample `now`, and how loud it is.
    fn told(&mut self, now: Sample) -> Option<f32> {
        let late = match self.plays {
            Plays::Strings => 0,
            Plays::Microphone { late } => late,
        };
        let since = self.share * SHARE;
        (since + SHARE <= now - late).then(|| {
            self.share += 1;
            self.tape.loud(since)
        })
    }
}

thread_local! {
    static MODULE: RefCell<Option<Module>> = const { RefCell::new(None) };
}

/// The module, which the script opened before anything else.
fn module<T>(then: impl FnOnce(&mut Module) -> T) -> T {
    MODULE.with_borrow_mut(|module| then(module.as_mut().expect("the script opened the module")))
}

/// Begins with the start of this number, and answers whether there is one.
#[unsafe(no_mangle)]
pub extern "C" fn open(start: usize) -> bool {
    let made = Start::ALL.get(start).copied().map(Module::new);
    MODULE.with_borrow_mut(|module| {
        *module = made;
        module.is_some()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn samples() -> *const f32 {
    module(|module| module.samples.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn message() -> *const u8 {
    module(|module| module.message.as_ptr())
}

/// Takes the press in the message before sample `at`, and answers whether it was one.
#[unsafe(no_mangle)]
pub extern "C" fn arrive(at: i64) -> bool {
    module(|module| module.arrive(at))
}

/// Whether there is room for one thing more that the hands do.
#[unsafe(no_mangle)]
pub extern "C" fn room() -> bool {
    module(|module| module.told.reserve(module.beside.tick()).is_some())
}

/// Takes what the hands do from the message, and answers whether it was that and there was room.
#[unsafe(no_mangle)]
pub extern "C" fn hear() -> bool {
    module(Module::hear)
}

/// How long what the hands do is.
#[unsafe(no_mangle)]
pub extern "C" fn told_length() -> usize {
    Told::LEN
}

/// From now on the person plays the strings.
#[unsafe(no_mangle)]
pub extern "C" fn strings() {
    module(|module| module.plays = Plays::Strings);
}

/// From now on the person plays into the microphone, which is so many samples late.
#[unsafe(no_mangle)]
pub extern "C" fn microphone(late: i64) {
    module(|module| module.plays = Plays::Microphone { late });
}

/// Makes the samples from `at` on.
#[unsafe(no_mangle)]
pub extern "C" fn block(at: i64) {
    module(|module| module.block(at));
}

/// How loud the next share of what was played is, where nothing more comes on it before sample `now`; less than nothing where
/// there is none yet.
#[unsafe(no_mangle)]
pub extern "C" fn level(now: i64) -> f32 {
    module(|module| module.told(now).unwrap_or(-1.0))
}
