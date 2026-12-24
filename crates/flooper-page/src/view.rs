//! What a person sees: the loop as a ring around one disc, whose word says what is and whose sign shows what a press does;
//! two places under it, for the last layer and for "Stop"; and a corner for what throws a loop away.
//!
//! Every part stands in every state, so nothing moves under a finger. What stands in a part of the class `now` is pressed
//! when the finger comes down (`main.ts`).

use components::{Disclosure, Go, button};
use flooper::log::{Back, Last, Late, Loop, Phase, Press, Rate};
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
    layer: Option<Page>,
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
        view! { Div "places" [view! { Div "place" [around.layer] }, view! { Div "place now" [around.stop] }] },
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
        Phase::Stopped(_) => (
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
        Phase::Empty(Back::Cleared(_)) => (
            Some(act("Put it back", Press::PutBack)),
            None,
            Some("The loop is cleared."),
        ),
        Phase::Stopped(_) => (Some(act("Clear", Press::Clear)), None, None),
        Phase::Recording { .. } | Phase::Playing { .. } | Phase::Overdubbing { .. } => {
            (None, Some(act("Stop", Press::Stop)), None)
        }
    };
    let looped = match phase {
        Phase::Stopped(looped) | Phase::Playing { looped, .. } => Some(looped),
        Phase::Empty(_) | Phase::Recording { .. } | Phase::Overdubbing { .. } => None,
    };
    let layer = match looped.map(|looped| looped.last) {
        Some(Last::Layer) => Some(act("Undo", Press::Undo)),
        Some(Last::Undone) => Some(act("Put it back", Press::PutBack)),
        Some(Last::First) | None => None,
    };
    let fold = |looped, clicks| {
        Disclosure::new("Do layers sound late?", model.late, "late")
            .drawn("", Msg::Late, || late(sounding, looped, clicks))
    };
    let fold = match phase {
        Phase::Stopped(looped) => Some(fold(looped, clicks(sounding))),
        // The clicks would play into the loop.
        Phase::Playing { looped, .. } if looped.last == Last::Layer => {
            Some(fold(looped, Vec::new()))
        }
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
        layer,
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

/// The measurement of the device.
fn clicks(sounding: &Sounding) -> Vec<Page> {
    let clicks = || button("Play five clicks", Go::Act(Msg::Click));
    let (words, again) = match sounding.clicks {
        Clicks::NotPlayed => (
            "Sound takes a moment to go out and come back in. The page can measure it: hold the microphone close to the speaker or the headphones, and turn the sound up.".to_owned(),
            Some(clicks()),
        ),
        Clicks::Playing => ("Listening for five clicks.".to_owned(), None),
        Clicks::Unheard => (
            "The clicks were not heard. Turn the sound up, hold the microphone closer, and try again. Or add a layer, and move it by ear.".to_owned(),
            Some(clicks()),
        ),
        Clicks::Heard(late) => (
            format!(
                "The clicks came back after {}. Your next layers are set by that.",
                seconds(sounding.session.rate(), late)
            ),
            Some(clicks()),
        ),
    };
    [para("words", words.as_str())]
        .into_iter()
        .chain(again)
        .collect()
}

/// How far a layer is moved by one press: five milliseconds are just heard.
const STEP: u32 = 200;

/// The last layer is moved by ear, and the next ones follow it.
fn moves(rate: Rate, late: Late) -> Vec<Page> {
    let step = rate.hertz() / STEP;
    let to = |words, samples: u32| {
        let to = Late::clamped(samples);
        (to != late).then(|| button(words, Go::Act(Msg::Move(to))))
    };
    let earlier = to("Earlier", late.samples() + step);
    let later = to("Later", late.samples().saturating_sub(step));
    vec![
        para(
            "words",
            "Move your last layer until it is in time. Your next layers are set the same.",
        ),
        view! { Div "moves" [view! { Div "place" [earlier] }, view! { Div "place" [later] }] },
        para("words", format!("Set to {}.", seconds(rate, late)).as_str()),
    ]
}

/// How the device is set, and what the audio thread said at the last press.
fn late(sounding: &Sounding, looped: Loop, clicks: Vec<Page>) -> Vec<Page> {
    let rate = sounding.session.rate();
    let moves = match looped.last {
        Last::Layer => moves(rate, looped.late),
        Last::First | Last::Undone => Vec::new(),
    };
    let memory = match sounding.memory {
        Memory::Unknown => None,
        Memory::Keeps => Some("This device remembers how late it is."),
        Memory::Forgets => {
            Some("Your browser does not keep how late this device is, so set it again next time.")
        }
    };
    let reading = sounding.told.reading;
    let missed = match sounding.told.missed {
        Some(missed) => format!("Times the sound was not ready: {missed}"),
        None => "This browser does not say how often the sound was not ready.".to_owned(),
    };
    let lines = [
        format!("The loop: {}", lasts(rate, looped.len.get() as u64)),
        format!(
            "From the last press to its sound: {}",
            lasts(rate, reading.late)
        ),
        format!(
            "From a sound to the microphone: {}",
            seconds(rate, sounding.session.late())
        ),
        missed,
        format!(
            "What the microphone left out: {}",
            lasts(rate, reading.lost.silent)
        ),
        format!("Samples in a second: {}", rate.hertz()),
    ];
    let lines: Vec<Page> = lines
        .into_iter()
        .map(|line| para("measure", line.as_str()))
        .collect();
    moves
        .into_iter()
        .chain(clicks)
        .chain(memory.map(|words| para("words", words)))
        .chain([view! { Div [lines] }])
        .collect()
}

fn seconds(rate: Rate, late: Late) -> String {
    lasts(rate, u64::from(late.samples()))
}

fn lasts(rate: Rate, samples: u64) -> String {
    format!("{:.3} s", rate.lasts(samples) / 1e3)
}
