//! What a person sees: the equations of the strings and their hammer, one of them in two forms, its diagram with the signals of the stroke that was heard last, and at the
//! foot the choice of that form and the three ways to strike. A definition that is opened stands on the same page with the same foot.

use components::{
    Back, Chosen, Go, Shows, Telling, button, button_waiting, choice, halves, heard_only, link,
    page as whole, section, sentence,
};
use viewtree::Attr::{AriaLabel, Class, Data, Role};
use viewtree::node::{Handler, el, foreign};
use viewtree::{Node, Tag, When, view};

use strings::written::Rings;

use crate::app::{Asked, How, Lack, Model, Msg, Stage};
use crate::diagram::{Heard, Stands};
use crate::level::{Line, Place};
use crate::signal::{Greatest, Shape, Signal, WINDOWS};
use crate::wires::{Side, Wires, side};

type Page = Node<Msg>;

pub fn page(model: &Model) -> Page {
    let Place { names, level } = &model.place;
    let (title, back) = match names.as_slice() {
        [] => ("One key", Back::To("Looper".into(), Go::Link("../".into()))),
        [only] => (
            only.as_str(),
            Back::To("One key".into(), Go::Link("#".into())),
        ),
        [before @ .., outer, last] => {
            let mut to: Vec<&str> = before.iter().map(String::as_str).collect();
            to.push(outer);
            let back = Go::Link(format!("#{}", to.join("/")));
            (last.as_str(), Back::To(outer.as_str().into(), back))
        }
    };
    let about = if names.is_empty() {
        "This is the A below middle C. A felt hammer strikes its three strings. Each sounds as many tones at once, its \
         partials. All three pull the bridge, and the bridge moves all three. The equations below are what sounds. One \
         of them, hit, has two forms. Choose one at the foot of the page, also while the strings sound. The looper \
         makes its own strings another way."
    } else {
        level.is()
    };
    // The choice is offered where its equation is shown.
    let forms = names.is_empty().then(|| forms(model.rings));
    let equations = section("Equations", equations(model));
    let diagram = section("Diagram", diagram(&model.place, &model.stage));
    let body = view! { Div "string" [
        sentence(Telling::Read, about),
        halves([("equations", equations), ("diagram", diagram)]),
        foot(&model.stage, forms),
    ] };
    whole(title, back, body)
}

/// The lines as the circuit writes them. One that is too long for the screen goes on below, further in.
fn equations(Model { place, rings, .. }: &Model) -> Page {
    let other = Place::read(&place.names.join("/"), rings.other());
    let (text, other) = (&place.level.diagram.text, &other.level.diagram.text);
    let lines: Vec<Page> = text
        .lines()
        .zip(other.lines())
        .map(|(line, other)| {
            let equation = view! { Div "equation" [line] };
            if line == other {
                equation
            } else {
                changing(*rings, equation, other)
            }
        })
        .collect();
    let read: Vec<(&str, String)> = NOTATION
        .iter()
        .filter(|(sign, ..)| text.contains(sign))
        .map(|(_, example, words)| (*example, (*words).to_owned()))
        .collect();
    view! { Div "read" [
        view! { Code "equations" [lines] },
        terms("How to read them:", read),
    ] }
}

/// The equation that has another form, `other`. It is marked while it is not the one that the page began with.
fn changing(rings: Rings, equation: Page, other: &str) -> Page {
    let (state, words) = match rings {
        Rings::On => ("first", "The other form: "),
        Rings::Short => ("changed", "Changed. It was: "),
    };
    view! { Div "changing" {Data("form") => state} [
        equation,
        view! { Div "other" [words, view! { Code [other] }] },
    ] }
}

/// The signs of the language that a name does not explain: how each looks in the text, an example, and what it means. The
/// page says those that stand in the text.
const NOTATION: [(&str, &str, &str); 11] = [
    (
        "delay ",
        "delay 0 x",
        "is what x was one sample ago, and 0 at the first sample.",
    ),
    (
        "latest Tuning ",
        "latest Tuning 0 x",
        "is what x was when the clock Tuning ticked last. That clock ticks once here, before the first sample: what is \
         marked on Tuning goes in then, and stays the same.",
    ),
    (
        "[n]",
        "x[n]",
        "is one of the numbers of x: that of a partial, or that of a string. The line holds for each of them.",
    ),
    ("sum n:", "sum n: x[n]", "adds all numbers of x."),
    (
        "sum n in string:",
        "sum n in string: x[n]",
        "adds the x of the partials of each string.",
    ),
    (
        "[string[n]]",
        "x[string[n]]",
        "is the x of the string that the partial belongs to.",
    ),
    (
        "runs ",
        "runs 40 (3)",
        "says which partials belong to which string: the first 40 to the first, the next 40 to the second, and so on, for 3 strings.",
    ),
    (
        ", _",
        "x, _ = hammer(y)",
        "names the first of the numbers that hammer gives. A _ stands for one that is not used here.",
    ),
    (
        ": f64",
        "f64",
        "marks a number with sixteen digits, where others have seven. wide and narrow go from one to the other.",
    ),
    ("scale(", "scale(x, n)", "is x doubled n times."),
    (
        "exponent(",
        "exponent(x)",
        "is the power of two in x: 3 where x is 8, and −1 where it is a half.",
    ),
];

