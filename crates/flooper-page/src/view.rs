//! What a person sees: the loop as a ring around one disc, whose word says what is and whose sign shows what a press does;
//! two places under it; and a corner for what throws a loop away.
//!
//! Every part stands in every state, so nothing moves under a finger. What stands in a part of the class `now` is pressed
//! when the finger comes down (`main.ts`).

use components::{Disclosure, Go, button};
use flooper::log::{Back, Late, Phase, Press, Rate};
use viewtree::Attr::{Data, Role};
use viewtree::kit::para;
use viewtree::{Node, view};

use crate::app::{Browser, Clicks, Lack, Memory, Model, Msg, Sounding, Stage, Trouble};

const PRIVATE: &str = "No sound leaves this device.";

type Page = Node<Msg>;

/// The disc.
struct Disc {
    /// Its look, and that of the ring: what is being kept, and what sounds.
    look: &'static str,
    /// What a press does, as a shape.
    sign: &'static str,
    /// What is.
    word: &'static str,
    /// What a press does, in words; nothing where there is nothing to press.
    press: Option<(&'static str, Msg)>,
}

/// What stands around the disc.
#[derive(Default)]
struct Around {
    corner: Option<Page>,
    stop: Option<Page>,
    trouble: Option<[&'static str; 2]>,
    say: Option<&'static str>,
    fold: Option<Page>,
}

/// When a button acts.
#[derive(Clone, Copy)]
enum Acts {
    /// When the finger comes down.
    Down,
    /// When it leaves. A browser opens a microphone, and lets a page sound, only then.
    Up,
}

pub fn page(model: &Model) -> Page {
    let begin = || Some(("Press to record", Msg::Begin));
    let ready = |sign, word, press| Disc {
        look: "ready",
        sign,
        word,
        press,
    };
    match &model.stage {
        Stage::Ready => {
            let say = "Press, play something, and press again to hear it come round.";
            let foot = "The browser will ask for the microphone, because this page has to hear you. No sound leaves this device.";
            let around = Around {
                say: Some(say),
                ..Around::default()
            };
            drawn(Acts::Up, ready("dot", "Ready", begin()), around, foot)
        }
        Stage::Asked => {
            let say = "The browser asks for the microphone. Recording starts when you allow it.";
            let around = Around {
                say: Some(say),
                ..Around::default()
            };
            drawn(
                Acts::Up,
                ready("microphone", "Waiting", None),
                around,
                PRIVATE,
            )
        }
        Stage::Without(lack) => {
            let trouble = match lack {
                Lack::Refused => [
                    "The browser does not let this page use the microphone.",
                    "Allow it beside the page’s address, then press to record.",
                ],
                Lack::Missing => [
                    "No microphone answers.",
                    "Plug one in, or close the program that uses it, then press to record.",
                ],
            };
            let around = Around {
                trouble: Some(trouble),
                ..Around::default()
            };
            drawn(Acts::Up, ready("dot", "Ready", begin()), around, PRIVATE)
        }
        Stage::Sounding(sounding) => looping(model, sounding),
        Stage::Broken => {
            let around = Around {
                trouble: Some([
                    "The sound broke, and the loop is gone.",
                    "Open this page again to start anew.",
                ]),
                ..Around::default()
            };
            drawn(Acts::Up, ready("none", "Silent", None), around, PRIVATE)
        }
    }
}

fn drawn(acts: Acts, disc: Disc, around: Around, foot: &str) -> Page {
    let Disc {
        look,
        sign,
        word,
        press,
    } = disc;
    let presses = match acts {
        Acts::Down => "presses now",
        Acts::Up => "presses",
    };
    let press = press.map(|(words, msg)| button(words, Go::Act(msg)));
    let trouble = around
        .trouble
        .map(|[what, then]| view! { P [view! { Strong [what] }, then] });
    let say = around.say.map(|words| para("say", words));
    view! { Div "looper" {Role => "main", Data("look") => look} [
        view! { Div "corner" [around.corner] },
        view! { Div "face" [
            view! { Div "ring" },
            view! { Div "disc" [
                view! { Span "sign" {Data("sign") => sign} },
                view! { H1 "word" {Role => "status"} [word] },
                view! { Div {viewtree::Attr::Class => presses} [press] },
            ] },
        ] },
        view! { Div "places" [view! { Div "place" }, view! { Div "place now" [around.stop] }] },
        view! { Div "trouble" {Role => "status"} [trouble] },
        say,
        around.fold,
        para("foot", foot),
    ] }
}

fn act(words: &str, press: Press) -> Page {
    button(words, Go::Act(Msg::Press(press)))
}

fn looping(model: &Model, sounding: &Sounding) -> Page {
    let phase = sounding.phase();
    let (look, sign, word, words, press) = match phase {
        Phase::Empty(_) => ("ready", "dot", "Ready", "Press to record", Press::Record),
        Phase::Recording { .. } => (
            "recording",
            "round",
            "Recording",
            "Press to loop",
            Press::Play,
        ),
        Phase::Playing { .. } => ("playing", "plus", "Playing", "Press to add", Press::Overdub),
        Phase::Overdubbing { .. } => ("adding", "tick", "Adding", "Press to finish", Press::Play),
        Phase::Stopped { .. } => (
            "stopped",
            "triangle",
            "Stopped",
            "Press to play",
            Press::Play,
        ),
    };
    let disc = Disc {
        look,
        sign,
        word,
        press: Some((words, Msg::Press(press))),
    };
    let (corner, stop, say) = match phase {
        Phase::Empty(Back::Nothing) => (None, None, None),
        Phase::Empty(Back::Cleared { .. }) => (
            Some(act("Put it back", Press::PutBack)),
            None,
            Some("The loop is cleared."),
        ),
        Phase::Stopped { .. } => (Some(act("Clear", Press::Clear)), None, None),
        Phase::Recording { .. } | Phase::Playing { .. } | Phase::Overdubbing { .. } => {
            (None, Some(act("Stop", Press::Stop)), None)
        }
    };
    let fold = match phase {
        Phase::Stopped { .. } => Some(
            Disclosure::new("Do layers sound late?", model.late, "late").drawn(
                "",
                Msg::Late,
                || late(sounding),
            ),
        ),
        Phase::Empty(_)
        | Phase::Recording { .. }
        | Phase::Playing { .. }
        | Phase::Overdubbing { .. } => None,
    };
    // Where the browser holds the sound, a press gives it back, and that needs a whole press.
    let acts = match sounding.browser {
        Browser::Holds => Acts::Up,
        Browser::Runs => Acts::Down,
    };
    let around = Around {
        corner,
        stop,
        trouble: said(sounding.trouble),
        say,
        fold,
    };
    drawn(acts, disc, around, PRIVATE)
}

/// What went wrong, and one thing to do.
fn said(trouble: Trouble) -> Option<[&'static str; 2]> {
    match trouble {
        Trouble::Nothing => None,
        Trouble::HeldUp => Some([
            "The sound is held up, and this press was not taken.",
            "Wait until it plays, then press again.",
        ]),
        Trouble::Behind => Some([
            "The sound fell behind, and a piece of what you played is missing.",
            "Record it again.",
        ]),
        Trouble::Gap => Some([
            "This device was too slow for a moment, and the sound had a gap.",
            "Close other apps and pages.",
        ]),
        Trouble::Leaks => Some([
            "The microphone hears the loop.",
            "Put on headphones, or each layer brings the old ones with it.",
        ]),
        Trouble::Held => Some([
            "The sound was stopped while this page was away.",
            "Press to play.",
        ]),
        Trouble::Unplugged => Some([
            "The microphone went away.",
            "Your loop still plays. To record again, plug the microphone in and open this page anew, which clears the loop.",
        ]),
    }
}

/// The measurement of the device, and what the audio thread said at the last press.
fn late(sounding: &Sounding) -> Vec<Page> {
    let rate = sounding.session.rate();
    let clicks = || button("Play five clicks", Go::Act(Msg::Click));
    let (words, again) = match sounding.clicks {
        Clicks::NotPlayed => (
            "Sound takes a moment to go out and come back in. The page can measure it: hold the microphone close to the speaker or the headphones, and turn the sound up.".to_owned(),
            Some(clicks()),
        ),
        Clicks::Playing => ("Listening for five clicks.".to_owned(), None),
        Clicks::Unheard => (
            "The clicks were not heard. Turn the sound up, hold the microphone closer, and try again.".to_owned(),
            Some(clicks()),
        ),
        Clicks::Heard(late, memory) => (
            format!(
                "The clicks came back after {}. Your next layers are set by that{}",
                seconds(rate, late),
                match memory {
                    Memory::Asked => ".",
                    Memory::Keeps => ", and this device remembers it.",
                    Memory::Forgets =>
                        ". Your browser does not keep it, so play the clicks again next time.",
                }
            ),
            Some(clicks()),
        ),
    };
    let reading = sounding.told.reading;
    let missed = match sounding.told.missed {
        Some(missed) => format!("Times the sound was not ready: {missed}"),
        None => "This browser does not say how often the sound was not ready.".to_owned(),
    };
    let lines = [
        sounding
            .phase()
            .len()
            .map(|len| format!("The loop: {}", lasts(rate, len.get() as u64))),
        Some(format!(
            "From the last press to its sound: {}",
            lasts(rate, reading.late)
        )),
        Some(format!(
            "From a sound to the microphone: {}",
            seconds(rate, sounding.session.late())
        )),
        Some(missed),
        Some(format!(
            "What the microphone left out: {}",
            lasts(rate, reading.lost.silent)
        )),
        Some(format!("Samples in a second: {}", rate.hertz())),
    ];
    let lines: Vec<Page> = lines
        .into_iter()
        .flatten()
        .map(|line| para("measure", line.as_str()))
        .collect();
    [para("words", words.as_str())]
        .into_iter()
        .chain(again)
        .chain([view! { Div [lines] }])
        .collect()
}

fn seconds(rate: Rate, late: Late) -> String {
    lasts(rate, u64::from(late.samples()))
}

fn lasts(rate: Rate, samples: u64) -> String {
    format!("{:.3} s", rate.lasts(samples) / 1e3)
}
