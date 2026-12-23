//! The roots of the program's clocks, joined by their buffers.

use clocked::{Periodic, Queue, Write, latest, queue};
use scene::{Typesetter, typesetting};

use crate::font::Pixels;
use crate::panel::{PLACES, Panel};
use crate::writer::Writer;
use flooper::clocks::{Capture, Typing};
use flooper::sound::{Ends, MIC, Sound};

/// What each thread takes: the audio clock's looper, the writer, the window's panel and its typesetter, and the end the
/// microphone's callback holds.
pub struct Wired<C: Periodic> {
    pub sound: Sound<C>,
    pub writer: Writer,
    pub panel: Panel,
    pub typesetter: Typesetter<Typing, Pixels, 8>,
    pub mic: Write<Capture, Queue<f32, MIC>>,
}

#[must_use]
pub fn wired<C: Periodic>() -> Wired<C> {
    let (presses_in, presses) = queue();
    let (mic_in, mic) = queue();
    let (spares_in, spares) = queue();
    let (told, told_out) = queue();
    let (shown, shown_out) = latest(flooper::sound::Seen::REST);
    let (typesetter, labels) = typesetting::<Typing, _, _, 8, 16, PLACES>(Pixels);
    Wired {
        sound: Sound::new(Ends {
            presses,
            mic,
            spares,
            told,
            shown,
        }),
        writer: Writer::new(told_out, spares_in),
        panel: Panel::new(presses_in, shown_out, labels),
        typesetter,
        mic: mic_in,
    }
}
