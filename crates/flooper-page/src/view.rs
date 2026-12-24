//! What a person sees: the loop as a ring around one disc, whose word says what is and whose sign shows what a press does;
//! two places under it, for the last layer and for "Stop"; and a corner for what throws a loop away.
//!
//! Every part stands in every state, so nothing moves under a finger. The disc and "Stop" act when the finger comes
//! down, and the rest when it leaves.

use components::{Disclosure, Go, button};
use flooper::log::{Back, Last, Late, Loop, Phase, Press, Rate};
use viewtree::Attr::{Data, Role};
use viewtree::kit::para;
use viewtree::{Moment, Node, When, view};

use crate::app::{
    Browser, Clicks, Lack, Memory, Model, Msg, Place, Quiet, Sounding, Stage, Trouble,
};

const PRIVATE: &str = "No sound leaves this device.";
const KEPT: &str = "This device keeps your loop. No sound leaves it.";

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
    press: Option<(&'static str, Go<Msg>)>,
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

/// What a press sends, with its moment. The framework takes a plain function, which holds no press, so there is one for each.
fn pressed(press: Press) -> fn(Moment) -> Msg {
    match press {
        Press::Record => |at| Msg::Press(Press::Record, at),
        Press::Stop => |at| Msg::Press(Press::Stop, at),
        Press::Overdub => |at| Msg::Press(Press::Overdub, at),
        Press::Play => |at| Msg::Press(Press::Play, at),
        Press::Clear => |at| Msg::Press(Press::Clear, at),
        Press::Undo => |at| Msg::Press(Press::Undo, at),
        Press::PutBack => |at| Msg::Press(Press::PutBack, at),
        Press::Move => |at| Msg::Press(Press::Move, at),
    }
}

pub fn page(model: &Model) -> Page {
    let ready = |sign, word, press| Disc {
        look: "ready",
        sign,
        word,
        press,
    };
    match &model.stage {
        Stage::Silent(log, quiet) => silent(Phase::of(&log.runs()).reopened().looped(), *quiet),
        Stage::Sounding(sounding) => looping(model, sounding),
        Stage::Broken => {
            let around = Around {
                trouble: Some([
                    "The sound broke.",
                    "Open this page again. What this device kept comes back.",
                ]),
                ..Around::default()
            };
            drawn(ready("none", "Silent", None), around, PRIVATE)
        }
    }
}

/// Before the sound. A loop that the device kept stands as it was, and any press asks for the microphone first.
fn silent(looped: Option<Loop>, quiet: Quiet) -> Page {
    let (look, sign, word, words, press) = match looped {
        None => ("ready", "dot", "Ready", "Press to record", Press::Record),
        Some(_) => STOPPED,
    };
    let still = looped.map(|_| "Your loop is still here.");
    let (sign, word, press, trouble, say) = match quiet {
        Quiet::Ready => {
            let say =
                still.unwrap_or("Press, play something, and press again to hear it come round.");
            (sign, word, Some(press), None, Some(say))
        }
        Quiet::Asked(_) => {
            let say = if looped.is_some() {
                "The browser asks for the microphone. Your loop plays when you allow it."
            } else {
                "The browser asks for the microphone. Recording starts when you allow it."
            };
            ("microphone", "Waiting", None, None, Some(say))
        }
        Quiet::Without(lack) => {
            let trouble = match lack {
                Lack::Refused => [
                    "The browser does not let this page use the microphone.",
                    "Allow it beside the page’s address, then press again.",
                ],
                Lack::Missing => [
                    "No microphone answers.",
                    "Plug one in, or close the program that uses it, then press again.",
                ],
            };
            (sign, word, Some(press), Some(trouble), None)
        }
    };
    let foot = match quiet {
        Quiet::Ready => {
            "The browser will ask for the microphone, because this page has to hear you. No sound leaves this device."
        }
        Quiet::Asked(_) | Quiet::Without(_) => PRIVATE,
    };
    let begin = |words, press| button(words, Go::Act(Msg::Begin(press)));
    // While the browser asks, there is nothing to press.
    let looped = looped.filter(|_| press.is_some());
    let around = Around {
        corner: looped.map(|_| begin("Clear", Press::Clear)),
        layer: looped.and_then(|looped| layer(looped).map(|(words, press)| begin(words, press))),
        trouble,
        say,
        ..Around::default()
    };
    let disc = Disc {
        look,
        sign,
        word,
        press: press.map(|press| (words, Go::Act(Msg::Begin(press)))),
    };
    drawn(disc, around, foot)
}

/// What can be done with the last recording of a loop.
fn layer(looped: Loop) -> Option<(&'static str, Press)> {
    match looped.last {
        Last::First => None,
        Last::Layer => Some(("Undo", Press::Undo)),
        Last::Undone => Some(("Put it back", Press::PutBack)),
    }
}

/// How the disc looks where a loop is stopped: its look, its sign, its word, and what a press does.
const STOPPED: (&str, &str, &str, &str, Press) = (
    "stopped",
    "triangle",
    "Stopped",
    "Press to play",
    Press::Play,
);

fn drawn(disc: Disc, around: Around, foot: &str) -> Page {
    let Disc {
        look,
        sign,
        word,
        press,
    } = disc;
    let press = press.map(|(words, go)| button(words, go));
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
                view! { Div "presses" [press] },
            ] },
        ] },
        view! { Div "places" [view! { Div "place" [around.layer] }, view! { Div "place" [around.stop] }] },
        view! { Div "trouble" {Role => "status"} [trouble] },
        say,
        around.fold,
        para("foot", foot),
    ] }
}

