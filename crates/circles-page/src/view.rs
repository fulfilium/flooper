//! What a person sees: the circles, which share the room; the line, which names the one that has the focus and has all that can
//! be done with it; and what the person plays.
//!
//! All of it is a function of the circles at the sample that is heard. The line and what stands under it keep their places.

use circles::length::{Cycle, Length};
use circles::set::{
    Cell, Circle, Clock, Deed, Hands, Heard, Last, Loudness, Nth, Press, Set, cleared,
};
use circles::start::Start;
use components::{
    Can, Chosen, Disclosure, Go, Keys, Offers, Shows, Telling, Verb, button, button_waiting,
    choice, link, offers, sentence,
};
use hands::{keys, octaves};
use viewtree::Attr::{AriaLabel, Class, Data, Role};
use viewtree::Stroke::{Char, Down, Enter, Escape, Left, Right, Up};
use viewtree::node::{Handler, el, foreign};
use viewtree::{Moment, Node, Tag, When, view};

use crate::app::{Lack, Model, Msg, Plays, Sound, Way, hash, records};
use crate::pictures::{self, Piece, Ring, Turn};

type Page = Node<Msg>;
/// A drawing, which nothing can press.
type Drawing = Node<viewtree::node::Never>;

/// A drawing that says what a press does.
#[derive(Clone, Copy)]
enum Sign {
    Dot,
    Square,
    Pause,
    Triangle,
}

impl Sign {
    fn drawn(self) -> Drawing {
        let sign = match self {
            Sign::Dot => "dot",
            Sign::Square => "square",
            Sign::Pause => "pause",
            Sign::Triangle => "triangle",
        };
        view! { Span "sign" {Data("sign") => sign} }
    }
}

/// An action that has a button on the page, with its words and its sign. A [`Verb`] tells its words to nobody.
#[derive(Clone, Copy)]
struct Act {
    words: &'static str,
    /// The one that the circle shows while a press on it does the same.
    sign: Option<Sign>,
    verb: Verb,
}

const fn act(words: &'static str, sign: Option<Sign>, verb: Verb) -> Act {
    Act { words, sign, verb }
}

const RECORD: Act = act(
    "Record",
    Some(Sign::Dot),
    Verb::new("Record", &[Char(' '), Enter]),
);
const DONE: Act = act(
    "Done",
    Some(Sign::Square),
    Verb::new("Done", &[Char(' '), Enter]),
);
const THROW_AWAY: Act = act("Throw away", None, Verb::new("Throw away", &[Escape]));
const SILENCE: Act = act(
    "Silence",
    Some(Sign::Pause),
    Verb::new("Silence", &[Char(' '), Enter]),
);
const PLAY: Act = act(
    "Play",
    Some(Sign::Triangle),
    Verb::new("Play", &[Char(' '), Enter]),
);
const LAYER: Act = act("Add a layer", None, Verb::new("Add a layer", &[Char('r')]));
const SOFTER: Act = act(
    "Softer",
    None,
    Verb::new("Softer", &[Char('-')]).repeating(),
);
const LOUDER: Act = act(
    "Louder",
    None,
    Verb::new("Louder", &[Char('+'), Char('=')]).repeating(),
);
// Not `z`, which is a key of the strings where the keyboard is German or French.
const UNDO: Act = act("Undo layer", None, Verb::new("Undo layer", &[Char('b')]));
const REDO: Act = act("Redo layer", None, Verb::new("Redo layer", &[Char('b')]));
const CLEAR: Act = act("Clear", None, Verb::new("Clear", &[Char('x')]));
const BRING_BACK: Act = act("Bring back", None, Verb::new("Bring back", &[Char('b')]));
const STOP: Act = act("Stop all", None, Verb::new("Stop all", &[Char('p')]));
const PLAY_AGAIN: Act = act("Play again", None, Verb::new("Play again", &[Char('p')]));
const BEFORE: Verb = Verb::new("The circle before", &[Left]).repeating();
const AFTER: Verb = Verb::new("The circle after", &[Right]).repeating();
const ABOVE: Verb = Verb::new("The circle above", &[Up]).repeating();
const BELOW: Verb = Verb::new("The circle below", &[Down]).repeating();

/// What the focused circle is, and what can be done with it now.
struct Here {
    words: String,
    offers: Offers<Msg>,
}

/// A circle, as the page draws it.
struct Does {
    state: &'static str,
    name: String,
    press: OnPress,
}

/// What a press on a circle does, and the sign that says so.
enum OnPress {
    Does(Sign, Press),
    Nothing,
}