/// Words that belong to pieces of the text, one below the other.
fn terms(note: &'static str, terms: Vec<(&str, String)>) -> Option<Page> {
    let terms: Vec<Page> = terms
        .into_iter()
        .map(|(name, words)| {
            view! { Li "term" [
                view! { Code "name" [name] },
                view! { Span "word" [format!(" {words}")] },
            ] }
        })
        .collect();
    (!terms.is_empty()).then(|| {
        view! { Div "same" [
            sentence(Telling::Note, note),
            view! { Ul "terms" [terms] },
        ] }
    })
}

/// The choice of the form of the strings, and under it what strikes them or why nothing does. The choice stands here
/// alone, where it is at hand wherever the page is scrolled.
fn foot(stage: &Stage, forms: Option<Page>) -> Page {
    let without = |words| vec![sentence(Telling::Status, words)];
    let under = match stage {
        // Before the sound is ready a stroke is kept, and the one that will sound waits. The last one counts, so the
        // other two take a press.
        Stage::Opening(asked) => strikes(first(), |how| match asked {
            Asked::Stroke(kept) if *kept == how => {
                button_waiting(Shows::drawn(how.words(), vec![view! { Span "wheel" }]))
            }
            Asked::Stroke(_) | Asked::Nothing => strike(how),
        }),
        Stage::Ready(heard) if heard.is_empty() => strikes(first(), strike),
        Stage::Ready(_) => strikes(vec![windows(), picture("played", Signal::HEARD)], strike),
        Stage::Lacks(Lack::Sound) => without("This browser gives this page no sound.".into()),
        Stage::Lacks(Lack::Circuit) => without("This browser cannot play this circuit.".into()),
        Stage::Broke(_) => without(components::Sentence::from([
            "The sound does not run. ".into(),
            link("Open this page again", ""),
            ".".into(),
        ])),
    };
    view! { Div "foot" [forms, under] }
}

/// The two forms of the equation of `hit`.
fn forms(rings: Rings) -> Page {
    let options = Rings::ALL.map(|form| {
        let words = match form {
            Rings::On => "Rings on",
            Rings::Short => "Dies sooner",
        };
        (form, words.into())
    });
    choice(
        "How the strings ring",
        &Chosen::Required(rings),
        options,
        |form| Go::Act(Msg::Change(*form)),
    )
}

/// What stands over the buttons until a stroke was heard.
fn first() -> Vec<Page> {
    vec![sentence(Telling::Read, "Strike the strings:")]
}

/// The three ways to strike, under what was heard last.
fn strikes(played: Vec<Page>, shown: impl Fn(How) -> Page) -> Vec<Page> {
    vec![
        view! { Div "played" [played] },
        view! { Div "strikes" {Role => "group", AriaLabel => "Strike the strings"} [Vec::from(How::ALL.map(shown))] },
    ]
}

/// It sounds as the finger comes down, as a key does.
fn strike(how: How) -> Page {
    let strike = Handler::new(how, |how, _| Msg::Strike(how));
    button(how.words(), Go::Press(When::Down, strike))
}

/// How long the two pictures of each signal are.
fn windows() -> Page {
    let words = WINDOWS.map(|window| {
        let long = if window < 1.0 {
            format!("{} ms", window * 1000.0)
        } else {
            format!("{window} s")
        };
        view! { Span [long] }
    });
    view! { Div "windows" [Vec::from(words)] }
}