fn act(words: &str, press: Press) -> Page {
    button(words, Go::Press(When::Release, pressed(press)))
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
        Phase::Stopped(_) => STOPPED,
    };
    // Where the browser holds the sound, a press gives it back, and that needs a whole press.
    let when = match sounding.browser {
        Browser::Holds => When::Release,
        Browser::Runs => When::Down,
    };
    let disc = Disc {
        look,
        sign,
        word,
        press: Some((words, Go::Press(when, pressed(press)))),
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
            let stop = button("Stop", Go::Press(when, pressed(Press::Stop)));
            (None, Some(stop), None)
        }
    };
    let looped = match phase {
        Phase::Stopped(looped) | Phase::Playing { looped, .. } => Some(looped),
        Phase::Empty(_) | Phase::Recording { .. } | Phase::Overdubbing { .. } => None,
    };
    let layer = looped
        .and_then(layer)
        .map(|(words, press)| act(words, press));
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
    let around = Around {
        corner,
        layer,
        stop,
        trouble: said(sounding.trouble, phase, sounding.place)
            .or_else(|| lacks(phase, sounding.place)),
        say,
        fold,
    };
    let foot = if looped.is_some() && sounding.place == Place::Kept {
        KEPT
    } else {
        PRIVATE
    };
    drawn(disc, around, foot)
}

/// Why the loop is not on the device, and one thing to do.
fn lacks(phase: Phase, place: Place) -> Option<[&'static str; 2]> {
    match place {
        Place::Here | Place::Leaving(_) | Place::Kept => None,
        Place::NoRoom => Some([
            "This device has no room to keep your loop.",
            "Free some space and press again, or your last recording is gone when you close the page.",
        ]),
        Place::Barred => Some([
            "Your browser does not keep your loop.",
            "It is gone when you close the page. A window that is not private may keep it.",
        ]),
        Place::Elsewhere => match phase {
            Phase::Empty(_) => None,
            Phase::Recording { .. }
            | Phase::Stopped(_)
            | Phase::Playing { .. }
            | Phase::Overdubbing { .. } => Some([
                "Another tab changed what this device keeps, and your loop is not kept now.",
                "Press again to keep this one instead.",
            ]),
        },
    }
}

/// What went wrong, and one thing to do.
fn said(trouble: Trouble, phase: Phase, place: Place) -> Option<[&'static str; 2]> {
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
        Trouble::Unplugged => Some(unplugged(phase, place)),
    }
}

/// This stands for as long as the page is open, so it says where the loop is too. Only a page that is opened anew asks for the
/// microphone again, and that costs a loop that is not kept.
fn unplugged(phase: Phase, place: Place) -> [&'static str; 2] {
    const AWAY: &str = "The microphone went away.";
    match phase {
        Phase::Empty(_) => [AWAY, "To record, plug it in and open this page anew."],
        Phase::Recording { .. } | Phase::Overdubbing { .. } => {
            [AWAY, "Press to end what you are recording."]
        }
        Phase::Stopped(_) | Phase::Playing { .. } => match place {
            Place::Kept => [
                AWAY,
                "Your loop is kept. To record again, plug the microphone in and open this page anew.",
            ],
            Place::Here | Place::Leaving(_) => {
                [AWAY, "Your loop is not kept yet. Leave this page open."]
            }
            Place::NoRoom => [
                "The microphone went away, and this device has no room to keep your loop.",
                "Free some space and press again. Leave this page open until then, or your last recording is gone.",
            ],
            Place::Barred => [
                "The microphone went away, and your browser does not keep your loop.",
                "Play it for as long as this page is open. To record again you have to open the page anew, and that loses the loop.",
            ],
            Place::Elsewhere => [
                "The microphone went away, and another tab changed what this device keeps.",
                "Press again to keep this one instead. Leave this page open until then.",
            ],
        },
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
