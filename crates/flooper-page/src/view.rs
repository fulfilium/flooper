//! What a person sees: the loop as a ring around one disc, whose word says what is and whose sign shows what a press does;
//! two places under it, for the last layer and for "Stop"; and a corner for what throws a loop away.
//!
//! Under them the person chooses what they play. The strings have their keys at the foot of the page.
//!
//! Every part stands in every state, so nothing moves under a finger. The disc and "Stop" act when the finger comes
//! down, and the rest when it leaves.

use components::{Chosen, Disclosure, Go, Shows, Tone, button, choice, heard_news, seen_only};
use flooper::face::{Act, Face, Look, PRIVATE, Sign};
use flooper::log::{Instrument, Last, Late, Loop, Phase, Rate, Source};
use viewtree::Attr::{AriaLabel, Class, Data, Role};
use viewtree::Shortcut::{Enter, Space};
use viewtree::node::{Handler, el, foreign};
use viewtree::{Node, Tag, When, view};

use crate::app::{
    Access, Browser, Clicks, Lack, Memory, Midi, Model, Msg, Octave, Place, Quiet, Sounding, Stage,
    Trouble,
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
    /// What the person plays, to be chosen.
    choice: Option<Page>,
    corner: Option<Page>,
    layer: Option<Page>,
    stop: Option<Page>,
    trouble: Option<[&'static str; 2]>,
    say: Option<&'static str>,
    fold: Option<Page>,
    strings: Option<Strings>,
}

/// What stands for the strings while they are played.
struct Strings {
    line: Page,
    midi: Option<Page>,
    octave: Octave,
}

fn chosen(plays: Instrument) -> Page {
    choice(
        "What you play",
        &Chosen::Required(plays),
        [
            (Instrument::Microphone, "Microphone".into()),
            (Instrument::Strings, "Strings".into()),
        ],
        |plays| Go::Act(Msg::Choose(*plays)),
    )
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
        choice: Some(chosen(Instrument::Microphone)),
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
            let around = Around {
                trouble: Some(deaf(lack)),
                ..around
            };
            (disc, around, PRIVATE)
        }
        // The sound begins in a moment, and until then there is nothing to press.
        Quiet::Strings => {
            let around = Around {
                choice: Some(chosen(Instrument::Strings)),
                ..Around::default()
            };
            (
                Disc {
                    press: None,
                    ..disc
                },
                around,
                PRIVATE,
            )
        }
    };
    drawn(disc, around, foot)
}

const NO_WAY: &str = "The browser does not let this page use the microphone.";
const NO_ANSWER: &str = "No microphone answers.";

/// Why there is no microphone for a recording, and one thing to do.
fn deaf(lack: Lack) -> [&'static str; 2] {
    match lack {
        Lack::Refused => [
            NO_WAY,
            "Allow it beside the page’s address, then press again.",
        ],
        Lack::Missing => [
            NO_ANSWER,
            "Plug one in, or close the program that uses it, then press again.",
        ],
    }
}

/// The same while the strings are played.
fn deaf_beside(lack: Lack) -> [&'static str; 2] {
    match lack {
        Lack::Refused => [
            NO_WAY,
            "Allow it beside the page’s address, then choose “Microphone” again.",
        ],
        Lack::Missing => [
            NO_ANSWER,
            "Plug one in, or close the program that uses it, then choose “Microphone” again.",
        ],
    }
}

