//! What a person sees: the loop as a ring around one disc, whose word says what is and whose sign shows what a press does;
//! two places under it, for the last layer and for "Stop"; and a corner for what throws a loop away.
//!
//! Under them the person chooses what they play. The strings have their keys at the foot of the page.
//!
//! Every part stands in every state, so nothing moves under a finger. The disc and "Stop" act when the finger comes
//! down, and the rest when it leaves.

use components::{
    Can, Chosen, Disclosure, Go, Keyboard, Offers, Shows, Telling, Verb, button, button_waiting,
    choice, heard_news, link, offers, seen_only, sentence,
};
use flooper::face::{Act, Face, Look, NO_ANSWER, PRIVATE, Sign, heard};
use flooper::log::{Instrument, Last, Late, Loop, Phase, Rate, Source};
use viewtree::Attr::{AriaLabel, Class, Data, Role};
use viewtree::Stroke::{Char, Enter};
use viewtree::node::{Handler, el, foreign};
use viewtree::{Node, Tag, When, view};

use crate::app::{
    Access, Browser, Clicks, Lack, Memory, Midi, Model, Msg, Octave, Place, Quiet, Sounding, Stage,
    Trouble, Wish,
};

/// What the disc and its keys do.
const LOOP: Verb = Verb::new("Loop", &[Char(' '), Enter]);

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
    press: Press,
}

