//! What a person sees: the circles, which share the room; the line, which names the one that has the focus and has all that can
//! be done with it; and what the person plays.
//!
//! All of it is a function of the circles at the sample that is heard. The line and what stands under it keep their places.
//!
//! A circle that has circles in it can be opened, and then the page shows what is in it in place of all circles.

use circles::Sample;
use circles::circle::{Away, Circle, Inner, Last, Level, Loudness, Mute, Part, Steps, Take, nths};
use circles::length::{Cycle, Length};
use circles::set::{Cell, Clock, Deed, Hands, Nth, Press, Set, Switch, cleared};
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

use crate::app::{Lack, Model, Msg, Plays, Sound, View, Way, hash, records};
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
    /// The words on its button where they name the circles that it moves.
    names: Option<fn(&[Nth]) -> String>,
}

const fn act(words: &'static str, sign: Option<Sign>, verb: Verb) -> Act {
    Act {
        words,
        sign,
        verb,
        names: None,
    }
}

/// An action whose button says which circles it moves.
const fn naming(act: Act, names: fn(&[Nth]) -> String) -> Act {
    Act {
        names: Some(names),
        ..act
    }
}

/// "Take 1 out". More numbers than one do not fit on a button.
fn take_out(moved: &[Nth]) -> String {
    match moved {
        [only] => format!("Take {} out", number(*only)),
        _ => "Take them out".to_owned(),
    }
}