/// What is, and one thing to do.
fn notice([what, then]: [&str; 2]) -> Page {
    view! { P [view! { Strong [what] }, then] }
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
    let trouble = around.trouble.map(notice);
    let say = around.say.map(|words| view! { P "say" [words] });
    let (plays, line, keys) = match around.strings {
        Some(strings) => {
            let line = view! { Div "line" [view! { Div {Role => "status"} [strings.line] }, strings.midi] };
            ("strings", Some(line), Some(keys(strings.octave)))
        }
        None => ("microphone", None, None),
    };
    view! { Div "looper" {Role => "main", Data("look") => look, Data("plays") => plays} [
        view! { Div "corner" [around.corner] },
        view! { Div "face" [
            view! { Div "ring" [ring] },
            heard_news(word),
            view! { Div "press" [disc] },
        ] },
        view! { Div "places" [view! { Div "place" [around.layer] }, view! { Div "place" [around.stop] }] },
        view! { Div "plays" [around.choice] },
        view! { Div "trouble" {Role => "status"} [trouble] },
        say,
        around.fold,
        line,
        keys,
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

/// The keys from a C on: how many half tones over it, and the letter that plays it, by its place on an English keyboard.
const WHITE: [(u8, &str); 9] = [
    (0, "A"),
    (2, "S"),
    (4, "D"),
    (5, "F"),
    (7, "G"),
    (9, "H"),
    (11, "J"),
    (12, "K"),
    (14, "L"),
];

/// Those between two white keys, and nothing where there is none.
const BLACK: [Option<(u8, &str)>; 8] = [
    Some((1, "W")),
    Some((3, "E")),
    None,
    Some((6, "T")),
    Some((8, "Y")),
    Some((10, "U")),
    None,
    Some((13, "O")),
];

/// The page's own keys, which `hands.ts` plays by what stands here. At the foot of the page they never move.
fn keys(octave: Octave) -> Page {
    let key = |(over, letter): (u8, &'static str)| {
        let name = (over % 12 == 0).then(|| {
            let name = format!("C{}", octave.number() + over / 12);
            view! { Span "name" [name] }
        });
        let note = (octave.first() + over).to_string();
        view! { Div "key" {Data("note") => note, Data("letter") => letter} [view! { Span "letter" [letter] }, name] }
    };
    let white: Vec<Page> = WHITE.into_iter().map(key).collect();
    let black: Vec<Page> = BLACK
        .into_iter()
        .map(|black| view! { Div "between" [black.map(key)] })
        .collect();
    // They act as the finger comes down, as every finger does then: another one may hold a key. At the end of the octaves they
    // stay, or the key that pressed one would press the disc next.
    let lower = button(
        "Lower",
        Go::Press(When::Down, Handler::new((), |(), _| Msg::Lower)),
    );
    let higher = button(
        "Higher",
        Go::Press(When::Down, Handler::new((), |(), _| Msg::Higher)),
    );
    view! { Div "hands" [
        view! { Div "octaves" [lower, higher] },
        view! { Div "keys" {Role => "group", AriaLabel => "Keys"} [
            view! { Div "white" [white] },
            view! { Div "black" [black] },
        ] },
    ] }
}

/// The most keyboards that play at once, beside the page's own keys.
const MOST: usize = flooper::keyboard::Line::COUNT - 1;

/// What plays the strings, and what else could.
fn strings(sounding: &Sounding) -> Strings {
    let ask = || button("Use a MIDI keyboard", Go::Act(Msg::Midi));
    let touch = || {
        view! { P ["Touch the keys", view! { Span "letters" [", or play the letters A to L"] }, "."] }
    };
    let (line, midi) = match &sounding.midi {
        Midi::NotAsked => (touch(), Some(ask())),
        Midi::Asked => (
            view! { P ["The browser asks for your MIDI keyboards."] },
            None,
        ),
        Midi::Without(Lack::Refused) => (
            notice([
                "The browser does not let this page use MIDI keyboards.",
                "Allow them beside the page’s address, then press again.",
            ]),
            Some(ask()),
        ),
        Midi::Without(Lack::Missing) => (
            notice([
                "This browser has no way to a MIDI keyboard.",
                "The keys here play, and another browser may have one.",
            ]),
            None,
        ),
        Midi::Heard(names) => (view! { P [heard(names)] }, None),
    };
    let line = match (sounding.browser, sounding.access) {
        (Browser::Holds, _) => view! { P ["The sound sleeps. Touch a key to wake it."] },
        (Browser::Runs, Access::Asked) => {
            view! { P ["The browser asks for the microphone. The strings play until you allow it."] }
        }
        (Browser::Runs, Access::NotAsked | Access::There | Access::Gone) => line,
    };
    Strings {
        line,
        midi,
        octave: sounding.octave,
    }
}

fn heard(names: &[String]) -> String {
    match names {
        [] => "Plug a MIDI keyboard in, and it plays.".to_owned(),
        [name] => format!("{name} plays."),
        [names @ .., last] => {
            let full = if names.len() + 1 == MOST {
                " No more can play at once."
            } else {
                ""
            };
            format!("{} and {last} play.{full}", names.join(", "))
        }
    }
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
    let plays = sounding.session.plays();
    let fold = match phase {
        // It is about the microphone.
        _ if plays == Instrument::Strings => None,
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
    // A recording is made of one thing, and the clicks are measured in silence.
    let choice = (!phase.records() && sounding.clicks != Clicks::Playing).then(|| chosen(plays));
    let (say, strings) = match plays {
        Instrument::Microphone => (face.say, None),
        Instrument::Strings => (None, Some(strings(sounding))),
    };
    let around = Around {
        choice,
        corner: face.corner.map(|corner| act(When::Release, corner)),
        layer: face.layer.map(|layer| act(When::Release, layer)),
        stop: face.stop.map(|stop| act(when, stop)),
        trouble: said(sounding, phase).or_else(|| lacks(phase, sounding.place)),
        say,
        fold,
        strings,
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
fn said(sounding: &Sounding, phase: Phase) -> Option<[&'static str; 2]> {
    if (sounding.session.plays(), sounding.access) == (Instrument::Microphone, Access::Gone) {
        return Some(unplugged(phase, sounding.place));
    }
    match sounding.trouble {
        Trouble::Nothing => None,
        Trouble::Sound(fault) => Some(fault.says()),
        Trouble::Held => Some([
            "The sound was stopped while this page was away.",
            "Press to play.",
        ]),
        Trouble::Without(lack) => Some(deaf_beside(lack)),
    }
}

/// This stands for as long as the microphone is chosen, so it says where the loop is too. Only a page that is opened anew asks for the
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