fn does(nth: Nth, press: Press) -> Can<Msg> {
    Can::Now(on(nth, press))
}

/// A press that is for a circle.
fn on(nth: Nth, press: Press) -> Handler<Moment, Msg> {
    Handler::new((nth, press), |(nth, press), moment| {
        Msg::On(nth, press, moment)
    })
}

fn number(nth: Nth) -> u16 {
    u16::from(nth.0) + 1
}

impl Model {
    fn circle(&self, nth: Nth) -> Option<&Circle> {
        match self.now.cells().get(usize::from(nth.0))? {
            Cell::Circle(circle) => Some(circle),
            Cell::Cleared(..) | Cell::Free => None,
        }
    }

    fn clock(&self) -> Clock {
        match self.now.set {
            Set::Together { clock, .. } => clock,
            Set::Blank | Set::First { .. } => Clock::Stopped,
        }
    }

    /// Whether the circle is heard.
    fn heard(&self, circle: &Circle) -> Heard {
        match self.clock() {
            Clock::Stopped => Heard::Off,
            Clock::Going { .. } => circle.heard,
        }
    }

    /// What the line says of the circle that has the focus.
    fn here(&self) -> Here {
        let nth = self.focus;
        let name = number(nth);
        if records(&self.now).is_some() {
            let words = match (self.now.hands(), &self.sound) {
                (_, Sound::Begins(_)) => "The sound begins".to_owned(),
                (Hands::Layer { .. }, _) => format!("Recording a layer on circle {name}"),
                (Hands::New { .. } | Hands::Free, _) => format!("Recording circle {name}"),
            };
            let offers = match self.sound {
                // What ended now would end where it began.
                Sound::Begins(_) => offers![],
                Sound::Silent | Sound::Plays(_) | Sound::Broke => offers![
                    DONE.verb => does(nth, Press::Finish),
                    THROW_AWAY.verb => does(nth, Press::Drop),
                ],
            };
            return Here { words, offers };
        }
        let Some(circle) = self.circle(nth) else {
            let back = cleared(self.now.cells());
            let bring = back.map_or_else(
                || offers![],
                |back| offers![BRING_BACK.verb => does(back, Press::One(back, Deed::Restore))],
            );
            return match self.now.longest() {
                Some(_) => Here {
                    words: "Empty circle".to_owned(),
                    offers: offers![RECORD.verb => does(nth, Press::New)].then(bring),
                },
                None => Here {
                    words: "No room for another circle. Clear one to make room.".to_owned(),
                    offers: bring,
                },
            };
        };
        let one = |deed| does(nth, Press::One(nth, deed));
        let none = || offers![];
        let (says, switch) = match self.heard(circle) {
            Heard::On => ("plays", offers![SILENCE.verb => one(Deed::Switch)]),
            Heard::Off => ("is silent", offers![PLAY.verb => one(Deed::Switch)]),
        };
        let loud = 10 * circle.loudness.tenths();
        // What is added goes to what is heard.
        let layer = match (self.heard(circle), self.now.layer()) {
            (Heard::On, Some(_)) => offers![LAYER.verb => one(Deed::Layer)],
            (Heard::On, None) | (Heard::Off, _) => none(),
        };
        let loudness = |verb: fn(Can<Msg>) -> Offers<Msg>, to: Option<Loudness>| {
            to.map_or_else(none, |to| verb(one(Deed::Loudness(to))))
        };
        let undo = match circle.last {
            Last::Nothing => none(),
            Last::Layer(_) => offers![UNDO.verb => one(Deed::Undo)],
            Last::Undone(_) => offers![REDO.verb => one(Deed::PutBack)],
        };
        Here {
            words: format!("Circle {name} {says} · {loud} %"),
            offers: switch
                .then(layer)
                .then(undo)
                .then(loudness(
                    |can| offers![SOFTER.verb => can],
                    circle.loudness.softer(),
                ))
                .then(loudness(
                    |can| offers![LOUDER.verb => can],
                    circle.loudness.louder(),
                ))
                .then(offers![CLEAR.verb => one(Deed::Clear)]),
        }
    }

