//! What a person sees: the loop as a ring around one disc, whose word says what is and whose sign shows what a press does;
//! two places under it, for the last layer and for "Stop"; and a corner for what throws a loop away.
//!
//! Every part stands in every state, so nothing moves under a finger. The disc and "Stop" act when the finger comes
//! down, and the rest when it leaves.

use components::{Disclosure, Go, Shows, Tone, button, heard_news, seen_only};
use flooper::face::{Act, Face, Look, PRIVATE, Sign};
use flooper::log::{Last, Late, Loop, Phase, Rate, Source};
use viewtree::Attr::{Class, Data, Role};
use viewtree::Shortcut::{Enter, Space};
use viewtree::node::{Handler, el, foreign};
use viewtree::{Node, Tag, When, view};

use crate::app::{
    Browser, Clicks, Lack, Memory, Model, Msg, Place, Quiet, Sounding, Stage, Trouble,
};

const KEPT: &str = "This device keeps your loop. No sound leaves it.";

type Page = Node<Msg>;

/// The disc.
struct Disc {
    /// Its look, and that of the ring: what is being kept, and what sounds.
    look: &'static str,
    ring: Option<Page>,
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

pub fn page(model: &Model) -> Page {
    let ready = |sign, word, press| Disc {
        look: "ready",
        ring: None,
        sign,
        word,
        press,
    };
    match &model.stage {
        Stage::Silent(log, quiet) => silent(Phase::of(&log.runs()).reopened(), *quiet),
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

/// The names that the style has for the looks and the signs.
fn look(look: Look) -> &'static str {
    match look {
        Look::Ready => "ready",
        Look::Recording => "recording",
        Look::Playing => "playing",
        Look::Adding => "adding",
        Look::Stopped => "stopped",
    }
}

fn sign(sign: Sign) -> &'static str {
    match sign {
        Sign::Dot => "dot",
        Sign::Round => "round",
        Sign::Plus => "plus",
        Sign::Tick => "tick",
        Sign::Triangle => "triangle",
    }
}

/// The ring, which the page's script draws at each frame. Where there is no loop, the style draws a line where the ring
/// will be.
fn ring(phase: Phase) -> Option<Page> {
    match phase {
        Phase::Empty(_) => None,
        Phase::Recording { .. }
        | Phase::Stopped(_)
        | Phase::Playing { .. }
        | Phase::Overdubbing { .. } => Some(foreign("ring", "ring", "")),
    }
}

/// Before the sound. A loop that the device kept stands as it was, and any press asks for the microphone first.
fn silent(phase: Phase, quiet: Quiet) -> Page {
    let face = Face::of(phase);
    let looped = phase.looped();
    let begin = |Act { words, press }| button(words, Go::Act(Msg::Begin(press)));
    let disc = Disc {
        look: look(face.look),
        ring: ring(phase),
        sign: sign(face.sign),
        word: face.word,
        press: Some((face.disc.words, Go::Act(Msg::Begin(face.disc.press)))),
    };
    let around = Around {
        corner: face.corner.map(begin),
        layer: face.layer.map(begin),
        ..Around::default()
    };
    let (disc, around, foot) = match quiet {
        Quiet::Ready => {
            let around = Around {
                say: looped.map(|_| "Your loop is still here.").or(face.say),
                ..around
            };
            (
                disc,
                around,
                "The browser will ask for the microphone, because this page has to hear you. No sound leaves this device.",
            )
        }
        // While the browser asks, there is nothing to press.
        Quiet::Asked(_) => {
            let say = if looped.is_some() {
                "The browser asks for the microphone. Your loop plays when you allow it."
            } else {
                "The browser asks for the microphone. Recording starts when you allow it."
            };
            let disc = Disc {
                sign: "microphone",
                word: "Waiting",
                press: None,
                ..disc
            };
            let around = Around {
                say: Some(say),
                ..Around::default()
            };
            (disc, around, PRIVATE)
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
            let around = Around {
                trouble: Some(trouble),
                ..around
            };
            (disc, around, PRIVATE)
        }
    };
    drawn(disc, around, foot)
}

fn drawn(disc: Disc, around: Around, foot: &str) -> Page {
    let Disc {
        look,
        ring,
        sign,
        word,
        press,
    } = disc;
    let disc = match press {
        Some((words, go)) => Tone::Quiet.keyed(
            &[Space, Enter],
            Shows::drawn(words, vec![picture(sign, word, Some(words))]),
            go,
        ),
        None => picture(sign, word, None),
    };
    let trouble = around
        .trouble
        .map(|[what, then]| view! { P [view! { Strong [what] }, then] });
    let say = around.say.map(|words| view! { P "say" [words] });
    view! { Div "looper" {Role => "main", Data("look") => look} [
        view! { Div "corner" [around.corner] },
        view! { Div "face" [
            view! { Div "ring" [ring] },
            heard_news(word),
            view! { Div "press" [disc] },
        ] },
        view! { Div "places" [view! { Div "place" [around.layer] }, view! { Div "place" [around.stop] }] },
        view! { Div "trouble" {Role => "status"} [trouble] },
        say,
        around.fold,
        view! { P "foot" [foot] },
    ] }
}

/// The disc: all of it is the button, where it is one. The line of news beside it says the word, so here it is only seen.
fn picture<M: 'static>(sign: &str, word: &str, words: Option<&str>) -> viewtree::Node<M> {
    view! { Span "disc" [
        view! { Span "sign" {Data("sign") => sign} },
        seen_only(el(Tag::Span).set(Class, "word").child(word)),
        view! { Span "presses" [words] },
    ] }
}