fn put_in(moved: &[Nth]) -> String {
    match moved {
        [only] => format!("Put {} in", number(*only)),
        _ => "Put them in".to_owned(),
    }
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
const TAKE_OUT: Act = naming(
    act("Take out", None, Verb::new("Take out", &[Char('b')])),
    take_out,
);
const PUT_IN: Act = naming(
    act("Put in", None, Verb::new("Put in", &[Char('b')])),
    put_in,
);
const CLEAR: Act = act("Clear", None, Verb::new("Clear", &[Char('x')]));
const BRING_BACK: Act = act("Bring back", None, Verb::new("Bring back", &[Char('b')]));
const STOP: Act = act("Stop all", None, Verb::new("Stop all", &[Char('p')]));
const PLAY_AGAIN: Act = act("Play again", None, Verb::new("Play again", &[Char('p')]));
const OPEN: Verb = Verb::new("Open", &[Char('o')]);
const LEAVE: Verb = Verb::new("All circles", &[Escape]);
const TAP: Act = act(
    "Record the taps again",
    Some(Sign::Dot),
    Verb::new("Record the taps again", &[Char(' '), Enter, Char('r')]),
);
const OLD_TAPS: Act = act("Old taps", None, Verb::new("Old taps", &[Char('b')]));
const NEW_TAPS: Act = act("New taps", None, Verb::new("New taps", &[Char('b')]));
const BEFORE: Verb = Verb::new("The circle before", &[Left]).repeating();
const AFTER: Verb = Verb::new("The circle after", &[Right]).repeating();
const ABOVE: Verb = Verb::new("The circle above", &[Up]).repeating();
const BELOW: Verb = Verb::new("The circle below", &[Down]).repeating();

/// What the focused circle is, and what can be done with it now.
struct Here {
    words: String,
    more: More,
    offers: Offers<Msg>,
}

/// What the line says under its words.
enum More {
    Nothing,
    Says(String),
    /// The way into a circle, with the numbers of the circles in it.
    Opens(String),
}

/// What is drawn on a disc beside what a press does.
struct Drawn {
    /// The circle that has the focus after a press here.
    of_press: Nth,
    number: Option<Nth>,
    of: Of,
    focus: &'static str,
    ring: Option<Ring>,
}

/// What a circle has to do with another, said under its number.
enum Of {
    Itself,
    /// It has these circles in it.
    Has(Vec<Nth>),
    /// It is silent, and this circle has it.
    In(Nth),
    /// It has these in it and is silent inside that one.
    HasIn(Vec<Nth>, Nth),
    /// It was pressed while this one is recorded, and goes into it.
    Into(Nth),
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

/// The numbers, as one says them: "1", "1 and 3", "1, 2 and 3".
fn numbers(of: &[Nth]) -> String {
    let all: Vec<String> = of.iter().map(|nth| number(*nth).to_string()).collect();
    match all.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

impl Model {
    fn circle(&self, nth: Nth) -> Option<&Circle> {
        match self.now.cells().get(usize::from(nth.0))? {
            Cell::Circle(circle, _) => Some(circle),
            Cell::Cleared(..) | Cell::Free => None,
        }
    }

    /// The circles in the circle, and the time in which they were pressed.
    #[must_use]
    pub fn inside(&self, nth: Nth) -> Option<(&Take, &[Inner])> {
        self.circle(nth)?.made.inner()
    }

    /// The first circle that has this one in it.
    fn holds(&self, nth: Nth) -> Option<Nth> {
        let mut cells = (0..).map(Nth).zip(self.now.cells());
        cells.find_map(|(by, _)| {
            let (_, inner) = self.inside(by)?;
            inner.iter().any(|inner| inner.nth == nth).then_some(by)
        })
    }

    fn clock(&self) -> &Clock {
        match &self.now.set {
            Set::Together { clock, .. } => clock,
            Set::Blank | Set::First { .. } => &Clock::Stopped,
        }
    }

    /// Whether the circle is heard.
    fn heard(&self, nth: Nth) -> bool {
        let switch = match self.now.cells().get(usize::from(nth.0)) {
            Some(Cell::Circle(_, switch)) => *switch,
            Some(Cell::Cleared(..) | Cell::Free) | None => return false,
        };
        match (self.clock(), switch) {
            (Clock::Stopped, _) | (Clock::Going { .. }, Switch::Off) => false,
            (Clock::Going { .. }, Switch::On | Switch::Until(_)) => true,
        }
    }

    /// The circles that were pressed into the one that is recorded, and that one.
    fn pressed(&self) -> (Option<Nth>, &[Nth]) {
        match self.now.hands() {
            Hands::New { nth, pressed, .. } => (Some(*nth), pressed),
            Hands::Free | Hands::Layer { .. } | Hands::Taps { .. } => (None, &[]),
        }
    }

    fn of(&self, nth: Nth) -> Of {
        if let (Some(into), pressed) = self.pressed()
            && pressed.contains(&nth)
        {
            return Of::Into(into);
        }
        let within = self.holds(nth).filter(|_| !self.heard(nth));
        match (self.inside(nth), within) {
            (Some((_, inner)), Some(by)) => Of::HasIn(nths(inner), by),
            (Some((_, inner)), None) => Of::Has(nths(inner)),
            (None, Some(by)) => Of::In(by),
            (None, None) => Of::Itself,
        }
    }

    /// The circles that went into the one that has the focus as the last thing, or can go back into it.
    fn taken(&self) -> Vec<Nth> {
        match self.circle(self.focus).map(|circle| &circle.made.last) {
            Some(Last::Kept(Part::Circles(_, inner)) | Last::Undone(Part::Circles(_, inner))) => {
                nths(inner)
            }
            Some(
                Last::Nothing
                | Last::Tapped(..)
                | Last::Kept(Part::Played(_))
                | Last::Undone(Part::Played(_)),
            )
            | None => Vec::new(),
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
                (Hands::New { .. } | Hands::Free | Hands::Taps { .. }, _) => {
                    format!("Recording circle {name}")
                }
            };
            let (_, pressed) = self.pressed();
            let more = if pressed.is_empty() {
                More::Nothing
            } else {
                More::Says(format!("with {}", numbers(pressed)))
            };
            let offers = match self.sound {
                // What ended now would end where it began.
                Sound::Begins(_) => offers![],
                Sound::Silent | Sound::Plays(_) | Sound::Broke => offers![
                    DONE.verb => does(nth, Press::Finish),
                    THROW_AWAY.verb => does(nth, Press::Drop),
                ],
            };
            return Here {
                words,
                more,
                offers,
            };
        }
        let Some(circle) = self.circle(nth) else {
            let back = cleared(self.now.cells());
            let bring = back.map_or_else(
                || offers![],
                |back| offers![BRING_BACK.verb => does(back, Press::One(back, Deed::Restore))],
            );
            let (words, offers) = match self.now.longest() {
                Some(_) => (
                    "Empty circle",
                    offers![RECORD.verb => does(nth, Press::New)].then(bring),
                ),
                None => ("No room for another circle. Clear one to make room.", bring),
            };
            return Here {
                words: words.to_owned(),
                more: More::Nothing,
                offers,
            };
        };
        let one = |deed| does(nth, Press::One(nth, deed));
        let none = || offers![];
        let heard = self.heard(nth);
        let (says, switch) = if heard {
            ("plays", offers![SILENCE.verb => one(Deed::Switch)])
        } else {
            ("is silent", offers![PLAY.verb => one(Deed::Switch)])
        };
        let loud = 10 * circle.loudness.tenths();
        // What is added goes to what is heard.
        let layer = match (heard, self.now.layer()) {
            (true, Some(_)) => offers![LAYER.verb => one(Deed::Layer)],
            (true, None) | (false, _) => none(),
        };
        let loudness = |verb: fn(Can<Msg>) -> Offers<Msg>, to: Option<Loudness>| {
            to.map_or_else(none, |to| verb(one(Deed::Loudness(to))))
        };
        let back = || one(Deed::Undo);
        let again = || one(Deed::PutBack);
        let undo = match &circle.made.last {
            Last::Nothing => none(),
            Last::Kept(Part::Circles(..)) => offers![TAKE_OUT.verb => back()],
            Last::Undone(Part::Circles(..)) => offers![PUT_IN.verb => again()],
            Last::Tapped(Away::Old, ..) => offers![OLD_TAPS.verb => back()],
            Last::Tapped(Away::New, ..) => offers![NEW_TAPS.verb => again()],
            Last::Kept(Part::Played(_)) => offers![UNDO.verb => back()],
            Last::Undone(Part::Played(_)) => offers![REDO.verb => again()],
        };
        let (more, open) = match self.of(nth) {
            Of::Has(has) | Of::HasIn(has, _) => (
                More::Opens(numbers(&has)),
                offers![OPEN => Can::now(Msg::Open(nth))],
            ),
            Of::In(by) => (More::Says(format!("in circle {}", number(by))), none()),
            Of::Itself | Of::Into(_) => (More::Nothing, none()),
        };
        Here {
            words: format!("Circle {name} {says} · {loud} %"),
            more,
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
                .then(offers![CLEAR.verb => one(Deed::Clear)])
                .then(open),
        }
    }

    /// What the line says of the circle that is open, and what can be done inside it.
    fn within(&self, nth: Nth) -> Here {
        let name = number(nth);
        let leave = offers![LEAVE => Can::Now(Handler::new((), |(), moment| Msg::Leave(moment)))];
        if let Hands::Taps { .. } = self.now.hands() {
            return Here {
                words: format!("Tap circle {name}’s circles"),
                more: More::Says("It goes round once".to_owned()),
                offers: offers![THROW_AWAY.verb => does(nth, Press::Drop)],
            };
        }
        let one = |deed| does(nth, Press::One(nth, deed));
        let inner = self.inside(nth).map_or(&[][..], |(_, inner)| inner);
        let taps = match self.circle(nth).map(|circle| &circle.made.last) {
            Some(Last::Tapped(Away::Old, ..)) => offers![OLD_TAPS.verb => one(Deed::Undo)],
            Some(Last::Tapped(Away::New, ..)) => offers![NEW_TAPS.verb => one(Deed::PutBack)],
            Some(Last::Nothing | Last::Kept(_) | Last::Undone(_)) | None => offers![],
        };
        let digit = |n| {
            let part = (0..).zip(inner).find(|(_, inner)| inner.nth == Nth(n));
            part.map_or_else(
                || Can::not("There is no circle of this number in it."),
                |(part, _)| does(nth, Press::Part(nth, part)),
            )
        };
        Here {
            words: format!("In circle {name}"),
            more: More::Says("A press silences a part of it".to_owned()),
            offers: offers![TAP.verb => one(Deed::Tap)]
                .then(taps)
                .then(leave)
                .then(numbered(digit)),
        }
    }

    /// "Stop all" or "Play again".
    fn all(&self) -> Offers<Msg> {
        match self.clock() {
            _ if self.now.none() => offers![],
            Clock::Stopped => offers![PLAY_AGAIN.verb => all(Press::Play)],
            Clock::Going { .. } => offers![STOP.verb => all(Press::Stop)],
        }
    }

    /// What can be done with all circles, and the ways to another one.
    fn around(&self) -> Offers<Msg> {
        let none = || offers![];
        let all = self.all();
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
            .then(numbered(digit))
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
            (_, Some(_), _) => {
                let (state, sign, does) = if self.heard(nth) {
                    ("plays", Sign::Pause, "Silence")
                } else {
                    ("silent", Sign::Triangle, "Play")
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

    /// A ring of this circle's turn: its top is where all circles began, so the hands of circles of one length go
    /// together.
    fn ring_of(&self, turn: Turn, loud: f32, under: Vec<Piece>, last: pictures::Last) -> Ring {
        Ring {
            start: self.start as usize,
            turn,
            loud,
            under,
            last,
        }
    }

    /// The turn of a circle of `len` samples.
    fn turn(&self, len: Sample) -> Turn {
        match self.clock() {
            Clock::Stopped => Turn::Stands { len },
            &Clock::Going { origin, .. } => Turn::Goes { origin, len },
        }
    }

    fn ring(&self, nth: Nth) -> Option<Ring> {
        let (cycle, clock) = match &self.now.set {
            Set::Blank => return None,
            Set::First { from } => {
                let comes = pictures::Last::Comes {
                    since: *from,
                    place: 0,
                };
                return Some(self.ring_of(Turn::Grows { from: *from }, 1.0, vec![], comes));
            }
            Set::Together { cycle, clock, .. } => (*cycle, clock),
        };
        match clock {
            &Clock::Going {
                origin,
                hands:
                    Hands::New {
                        nth: on,
                        from,
                        longest,
                        ..
                    },
            } if on == nth => {
                let len = Length::of(cycle, self.at - from, longest).samples(cycle);
                let comes = pictures::Last::Comes {
                    since: from,
                    place: (from - origin).rem_euclid(len),
                };
                Some(self.ring_of(Turn::Goes { origin, len }, 1.0, vec![], comes))
            }
            Clock::Going { .. } | Clock::Stopped => Some(self.kept(nth, self.circle(nth)?, cycle)),
        }
    }

    fn kept(&self, nth: Nth, circle: &Circle, cycle: Cycle) -> Ring {
        let made = &circle.made;
        let len = made.length.samples(cycle);
        // What was added last is drawn apart, also where it is the circles in it.
        let last = match &made.last {
            Last::Kept(part) | Last::Tapped(_, part, _) => Some(part),
            Last::Nothing | Last::Undone(_) => None,
        };
        let mut under = vec![Piece::of(made.first, 1.0)];
        let mut keep = |take, loud| under.push(Piece::of(take, loud));
        for part in &made.under {
            part.stretches(len, cycle, &mut keep);
        }
        let mut added = vec![];
        if let Some(part) = last {
            part.stretches(len, cycle, &mut |take, loud| {
                added.push(Piece::of(take, loud));
            });
        }
        let last = match self.now.adding() {
            // The layer that was the last is one of the others now.
            Some((on, take)) if on == nth => {
                under.append(&mut added);
                pictures::Last::Comes {
                    since: take.since,
                    place: take.place,
                }
            }
            _ => pictures::Last::Kept(added),
        };
        self.ring_of(self.turn(len), circle.loudness.share(), under, last)
    }

    /// A circle on the page. Its place and its size are `room.ts`'s.
    fn cell(&self, nth: Nth) -> (String, Page) {
        let does = self.does(nth);
        let named = self.circle(nth).is_some() || records(&self.now) == Some(nth);
        let drawn = Drawn {
            of_press: nth,
            number: named.then_some(nth),
            of: self.of(nth),
            focus: if nth == self.focus {
                "here"
            } else {
                "elsewhere"
            },
            ring: self.ring(nth),
        };
        (format!("circle {}", nth.0), self.disc(does, drawn))
    }

    /// The parts of the circle that is open: the circles in it, and what the hands played.
    fn parts(&self, nth: Nth) -> Vec<(String, Page)> {
        let (Some(circle), Some((take, inner)), Set::Together { cycle, .. }) =
            (self.circle(nth), self.inside(nth), &self.now.set)
        else {
            return vec![];
        };
        let (cycle, made) = (*cycle, &circle.made);
        let len = made.length.samples(cycle);
        let turn = self.turn(len);
        let loud = circle.loudness.share();
        let taps = matches!(self.now.hands(), Hands::Taps { .. });
        let part = |(part, inner): (u8, &Inner)| {
            let mut pieces = vec![];
            // While the taps are recorded, how it was tapped before is not drawn.
            let mut keep = |take, loud| pieces.push(Piece::of(take, loud));
            let heard = match self.now.tapped(part) {
                Some(Level::Silent) => Mute::Silent,
                Some(Level::At(_)) => Mute::AsTapped,
                None => inner.mute,
            };
            if taps {
                // All of it, over the whole turn that the taps go round.
                let all = Inner {
                    steps: Steps {
                        first: Level::At(inner.loudness()),
                        then: vec![],
                    },
                    ..inner.clone()
                };
                let until = take.since + len;
                all.stretches(&Take { until, ..*take }, len, cycle, &mut keep);
            } else {
                match inner.mute {
                    Mute::AsTapped => inner.stretches(take, len, cycle, &mut keep),
                    Mute::Silent => {}
                }
            }
            let name = number(inner.nth);
            let (state, sign, does) = match heard {
                Mute::AsTapped => ("plays", Sign::Pause, "Silence"),
                Mute::Silent => ("silent", Sign::Triangle, "Play"),
            };
            let does = Does {
                state,
                name: format!("{does} the part of circle {name}"),
                press: OnPress::Does(sign, Press::Part(nth, part)),
            };
            let drawn = Drawn {
                of_press: nth,
                number: Some(inner.nth),
                of: inner
                    .made
                    .inner()
                    .map_or(Of::Itself, |(_, inner)| Of::Has(nths(inner))),
                focus: "elsewhere",
                ring: Some(self.ring_of(turn, loud, pieces, pictures::Last::Nothing)),
            };
            (format!("part {part}"), self.disc(does, drawn))
        };
        let mut hands = vec![Piece::of(made.first, 1.0)];
        for part in made.parts() {
            if let Part::Played(take) = part {
                hands.push(Piece::of(*take, 1.0));
            }
        }
        let played = Does {
            state: "played",
            name: "What you played".to_owned(),
            press: OnPress::Nothing,
        };
        let drawn = Drawn {
            of_press: nth,
            number: None,
            of: Of::Itself,
            focus: "elsewhere",
            ring: Some(self.ring_of(turn, loud, hands, pictures::Last::Nothing)),
        };
        let parts = (0..).zip(inner).map(part);
        parts
            .chain([("played".to_owned(), self.disc(played, drawn))])
            .collect()
    }

    fn disc(&self, does: Does, drawn: Drawn) -> Page {
        let words = matches!(does.press, OnPress::Nothing) && does.state == "played";
        let (sign, press) = match (&self.sound, does.press) {
            (Sound::Broke, _) | (_, OnPress::Nothing) => (None, None),
            (_, OnPress::Does(sign, press)) => (Some(sign.drawn()), Some(press)),
        };
        let props = drawn
            .ring
            .and_then(|ring| serde_json::to_string(&ring).ok());
        let ring = props.map(|props| foreign("ring", "ring", props));
        let name = drawn.number.map(|nth| number(nth).to_string());
        let has = |has: &[Nth]| {
            let ones = has.iter().map(|nth| {
                view! { Span "one" [number(*nth).to_string()] }
            });
            view! { Span "has" [ones.collect::<Vec<_>>()] }
        };
        let within = |by: Nth| view! { Span "of" [format!("in {}", number(by))] };
        let of = match drawn.of {
            Of::Itself => vec![],
            Of::Has(of) => vec![has(&of)],
            Of::In(by) => vec![within(by)],
            Of::HasIn(of, by) => vec![within(by), has(&of)],
            Of::Into(by) => vec![view! { Span "of" [format!("into {}", number(by))] }],
        };
        let middle = [sign, name.map(|name| view! { Span "number" [name] })]
            .into_iter()
            .flatten()
            .chain(of)
            .chain(words.then(|| view! { Span "of" ["played"] }));
        let shown = Shows::drawn(
            does.name,
            vec![view! { Span "middle" [middle.collect::<Vec<_>>()] }],
        );
        let nth = drawn.of_press;
        let press = match press {
            None => button_waiting(shown),
            Some(press) => button(shown, Go::Press(When::Down, on(nth, press))),
        };
        el(Tag::Div)
            .set(Class, "cell")
            .set(Data("cell"), does.state)
            .set(Data("focus"), drawn.focus)
            .child(view! { Div "round" [ring] })
            .child(press)
            .node()
    }
}

/// The keys "1" to "9", which stand for the circle of that number.
fn numbered(can: impl Fn(u8) -> Can<Msg>) -> Offers<Msg> {
    offers![
        Verb::new("Circle 1", &[Char('1')]) => can(0),
        Verb::new("Circle 2", &[Char('2')]) => can(1),
        Verb::new("Circle 3", &[Char('3')]) => can(2),
        Verb::new("Circle 4", &[Char('4')]) => can(3),
        Verb::new("Circle 5", &[Char('5')]) => can(4),
        Verb::new("Circle 6", &[Char('6')]) => can(5),
        Verb::new("Circle 7", &[Char('7')]) => can(6),
        Verb::new("Circle 8", &[Char('8')]) => can(7),
        Verb::new("Circle 9", &[Char('9')]) => can(8),
    ]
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

/// The action with its key on a button, where it can be done now. `moved` are the circles that
/// went into the focused one, or can go back into it.
fn offered(keys: &Keys<Msg>, act: Act, moved: &[Nth]) -> Option<Page> {
    let key = key(keys, act.words)?;
    let sign = act.sign.map(Sign::drawn);
    let words = act
        .names
        .map_or_else(|| act.words.to_owned(), |names| names(moved));
    let shown = view! { Span "does" [sign, view! { Span [words.clone()] }, key] };
    keys.button_as(act.verb, Shows::drawn(words, vec![shown]), When::Down)
}

/// The words of the line, and what stands under them, which can be the way into the circle.
fn said(words: String, more: More, keys: &Keys<Msg>) -> Page {
    let more = match more {
        More::Nothing => None,
        More::Says(says) => Some(view! { Span "more" [says] }),
        More::Opens(has) => {
            let shown = view! { Span "opens" [format!("Open · {has} ›"), key(keys, "Open")] };
            keys.button_as(OPEN, Shows::drawn("Open", vec![shown]), When::Down)
        }
    };
    view! { Div "says" [
        view! { Span "words" {Role => "status"} [words] },
        more,
    ] }
}

/// The line, between the ways to another circle. Inside a circle there is no other one to go to.
fn about(model: &Model, said: Page, keys: &Keys<Msg>) -> Page {
    // A way says which circle it comes to.
    let way = |way, verb, name: &'static str| {
        let to = model.toward(way).map(|nth| match model.circle(nth) {
            Some(_) => view! { Span [number(nth).to_string()] },
            None => view! { Span ["New"] },
        });
        let signs = match way {
            Way::Before => [Some(view! { Span ["‹"] }), to, key(keys, name)],
            Way::After | Way::Above | Way::Below => {
                [key(keys, name), to, Some(view! { Span ["›"] })]
            }
        };
        let shown = view! { Span "way" [signs.into_iter().flatten().collect::<Vec<_>>()] };
        let way = keys.button_as(verb, Shows::drawn(name, vec![shown]), When::Down);
        view! { Div "to" [way] }
    };
    let (before, after) = match model.view {
        View::All => (
            way(Way::Before, BEFORE, "The circle before"),
            way(Way::After, AFTER, "The circle after"),
        ),
        View::Inside(_) => (view! { Div "to" [] }, view! { Div "to" [] }),
    };
    view! { Div "about" [before, said, after] }
}

/// What can be done, each action in its place.
fn row(model: &Model, keys: &Keys<Msg>) -> Page {
    // An action stands in its own place, whatever else there is to do.
    let places: &[&[Act]] = match model.view {
        View::All => &[
            &[RECORD, DONE, SILENCE, PLAY],
            &[LAYER],
            &[UNDO, REDO, BRING_BACK, TAKE_OUT, PUT_IN, OLD_TAPS, NEW_TAPS],
            &[SOFTER],
            &[LOUDER],
            &[CLEAR, THROW_AWAY],
        ],
        // A press that comes just after the turn ended finds "Old taps" where "Throw away" was.
        View::Inside(_) => &[&[TAP], &[OLD_TAPS, NEW_TAPS, THROW_AWAY]],
    };
    let moved = model.taken();
    let does = places.iter().map(|acts| {
        let act = acts.iter().find_map(|act| offered(keys, *act, &moved));
        view! { Div "to" [act] }
    });
    let class = match model.view {
        View::All => "can",
        View::Inside(_) => "can inside",
    };
    el(Tag::Div)
        .set(Class, class)
        .child(does.collect::<Vec<_>>())
        .node()
}

pub fn page(model: &Model) -> Page {
    let here = match model.view {
        View::All => model.here(),
        View::Inside(nth) => model.within(nth),
    };
    let verbs = match model.sound {
        Sound::Silent | Sound::Begins(_) | Sound::Plays(_) => match model.view {
            View::All => here.offers.then(model.around()),
            View::Inside(_) => here.offers.then(model.all()),
        },
        Sound::Broke => offers![],
    };
    let keys = model.keyboard.over(verbs, Msg::Keys);
    let shown = |verb| offered(&keys, verb, &[]);
    let (words, more) = match model.sound {
        Sound::Silent | Sound::Begins(_) | Sound::Plays(_) => (here.words, here.more),
        Sound::Broke => (
            "The sound ended. Open this page again.".to_owned(),
            More::Nothing,
        ),
    };
    let cells: Vec<(String, Page)> = match model.view {
        View::All => model
            .places()
            .into_iter()
            .map(|nth| model.cell(nth))
            .collect(),
        View::Inside(nth) => model.parts(nth),
    };
    let about = about(model, said(words, more, &keys), &keys);
    let does = row(model, &keys);
    let instrument = match model.sound {
        Sound::Silent | Sound::Begins(_) | Sound::Plays(_) => plays(model),
        // It keeps its room, so the line stands where it was.
        Sound::Broke => view! { Div "instrument" [] },
    };
    let title = match model.view {
        View::All => view! { Span "title" ["Many circles"] },
        View::Inside(_) => {
            let leave = Handler::new((), |(), moment| Msg::Leave(moment));
            let words = view! { Span ["‹ All circles"] };
            let shown = view! { Span "does" [words, key(&keys, "All circles")] };
            button(
                Shows::drawn("All circles", vec![shown]),
                Go::Press(When::Down, leave),
            )
        }
    };
    let hands = match model.now.hands() {
        Hands::Taps { .. } => "taps",
        Hands::Free | Hands::New { .. } | Hands::Layer { .. } => "other",
    };
    let stage = el(Tag::Div)
        .set(Class, "stage")
        .child(view! { Div "head" [
            title,
            [STOP, PLAY_AGAIN].map(shown).into_iter().flatten().collect::<Vec<_>>(),
        ] })
        .child(
            el(Tag::Div)
                .set(Class, "cells")
                .set(Data("hands"), hands)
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
