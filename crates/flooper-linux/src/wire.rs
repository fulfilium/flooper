//! The roots of the program's clocks, joined by their buffers.

use std::time::{SystemTime, UNIX_EPOCH};

use clocked::{Clock, Queue, Write, latest, queue};
use flooper::log::{Late, Log, Opened, Session, Wall};
use flooper::sound::{Ends, MIC, Reading, Sound};
use scene::typesetting;

use crate::clocks::{Capture, RATE, STRUNG};
use crate::panel::Panel;
use crate::still::{Typesetter, Typst};

/// What each thread takes: the audio clock's looper, the window's panel, which decides, and its typesetter, and the end
/// the microphone's callback holds.
pub struct Wired<C: Clock> {
    pub sound: Sound<C>,
    pub panel: Panel,
    pub typesetter: Typesetter,
    pub mic: Write<Capture, Queue<f32, MIC>>,
}

/// The program's parts, and a run of the log that begins now.
#[must_use]
pub fn wired<C: Clock>(typst: Typst) -> Wired<C> {
    let (presses_in, presses) = queue();
    let (mic_in, mic) = queue();
    // Nobody plays the strings in the window yet, so nothing is told and they rest.
    let (_, told) = queue::<Capture, _, _, _>();
    let (shown, shown_out) = latest(Reading::REST);
    let (typesetter, stills) = typesetting(typst);
    // A clock that stands before 1970 is one that nobody set.
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let session = Session::open(
        Log::default(),
        Opened {
            rate: RATE,
            began: Wall(since.as_secs() * 1_000 + u64::from(since.subsec_millis())),
        },
        // The card does not say, and this program does not measure.
        Late::NONE,
    );
    Wired {
        sound: Sound::new(
            STRUNG,
            Ends {
                presses,
                mic,
                told,
                shown,
            },
        ),
        panel: Panel::new(session, presses_in, shown_out, stills),
        typesetter,
        mic: mic_in,
    }
}