    /// What can be done with all circles, and the ways to another one.
    fn around(&self) -> Offers<Msg> {
        let none = || offers![];
        let all = match self.clock() {
            _ if self.now.none() => none(),
            Clock::Stopped => offers![PLAY_AGAIN.verb => all(Press::Play)],
            Clock::Going { .. } => offers![STOP.verb => all(Press::Stop)],
        };
        if records(&self.now).is_some() {
            return none();
        }
        let way = |way, offer: fn(Can<Msg>) -> Offers<Msg>| {
            let there = self.toward(way);
            there.map_or_else(none, |nth| offer(Can::now(Msg::Focus(nth))))
        };
        let places = self.places();
        let digit = |n| {
            if places.contains(&Nth(n)) {
                Can::now(Msg::Focus(Nth(n)))
            } else {
                Can::not("There is no circle of this number.")
            }
        };
        all.then(way(Way::Before, |can| offers![BEFORE => can]))
            .then(way(Way::After, |can| offers![AFTER => can]))
            .then(way(Way::Above, |can| offers![ABOVE => can]))
            .then(way(Way::Below, |can| offers![BELOW => can]))
            .then(offers![
                Verb::new("Circle 1", &[Char('1')]) => digit(0),
                Verb::new("Circle 2", &[Char('2')]) => digit(1),
                Verb::new("Circle 3", &[Char('3')]) => digit(2),
                Verb::new("Circle 4", &[Char('4')]) => digit(3),
                Verb::new("Circle 5", &[Char('5')]) => digit(4),
                Verb::new("Circle 6", &[Char('6')]) => digit(5),
                Verb::new("Circle 7", &[Char('7')]) => digit(6),
                Verb::new("Circle 8", &[Char('8')]) => digit(7),
                Verb::new("Circle 9", &[Char('9')]) => digit(8),
            ])
    }

    fn does(&self, nth: Nth) -> Does {
        let name = number(nth);
        match (records(&self.now), self.circle(nth), &self.sound) {
            (Some(on), _, Sound::Begins(_)) if on == nth => Does {
                state: "records",
                name: "The sound begins".to_owned(),
                press: OnPress::Nothing,
            },
            (Some(on), _, _) if on == nth => Does {
                state: "records",
                name: format!("Finish circle {name}"),
                press: OnPress::Does(Sign::Square, Press::Finish),
            },
            (_, Some(circle), _) => {
                let (state, sign, does) = match self.heard(circle) {
                    Heard::On => ("plays", Sign::Pause, "Silence"),
                    Heard::Off => ("silent", Sign::Triangle, "Play"),
                };
                Does {
                    state,
                    name: format!("{does} circle {name}"),
                    press: OnPress::Does(sign, Press::One(nth, Deed::Switch)),
                }
            }
            (None, None, _) if self.now.longest().is_some() => Does {
                state: "empty",
                name: "Record a new circle".to_owned(),
                press: OnPress::Does(Sign::Dot, Press::New),
            },
            (_, None, _) => Does {
                state: "waits",
                name: "No new circle now".to_owned(),
                press: OnPress::Nothing,
            },
        }
    }

    /// The ring of a circle. Its top is where all circles began, so the hands of circles of one length go together.
    fn ring(&self, nth: Nth) -> Option<Ring> {
        let ring = |turn, loud, under, last| Ring {
            start: self.start as usize,
            turn,
            loud,
            under,
            last,
        };
        let (cycle, clock) = match &self.now.set {
            Set::Blank => return None,
            Set::First { from } => {
                let comes = pictures::Last::Comes {
                    since: *from,
                    place: 0,
                };
                return Some(ring(Turn::Grows { from: *from }, 1.0, vec![], comes));
            }
            Set::Together { cycle, clock, .. } => (*cycle, *clock),
        };
        match clock {
            Clock::Going {
                origin,
                hands:
                    Hands::New {
                        nth: on,
                        from,
                        longest,
                    },
            } if on == nth => {
                let len = Length::of(cycle, self.at - from, longest).samples(cycle);
                let comes = pictures::Last::Comes {
                    since: from,
                    place: (from - origin).rem_euclid(len),
                };
                Some(ring(Turn::Goes { origin, len }, 1.0, vec![], comes))
            }
            Clock::Going { .. } | Clock::Stopped => {
                let circle = self.circle(nth)?;
                Some(self.kept(nth, circle, (cycle, clock), ring))
            }
        }
    }