fn diagram(place: &Place, stage: &Stage) -> Page {
    let level = &place.level;
    let begins = || {
        let words = "Strike the strings, and their signals appear here.";
        level.draws().then(|| sentence(Telling::Note, words))
    };
    let (last, begins): (&[Greatest], _) = match stage {
        Stage::Opening(_) => (&[], begins()),
        Stage::Ready(heard) if heard.is_empty() => (&[], begins()),
        Stage::Ready(heard) | Stage::Broke(heard) => (heard, None),
        Stage::Lacks(_) => (&[], None),
    };
    let lines = level.lines();
    let wires = level.wires(&lines);
    let at_once = side(lines.len(), &wires, Heard::AtOnce);
    let later = side(lines.len(), &wires, Heard::Later);
    let path = place.names.join("/");
    let drawn: Vec<Page> = lines
        .iter()
        .enumerate()
        .map(|(n, line)| {
            let hears = wires.iter().filter(|(_, to, _)| *to == n);
            let hears = hears.map(|(from, _, how)| (level.name(lines[*from]), *how));
            let words = hears_words(hears);
            let key = |part: &str| format!("{path}:{n}:{part}");
            let at = |side: &Side, heard, part: &str| {
                let wires = Wires {
                    heard,
                    tracks: side.tracks,
                    pieces: side.lines[n].clone(),
                };
                let props = serde_json::to_string(&wires).unwrap_or_default();
                view! { Div "wires" {Data("heard") => part} [foreign("wires", key(part), props)] }
            };
            view! { Div "line" [
                at(&at_once, Heard::AtOnce, "once"),
                shown(place, *line, last, &key("signal"), &words),
                at(&later, Heard::Later, "later"),
            ] }
        })
        .collect();
    let still = level.still().map(|(line, hears)| {
        let words = format!("{} It goes to {}.", level.word(line), hears.join(", "));
        (level.name(line), words)
    });
    let still = terms("These stay the same:", still.collect());
    let gaps = (!last.is_empty() && level.gaps()).then(|| {
        sentence(
            Telling::Note,
            "Where a picture has a gap there is no value: the number that went to the logarithm was not above zero.",
        )
    });
    let partials = (!last.is_empty() && level.partials()).then(|| {
        sentence(
            Telling::Note,
            "A picture of many rows has one for each partial, string by string, with the lowest partial at the foot. Each \
             fainter shade is half as strong as the one before. The picture does not tell above zero from below: in the \
             10 ms, the lowest rows are faint for a moment whenever their partial passes zero. A row that stays faint is a \
             partial that the stroke hardly moves.",
        )
    });
    view! { Div "diagram" [
        begins,
        gaps,
        partials,
        sentence(
            Telling::Note,
            "A wire at the left brings a value at once, and one at the right brings it a sample later.",
        ),
        view! { Div "lines" [drawn] },
        still,
    ] }
}

/// A line of the diagram for who does not see its wires.
fn hears_words<'a>(hears: impl Iterator<Item = (&'a str, Heard)>) -> String {
    let words: Vec<String> = hears
        .map(|(name, heard)| match heard {
            Heard::AtOnce => name.to_owned(),
            Heard::Later => format!("the last {name}"),
        })
        .collect();
    if words.is_empty() {
        String::new()
    } else {
        format!(". It hears {}.", words.join(", "))
    }
}

fn shown(place: &Place, line: Line, last: &[Greatest], key: &str, hears: &str) -> Page {
    let level = &place.level;
    let (name, word) = (level.name(line), level.word(line));
    let signal = level.signal(line);
    let own = |greatest: &&Greatest| Some(greatest.signal) == signal;
    let greatest = last.iter().find(own).map(|own| own.words.as_str());
    match line {
        Line::Box(at) => {
            let kind = match level.diagram.boxes[at].stands {
                Stands::Input(_) => "input",
                Stands::Output(_) => "output",
                Stands::Here | Stands::Call(_) => "here",
            };
            el(Tag::Div)
                .set(Class, "box")
                .set(Data("kind"), kind)
                .child(parts(key, name, word, greatest, signal))
                .child(heard_only(hears))
                .node()
        }
        Line::Call(_) => {
            let shows = Shows::drawn(
                format!("Open {name}: {word}{hears}"),
                parts(key, name, word, greatest, signal),
            );
            view! { Div "box call" [button(shows, Go::Link(place.beyond(name)))] }
        }
    }
}

/// The name with what it is, its greatest value, and the place where the script draws the signal.
fn parts<M>(
    key: &str,
    name: &str,
    word: &str,
    greatest: Option<&str>,
    signal: Option<Signal>,
) -> Vec<Node<M>> {
    let head = view! { Span "head" [
        view! { Code "name" [name] },
        greatest.map(|greatest| view! { Span "greatest" [greatest] }),
        view! { Span "word" [word] },
    ] };
    let picture = signal.map(|signal| picture(key, signal));
    std::iter::once(head).chain(picture).collect()
}

/// Where the script draws the signal.
fn picture<M>(key: &str, signal: Signal) -> Node<M> {
    let props = serde_json::to_string(&signal).unwrap_or_default();
    let (kind, shape) = match signal.shape() {
        Shape::Lines(1) => ("lines", "line"),
        Shape::Lines(_) => ("lines", "lines"),
        Shape::Partials => ("partials", "partials"),
    };
    view! { Span "signal" {Data("shape") => shape} [foreign(kind, key, props)] }
}
