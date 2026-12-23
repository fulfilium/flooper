//! What a person sees: one word that says what is, the button that says what a press does, and "Stop".

use components::{Back, Body, Disclosure, Go, button, label, page as frame};
use flooper::log::{Phase, Press, Rate};
use viewtree::kit::para;
use viewtree::{Node, view};

use crate::app::{Lack, Model, Msg, Sounding, Stage, Trouble};

const PRIVATE: &str = "No sound leaves this device.";

type Page = Node<Msg>;

pub fn page(model: &Model) -> Page {
    match &model.stage {
        Stage::Ready => told(
            "Ready",
            "Record what you play. It comes round again, and you add more on top. Your browser asks for the microphone first.",
            "Record",
        ),
        Stage::Asked => frame(
            "Waiting",
            Back::Nowhere,
            parts(vec![
                label("Your browser asks for the microphone. Say yes, and it records at once."),
                para("private", PRIVATE),
            ]),
        ),
        Stage::Without(Lack::Refused) => told(
            "No microphone",
            "The browser does not let this page use the microphone. Allow it beside the page’s address, then press Record.",
            "Record",
        ),
        Stage::Without(Lack::Missing) => told(
            "No microphone",
            "No microphone answers. Plug one in, or close the program that uses it, then press Record.",
            "Record",
        ),
        Stage::Sounding(sounding) => looping(model, sounding),
        Stage::Broken => frame(
            "The sound broke",
            Back::Nowhere,
            label("Nothing plays, and the loop is gone. Open this page again to start anew."),
        ),
    }
}

/// A page before the sound, with one sentence and one thing to do.
fn told(title: &str, words: &str, act: &str) -> Page {
    let body = parts(vec![label(words), para("private", PRIVATE)]);
    frame(
        title,
        Back::Nowhere,
        Body::Acting(body, act.into(), Go::Act(Msg::Begin)),
    )
}

fn parts(parts: Vec<Page>) -> Page {
    view! { Div "parts" [parts] }
}

/// What a phase is called, what the button does next, and in which words.
struct Words {
    is: &'static str,
    then: &'static str,
    act: &'static str,
    press: Press,
}

fn words(phase: Phase) -> Words {
    let (is, then, act, press) = match phase {
        Phase::Empty => ("Ready", "Record what you play.", "Record", Press::Record),
        Phase::Recording { .. } => (
            "Recording",
            "Press at the end, and it comes round.",
            "Play it",
            Press::Play,
        ),
        Phase::Playing { .. } => (
            "Playing",
            "What you play now is not kept.",
            "Add to it",
            Press::Overdub,
        ),
        Phase::Overdubbing { .. } => (
            "Adding",
            "What you play now is kept in the loop.",
            "Stop adding",
            Press::Play,
        ),
        Phase::Stopped { .. } => ("Stopped", "The loop waits.", "Play it", Press::Play),
    };
    Words {
        is,
        then,
        act,
        press,
    }
}

fn act(words: &str, press: Press) -> Page {
    button(words, Go::Act(Msg::Press(press)))
}

fn looping(model: &Model, sounding: &Sounding) -> Page {
    let phase = sounding.phase();
    let Words {
        is,
        then,
        act: next,
        press,
    } = words(phase);
    let trouble = match sounding.trouble {
        Trouble::Nothing => None,
        Trouble::HeldUp => Some(
            "The sound is held up, and this press was not taken. Wait until it plays, then press again.",
        ),
        Trouble::Behind => Some(
            "The sound fell behind, and a piece of what you played is missing. Record it again.",
        ),
    };
    let stop = match phase {
        Phase::Empty | Phase::Stopped { .. } => None,
        Phase::Recording { .. } | Phase::Playing { .. } | Phase::Overdubbing { .. } => {
            Some(act("Stop", Press::Stop))
        }
    };
    let more = Disclosure::new("More", model.more, "more")
        .drawn("", Msg::More, || measured(sounding, phase));
    let body = parts(vec![
        label(then),
        view! { Div "stop" [stop] },
        view! { Div "trouble" [trouble.map(|words| para("said", words))] },
        more,
    ]);
    frame(
        is,
        Back::Nowhere,
        Body::Acting(body, next.into(), Go::Act(Msg::Press(press))),
    )
}

/// What the audio thread said at the last press, and the way to another loop.
fn measured(sounding: &Sounding, phase: Phase) -> Vec<Page> {
    let rate = sounding.session.rate();
    let reading = sounding.told.reading;
    let anew = match phase {
        Phase::Stopped { .. } => Some(act("Record a new loop", Press::Record)),
        Phase::Empty
        | Phase::Recording { .. }
        | Phase::Playing { .. }
        | Phase::Overdubbing { .. } => None,
    };
    let missed = match sounding.told.missed {
        Some(missed) => format!("Times the sound was not ready: {missed}"),
        None => "This browser does not say how often the sound was not ready.".to_owned(),
    };
    let lines = [
        phase
            .len()
            .map(|len| format!("The loop: {}", seconds(rate, len.get() as u64))),
        Some(format!(
            "From the last press to its sound: {}",
            seconds(rate, reading.late)
        )),
        Some(missed),
        Some(format!(
            "What the microphone left out: {}",
            seconds(rate, reading.lost.silent)
        )),
        Some(format!("Samples in a second: {}", rate.hertz())),
    ];
    let lines = lines.into_iter().flatten();
    lines
        .map(|line| para("measure", line.as_str()))
        .chain(anew)
        .collect()
}

fn seconds(rate: Rate, samples: u64) -> String {
    format!("{:.3} s", rate.lasts(samples) / 1e3)
}