    fn kept(
        &self,
        nth: Nth,
        circle: &Circle,
        (cycle, clock): (Cycle, Clock),
        ring: impl Fn(Turn, f32, Vec<Piece>, pictures::Last) -> Ring,
    ) -> Ring {
        let len = circle.length.samples(cycle);
        let turn = match clock {
            Clock::Stopped => Turn::Stands { len },
            Clock::Going { origin, .. } => Turn::Goes { origin, len },
        };
        let (under, last) = circle.takes();
        let under = under.map(Piece::of);
        let loud = circle.loudness.share();
        match self.now.adding() {
            // The layer that was the last is one of the others now.
            Some((on, take)) if on == nth => {
                let last = pictures::Last::Comes {
                    since: take.since,
                    place: take.place,
                };
                ring(
                    turn,
                    loud,
                    under.chain(circle.takes().1.map(Piece::of)).collect(),
                    last,
                )
            }
            _ => {
                let last = last.map_or(pictures::Last::Nothing, |last| {
                    pictures::Last::Kept(Piece::of(last))
                });
                ring(turn, loud, under.collect(), last)
            }
        }
    }

    /// A circle on the page. Its place and its size are `room.ts`'s.
    fn cell(&self, nth: Nth) -> (String, Page) {
        let does = self.does(nth);
        let (sign, press) = match (&self.sound, does.press) {
            (Sound::Broke, _) | (_, OnPress::Nothing) => (None, None),
            (_, OnPress::Does(sign, press)) => (Some(sign.drawn()), Some(press)),
        };
        let props = self
            .ring(nth)
            .and_then(|ring| serde_json::to_string(&ring).ok());
        let ring = props.map(|props| foreign("ring", "ring", props));
        let named = self.circle(nth).is_some() || records(&self.now) == Some(nth);
        let name = named.then(|| number(nth).to_string());
        let shown = Shows::drawn(
            does.name,
            vec![view! { Span "middle" [
                sign,
                name.map(|name| view! { Span "number" [name] }),
            ] }],
        );
        let press = match press {
            None => button_waiting(shown),
            Some(press) => button(shown, Go::Press(When::Down, on(nth, press))),
        };
        let cell = el(Tag::Div)
            .set(Class, "cell")
            .set(Data("cell"), does.state)
            .set(
                Data("focus"),
                if nth == self.focus {
                    "here"
                } else {
                    "elsewhere"
                },
            )
            .child(view! { Div "round" [ring] })
            .child(press)
            .node();
        (format!("circle {}", nth.0), cell)
    }
}

/// A press that is for all circles.
fn all(press: Press) -> Can<Msg> {
    Can::Now(Handler::new(press, Msg::Press))
}

/// The first key of what has these words, where it can be done now.
fn key(keys: &Keys<Msg>, words: &str) -> Option<Drawing> {
    let rows = keys.rows();
    let row = rows.iter().find(|row| row.words == words)?;
    let key = row.keys.first()?.first()?;
    Some(view! { Span "key" [key.keycap()] })
}

/// The action with its key on a button, where it can be done now.
fn offered(keys: &Keys<Msg>, Act { words, sign, verb }: Act) -> Option<Page> {
    let key = key(keys, words)?;
    let sign = sign.map(Sign::drawn);
    let shown = view! { Span "does" [sign, view! { Span [words] }, key] };
    keys.button_as(verb, Shows::drawn(words, vec![shown]), When::Down)
}