fn act(when: When, Act { words, press }: Act) -> Page {
    button(words, Go::Press(when, Handler::new(press, Msg::Press)))
}

fn looping(model: &Model, sounding: &Sounding) -> Page {
    let phase = sounding.phase();
    let face = Face::of(phase);
    // Where the browser holds the sound, a press gives it back, and that needs a whole press.
    let when = match sounding.browser {
        Browser::Holds => When::Release,
        Browser::Runs => When::Down,
    };
    let disc = Disc {
        look: look(face.look),
        ring: ring(phase),
        sign: sign(face.sign),
        word: face.word,
        press: Some((
            face.disc.words,
            Go::Press(when, Handler::new(face.disc.press, Msg::Press)),
        )),
    };
    let fold = |looped, clicks| {
        Disclosure::new("Do layers sound late?", model.late, "late").drawn(
            "late",
            Msg::Late,
            || vec![late(sounding, looped, clicks)],
        )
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
        corner: face.corner.map(|corner| act(When::Release, corner)),
        layer: face.layer.map(|layer| act(When::Release, layer)),
        stop: face.stop.map(|stop| act(when, stop)),
        trouble: said(sounding.trouble, phase, sounding.place)
            .or_else(|| lacks(phase, sounding.place)),
        say: face.say,
        fold,
    };
    let foot = match phase {
        Phase::Stopped(_) | Phase::Playing { .. } if sounding.place == Place::Kept => KEPT,
        Phase::Empty(_)
        | Phase::Recording { .. }
        | Phase::Stopped(_)
        | Phase::Playing { .. }
        | Phase::Overdubbing { .. } => PRIVATE,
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
        Trouble::Sound(fault) => Some(fault.says()),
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
    let clicks = || view! { Div "place" [button("Play five clicks", Go::Act(Msg::Click))] };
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
    [view! { P "words" [words.as_str()] }]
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
        (to != late).then(|| button(words, Go::Press(When::Release, Handler::new(to, Msg::Move))))
    };
    let earlier = to("Earlier", late.samples() + step);
    let later = to("Later", late.samples().saturating_sub(step));
    vec![
        view! { P "words" ["Move your last layer until it is in time. Your next layers are set the same."] },
        view! { Div "moves" [view! { Div "place" [earlier] }, view! { Div "place" [later] }] },
        view! { P "words" [format!("Set to {}.", seconds(rate, late))] },
    ]
}

/// How the device is set, and what the audio thread said at the last press.
fn late(sounding: &Sounding, looped: Loop, clicks: Vec<Page>) -> Page {
    let rate = sounding.session.rate();
    let moves = match (looped.last, looped.source) {
        (Last::Layer, Source::Microphone(late)) => moves(rate, late),
        (Last::Layer, Source::Strings) | (Last::First | Last::Undone, _) => Vec::new(),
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
        .map(|line| view! { P "measure" [line.as_str()] })
        .collect();
    let memory = memory.map(|words| view! { P "words" [words] });
    view! { Div "answers" [moves, clicks, memory, view! { Div [lines] }] }
}

fn seconds(rate: Rate, late: Late) -> String {
    lasts(rate, u64::from(late.samples()))
}

fn lasts(rate: Rate, samples: u64) -> String {
    format!("{:.3} s", rate.lasts(samples) / 1e3)
}