/// What a press on the disc does.
enum Press {
    /// This, in words. `When` is a finger's, and also that of Space on a disc that has the keyboard's focus. Every other key
    /// does it as it goes down.
    Does(&'static str, Can<Msg>, When),
    /// Nothing yet: the disc waits, and stays the same button.
    Waits,
    /// Nothing, and it never will: the disc is no button.
    Never,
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
        Instrument::ALL.map(|plays| (plays, plays.name().into())),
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
        Stage::Silent(log, quiet) => {
            silent(&model.keyboard, Phase::of(&log.runs()).reopened(), *quiet)
        }
        Stage::Sounding(sounding) => looping(model, sounding),
        Stage::Broken => {
            let around = Around {
                trouble: Some([
                    "The sound broke.",
                    "Open this page again. What this device kept comes back.",
                ]),
                ..Around::default()
            };
            let disc = ready("none", "Silent", Press::Never);
            drawn(&model.keyboard, disc, around, PRIVATE)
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
fn silent(keyboard: &Keyboard, phase: Phase, quiet: Quiet) -> Page {
    let face = Face::of(phase, Instrument::Microphone);
    let looped = phase.looped();
    let begin = |Act { words, press }| button(words, Go::Act(Msg::Begin(press)));
    let disc = Disc {
        look: look(face.look),
        ring: ring(phase),
        sign: sign(face.sign),
        word: face.word,
        press: Press::Does(
            face.disc.words,
            Can::now(Msg::Begin(face.disc.press)),
            When::Release,
        ),
    };
    let around = Around {
        choice: face.choice.map(chosen),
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
        // While the browser asks, a press does nothing.
        Quiet::Asked(_) => {
            let say = if looped.is_some() {
                "The browser asks for the microphone. Your loop plays when you allow it."
            } else {
                RECORDS
            };
            let around = Around {
                say: Some(say),
                ..Around::default()
            };
            (waiting(disc), around, PRIVATE)
        }
        Quiet::Without(lack) => {
            let around = Around {
                trouble: Some(deaf(lack)),
                ..around
            };
            (disc, around, PRIVATE)
        }
        // The sound begins in a moment, and until then a press does nothing.
        Quiet::Strings => {
            let around = Around {
                choice: Some(chosen(Instrument::Strings)),
                ..Around::default()
            };
            (
                Disc {
                    press: Press::Waits,
                    ..disc
                },
                around,
                PRIVATE,
            )
        }
    };
    drawn(keyboard, disc, around, foot)
}

const RECORDS: &str = "The browser asks for the microphone. Recording starts when you allow it.";

/// While the browser asks for the microphone, a press on the disc does nothing.
fn waiting(disc: Disc) -> Disc {
    Disc {
        sign: "microphone",
        word: "Waiting",
        press: Press::Waits,
        ..disc
    }
}

/// What the person waits for while the browser asks, in words; nothing where the disc need not wait.
fn waits(access: Access) -> Option<&'static str> {
    match access {
        Access::NotAsked | Access::There | Access::Asked(Wish::Nothing | Wish::Plays) => None,
        Access::Asked(Wish::Press(_)) => Some(RECORDS),
        Access::Asked(Wish::Clicks) => {
            Some("The browser asks for the microphone. The clicks play when you allow it.")
        }
    }
}

const NO_WAY: &str = "The browser does not let this page use the microphone.";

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

fn drawn(keyboard: &Keyboard, disc: Disc, around: Around, foot: &str) -> Page {
    let Disc {
        look,
        ring,
        sign,
        word,
        press,
    } = disc;
    // The list is empty where the disc does nothing, and then the browser has the keys.
    let over = |offers| keyboard.over(offers, Msg::Keys);
    let (keys_heard, disc) = match press {
        Press::Does(words, can, when) => {
            let heard = over(offers![LOOP => can]);
            let shows = Shows::drawn(words, vec![picture(sign, word, Some(words))]);
            let disc = heard.button_as(LOOP, shows, when);
            (heard, disc)
        }
        Press::Waits => {
            let shows = Shows::drawn(word, vec![picture(sign, word, None)]);
            (over(Offers::default()), Some(button_waiting(shows)))
        }
        Press::Never => (over(Offers::default()), Some(picture(sign, word, None))),
    };
    let trouble = around.trouble.map(notice);
    let say = around.say.map(|words| view! { P "say" [words] });
    let (plays, line, keys, other) = match around.strings {
        Some(strings) => {
            let line = view! { Div "line" [view! { Div {Role => "status"} [strings.line] }, strings.midi] };
            let other = view! { Div "other" [sentence(Telling::Note, link("One key", "string/"))] };
            (
                "strings",
                Some(line),
                Some(keys(strings.octave)),
                Some(other),
            )
        }
        None => ("microphone", None, None, None),
    };
    let looper = el(Tag::Div)
        .set(Class, "looper")
        .set(Role, "main")
        .set(Data("look"), look)
        .set(Data("plays"), plays);
    keys_heard
        .hears(looper)
        .child(view! { Div "corner" [around.corner] })
        .child(view! { Div "face" [
            view! { Div "ring" [ring] },
            heard_news(word),
            view! { Div "press" [disc] },
        ] })
        .child(view! { Div "places" [view! { Div "place" [around.layer] }, view! { Div "place" [around.stop] }] })
        .child(view! { Div "plays" [around.choice] })
        .child(view! { Div "trouble" {Role => "status"} [trouble] })
        .child(say)
        .child(around.fold)
        .child(line)
        .child(keys)
        .child(view! { P "foot" [foot] })
        .child(other)
        .node()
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
        Midi::Heard(names) => (view! { P [heard(names, MOST)] }, None),
    };
    let line = match (sounding.browser, sounding.access) {
        (Browser::Holds, _) => view! { P ["The sound sleeps. Touch a key to wake it."] },
        (Browser::Runs, Access::Asked(Wish::Plays)) => {
            view! { P ["The browser asks for the microphone. The strings play until you allow it."] }
        }
        (
            Browser::Runs,
            Access::NotAsked
            | Access::There
            | Access::Asked(Wish::Nothing | Wish::Press(_) | Wish::Clicks),
        ) => line,
    };
    Strings {
        line,
        midi,
        octave: sounding.octave,
    }
}

fn act(when: When, Act { words, press }: Act) -> Page {
    button(words, Go::Press(when, Handler::new(press, Msg::Press)))
}

fn looping(model: &Model, sounding: &Sounding) -> Page {
    let phase = sounding.phase();
    let plays = sounding.session.plays();
    let face = Face::of(phase, plays);
    // Where the browser holds the sound, a press gives it back, and that needs a whole press.
    let when = match sounding.browser {
        Browser::Holds => When::Release,
        Browser::Runs => When::Down,
    };
    let waits = waits(sounding.access);
    // So does one that asks for the microphone.
    let disc_when = if sounding.asks(face.disc.press) {
        When::Release
    } else {
        when
    };
    let disc = Disc {
        look: look(face.look),
        ring: ring(phase),
        sign: sign(face.sign),
        word: face.word,
        press: Press::Does(
            face.disc.words,
            Can::Now(Handler::new(face.disc.press, Msg::Press)),
            disc_when,
        ),
    };
    let disc = if waits.is_some() { waiting(disc) } else { disc };
    let fold = |looped, clicks| {
        Disclosure::new("Do layers sound late?", model.late, "late").drawn(
            "late",
            Msg::Late,
            || vec![late(sounding, looped, clicks)],
        )
    };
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
    // The clicks are measured in silence.
    let choice = face
        .choice
        .filter(|_| sounding.clicks != Clicks::Playing && waits.is_none());
    let around = Around {
        choice: choice.map(chosen),
        corner: face.corner.map(|corner| act(When::Release, corner)),
        layer: face.layer.map(|layer| act(When::Release, layer)),
        stop: face.stop.map(|stop| act(when, stop)),
        trouble: said(sounding, phase).or_else(|| lacks(phase, sounding.place)),
        say: waits.or(face.say),
        fold,
        strings: match plays {
            Instrument::Microphone => None,
            Instrument::Strings => Some(strings(sounding)),
        },
    };
    let foot = match phase {
        Phase::Stopped(_) | Phase::Playing { .. } if sounding.place == Place::Kept => KEPT,
        Phase::Empty(_)
        | Phase::Recording { .. }
        | Phase::Stopped(_)
        | Phase::Playing { .. }
        | Phase::Overdubbing { .. } => PRIVATE,
    };
    drawn(&model.keyboard, disc, around, foot)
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
    match sounding.trouble {
        Trouble::Nothing => None,
        Trouble::Sound(fault) => Some(fault.says()),
        Trouble::Held => Some([
            "The sound was stopped while this page was away.",
            "Press to play.",
        ]),
        Trouble::Without(lack) => Some(match sounding.session.plays() {
            Instrument::Microphone => deaf(lack),
            Instrument::Strings => deaf_beside(lack),
        }),
        // A loop that is not kept is worse to lose, and a press that needs the microphone says that it is gone.
        Trouble::Unplugged => lacks(phase, sounding.place).or(Some([
            "The microphone went away.",
            if phase.records() {
                "End what you are recording, and plug it in before you record again."
            } else {
                "Plug it in before you record again."
            },
        ])),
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
            "Press to sound: {}, worst {}, limit {}",
            lasts(rate, reading.late.last),
            lasts(rate, reading.late.most),
            lasts(rate, reading.late.limit)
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