pub fn page(model: &Model) -> Page {
    let here = model.here();
    let verbs = match model.sound {
        Sound::Silent | Sound::Begins(_) | Sound::Plays(_) => here.offers.then(model.around()),
        Sound::Broke => offers![],
    };
    let keys = model.keyboard.over(verbs, Msg::Keys);
    let shown = |verb| offered(&keys, verb);
    let words = match model.sound {
        Sound::Silent | Sound::Begins(_) | Sound::Plays(_) => here.words,
        Sound::Broke => "The sound ended. Open this page again.".to_owned(),
    };
    let cells: Vec<(String, Page)> = model
        .places()
        .into_iter()
        .map(|nth| model.cell(nth))
        .collect();
    // A way says which circle it comes to.
    let way = |way, verb, name: &'static str| {
        let to = model.toward(way).map(|nth| match model.circle(nth) {
            Some(_) => view! { Span [number(nth).to_string()] },
            None => view! { Span ["New"] },
        });
        let signs = match way {
            Way::Before => [Some(view! { Span ["‹"] }), to, key(&keys, name)],
            Way::After | Way::Above | Way::Below => {
                [key(&keys, name), to, Some(view! { Span ["›"] })]
            }
        };
        let shown = view! { Span "way" [signs.into_iter().flatten().collect::<Vec<_>>()] };
        let way = keys.button_as(verb, Shows::drawn(name, vec![shown]), When::Down);
        view! { Div "to" [way] }
    };
    let about = view! { Div "about" [
        way(Way::Before, BEFORE, "The circle before"),
        view! { Span "words" {Role => "status"} [words] },
        way(Way::After, AFTER, "The circle after"),
    ] };
    // An action stands in its own place of six, whatever else there is to do.
    let places: [&[Act]; 6] = [
        &[RECORD, DONE, SILENCE, PLAY],
        &[LAYER],
        &[UNDO, REDO, BRING_BACK],
        &[SOFTER],
        &[LOUDER],
        &[CLEAR, THROW_AWAY],
    ];
    let does = places.map(|acts| {
        let act = acts.iter().find_map(|act| shown(*act));
        view! { Div "to" [act] }
    });
    let does = view! { Div "can" [does.into_iter().collect::<Vec<_>>()] };
    let instrument = match model.sound {
        Sound::Silent | Sound::Begins(_) | Sound::Plays(_) => plays(model),
        // It keeps its room, so the line stands where it was.
        Sound::Broke => view! { Div "instrument" [] },
    };
    let stage = el(Tag::Div)
        .set(Class, "stage")
        .child(view! { Div "head" [
            view! { Span "title" ["Many circles"] },
            [STOP, PLAY_AGAIN].map(shown).into_iter().flatten().collect::<Vec<_>>(),
        ] })
        .child(
            el(Tag::Div)
                .set(Class, "cells")
                .set(Role, "group")
                .set(AriaLabel, "Circles")
                .named(cells)
                .node(),
        )
        .child(
            view! { Div "acts" {Role => "group", AriaLabel => "The chosen circle"} [about, does] },
        )
        .child(keys.said())
        .child(instrument)
        .node();
    keys.hears(el(Tag::Div).set(Class, "looper circles").set(Role, "main"))
        .child(stage)
        .child(trial(model))
        .node()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hand {
    Strings,
    Microphone,
}

/// What the person plays.
fn plays(model: &Model) -> Page {
    let (hand, note) = match model.plays {
        Plays::Strings => (Hand::Strings, None),
        Plays::Asks => (
            Hand::Microphone,
            Some("Your browser asks for the microphone."),
        ),
        Plays::Microphone => (
            Hand::Microphone,
            Some("Sing or play. Use headphones, or the circles are recorded too."),
        ),
        Plays::Lacks(Lack::Refused) => (
            Hand::Strings,
            Some("No microphone. Allow it beside the page’s address."),
        ),
        Plays::Lacks(Lack::Missing) => (Hand::Strings, Some("No microphone was found.")),
        Plays::Lacks(Lack::Apart) => (
            Hand::Strings,
            Some("The microphone does not fit this browser. Try another."),
        ),
        Plays::Lacks(Lack::Unplugged) => (Hand::Strings, Some("The microphone is gone.")),
    };
    let hands = [
        (Hand::Strings, "Strings".into()),
        (Hand::Microphone, "Microphone".into()),
    ];
    let choice = choice(
        "What you play",
        &Chosen::Required(hand),
        hands,
        |hand| match hand {
            Hand::Strings => Go::Act(Msg::Strings),
            Hand::Microphone => Go::Act(Msg::Microphone),
        },
    );
    let strings = match hand {
        Hand::Strings => Some(keys(
            model.octave,
            Some(octaves(
                Handler::new((), |(), _| Msg::Lower),
                Handler::new((), |(), _| Msg::Higher),
            )),
        )),
        Hand::Microphone => None,
    };
    view! { Div "instrument" [
        choice,
        view! { P "note" {Role => "status"} [note] },
        strings,
    ] }
}

/// What the trial has beside the looper.
fn trial(model: &Model) -> Page {
    let starts = Start::ALL.map(|start| {
        let words = match start {
            Start::Nothing => "0",
            Start::Two => "2",
            Start::Five => "5",
            Start::Twelve => "12",
            Start::Thirty => "30",
            Start::AlmostFull => "Almost full",
        };
        (start, words.into())
    });
    Disclosure::new("For the trial", model.trial, "trial").drawn("trial", Msg::Trial, || {
        vec![
            sentence(
                Telling::Read,
                "This page plays what is in a design note. It keeps nothing.",
            ),
            sentence(
                Telling::Note,
                "How many circles a made band has recorded already",
            ),
            choice(
                "How many circles a made band has recorded already",
                &Chosen::Required(model.start),
                starts,
                |start| Go::Link(format!("#{}", hash(*start))),
            ),
            sentence(Telling::Note, link("The looper", "../")),
        ]
    })
}
