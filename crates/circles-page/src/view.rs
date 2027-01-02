//! What a person sees: the open circle as today's ring and disc, what concerns that circle alone, and the shelf with a small
//! picture of each circle, "New" and "Keep" at its left.
//!
//! All of it is a function of the circles at the sample that is heard. Each part keeps its place in every state, and the
//! shelf comes under what was there before.

use circles::band::Who;
use circles::length::{Cycle, LONGEST, Length};
use circles::set::{
    Cell, Circle, Clock, Deed, Hands, Heard, Last, Loudness, Nth, Press, Set, Stays, clears,
};
use circles::start::Start;
use circles::{RATE, Sample};
use components::{
    Can, Chosen, Disclosure, Go, Keys, Shows, Telling, Verb, button, button_waiting, choice,
    heard_news, link, offers, seen_only, sentence,
};
use viewtree::Attr::{AriaLabel, Class, Data, Role};
use viewtree::Stroke::{Char, Enter, Left, Right};
use viewtree::node::{Handler, el, foreign};
use viewtree::{Moment, Node, Tag, When, view};

use crate::app::{Model, Msg, Sound, hash};
use crate::pictures::{Middle, Onto, Picture, Ring, Small, Turn};

type Page = Node<Msg>;

const DISC: Verb = Verb::new("Circle", &[Char(' '), Enter]);
const STOP: Verb = Verb::new("Stop", &[Char('s')]);
const UNDO: Verb = Verb::new("Undo", &[Char('u')]);
const SOFTER: Verb = Verb::new("Softer", &[Char('-')]);
const LOUDER: Verb = Verb::new("Louder", &[Char('=')]);
const CLEAR: Verb = Verb::new("Clear", &[Char('c')]);
const KEEP: Verb = Verb::new("Keep", &[Char('k')]);
const BEFORE: Verb = Verb::new("The circle before", &[Left]);
const AFTER: Verb = Verb::new("The circle after", &[Right]);

const ENDED: &str = "The sound ended. Open this page again.";
const NO_ROOM: &str = "There is no more room. Clear a circle to make some.";

/// How far ahead of what is heard the pictures know the band. The sound says ten times a second where it is.
const AHEAD: Sample = RATE / 2;

/// What a press does, or why it does nothing now.
type May = Result<Handler<Moment, Msg>, &'static str>;

fn press(press: Press) -> Handler<Moment, Msg> {
    Handler::new(press, Msg::Press)
}

fn can(may: May) -> Can<Msg> {
    may.map_or_else(Can::not, Can::Now)
}

/// A button that says by its own picture or word that it cannot be pressed now, so the reason is not written in it.
fn pictured(keys: &Keys<Msg>, verb: Verb, may: &May, shows: Shows, when: When) -> Option<Page> {
    match may {
        Ok(_) => keys.button_as(verb, shows, when),
        Err(_) => Some(button_waiting(shows)),
    }
}

/// The same for one that has no key.
fn round(may: May, shows: Shows, when: When) -> Page {
    match may {
        Ok(act) => button(shows, Go::Press(when, act)),
        Err(_) => button_waiting(shows),
    }
}

/// A press that acts as the finger comes down.
fn down(act: Press) -> Go<Msg> {
    Go::Press(When::Down, press(act))
}

/// What is open, and what is done to it.
struct Disc {
    /// Its colours, which are the looper's.
    look: &'static str,
    ring: Option<Ring>,
    /// What a press does, as a shape.
    sign: &'static str,
    /// What is.
    word: &'static str,
    /// What a press does, or why it does nothing.
    words: String,
    press: May,
}

/// The disc while nothing can be done with it.
fn waits(look: &'static str, ring: Ring, word: &'static str, why: &'static str) -> Disc {
    Disc {
        look,
        ring: Some(ring),
        sign: "none",
        word,
        words: why.to_owned(),
        press: Err(why),
    }
}

/// The disc, and the shelf once there is a cycle.
fn shown(model: &Model) -> (Disc, Option<Shelf<'_>>) {
    let now = &model.now;
    match &now.set {
        Set::Blank => {
            let disc = Disc {
                look: "ready",
                ring: None,
                sign: "dot",
                word: "Ready",
                words: "Press to record".to_owned(),
                press: Ok(press(Press::New)),
            };
            (disc, None)
        }
        Set::First { from } => {
            let ring = Ring::bare(Turn::Grows { from: *from });
            let ring = ring.with(Onto::New, *from, model.at + AHEAD, &now.band);
            let words = ("Recording", "Press to finish".to_owned());
            (records(model, "recording", ring, *from, words), None)
        }
        Set::Together {
            cycle,
            clock,
            cells,
        } => {
            let shelf = Shelf {
                model,
                cycle: *cycle,
                clock: *clock,
                cells,
            };
            (shelf.disc(), Some(shelf))
        }
    }
}

pub fn page(model: &Model) -> Page {
    let (disc, shelf) = match model.sound {
        Sound::Silent | Sound::Begins(_) | Sound::Plays(_) => shown(model),
        Sound::Broke => {
            let disc = Disc {
                look: "stopped",
                ring: None,
                sign: "none",
                word: "No sound",
                words: "Open this page again".to_owned(),
                press: Err(ENDED),
            };
            (disc, None)
        }
    };
    let keys = keys(model, disc.press.clone(), shelf.as_ref());
    let looper = el(Tag::Div)
        .set(Class, "looper circles")
        .set(Role, "main")
        .set(Data("look"), disc.look);
    let pressed = Shows::drawn(
        disc.words.clone(),
        vec![picture(disc.sign, disc.word, &disc.words)],
    );
    let pressed = pictured(&keys, DISC, &disc.press, pressed, When::Down);
    let ring = disc
        .ring
        .and_then(|ring| drawn("ring", "ring", &Picture::Ring(ring)));
    let shelf = shelf.as_ref();
    keys.hears(looper)
        .child(view! { Div "corner" [button("Looper", Go::Link("../".into())), shelf.map(Shelf::title)] })
        .child(view! { Div "face" [
            view! { Div "ring" [ring] },
            heard_news(disc.word),
            view! { Div "press" [pressed] },
        ] })
        .child(view! { Div "places" [
            view! { Div "place" [shelf.and_then(|shelf| shelf.undo(&keys))] },
            view! { Div "place" [shelf.and_then(|shelf| shelf.stop(&keys))] },
        ] })
        .child(view! { Div "line" {Role => "group", AriaLabel => "The open circle"} [shelf.map(|shelf| shelf.line(&keys))] })
        .child(view! { Div "says" {Role => "status"} [says(model)] })
        .child(view! { Div "shelf" {Data("clock") => shelf.map(Shelf::told)} [shelf.map(|shelf| shelf.drawn(&keys))] })
        .child(keys.said())
        .child(trial(model))
        .node()
}

/// The disc while something is recorded from `from` on. Before that it says what it waits for, and a press takes it back,
/// but not before there is a sound.
fn records(
    model: &Model,
    look: &'static str,
    ring: Ring,
    from: Sample,
    (word, words): (&'static str, String),
) -> Disc {
    let finish = Ok(press(Press::Finish));
    let (sign, word, words, press) = match model.sound {
        Sound::Begins(_) => {
            let words = "The sound begins";
            ("none", "Soon", words.to_owned(), Err("The sound begins."))
        }
        Sound::Silent | Sound::Plays(_) | Sound::Broke if model.at < from => {
            ("none", "Soon", "The turn fills first".to_owned(), finish)
        }
        Sound::Silent | Sound::Plays(_) | Sound::Broke => ("tick", word, words, finish),
    };
    Disc {
        look,
        ring: Some(ring),
        sign,
        word,
        words,
        press,
    }
}

fn drawn<M: 'static>(kind: &'static str, key: &str, picture: &Picture) -> Option<Node<M>> {
    let props = serde_json::to_string(picture).ok()?;
    Some(foreign(kind, key, props))
}

/// The disc as the looper draws it.
fn picture<M: 'static>(sign: &str, word: &str, words: &str) -> Node<M> {
    view! { Span "disc" [
        view! { Span "sign" {Data("sign") => sign} },
        seen_only(el(Tag::Span).set(Class, "word").child(word)),
        view! { Span "presses" [words] },
    ] }
}

/// What can be done now with a key. The buttons take theirs from here.
fn keys(model: &Model, disc: May, shelf: Option<&Shelf>) -> Keys<Msg> {
    let why = match model.sound {
        Sound::Silent | Sound::Begins(_) | Sound::Plays(_) => "Record a circle first.",
        Sound::Broke => ENDED,
    };
    let shelf = shelf.ok_or(why);
    let switch = |n| can(shelf.and_then(|shelf| shelf.switch(Nth(n))));
    // Without a shelf the disc is what begins and ends a circle.
    let new = can(shelf.map_or_else(|_| disc.clone(), Shelf::begins));
    model.keyboard.over(
        offers![
            DISC => can(disc),
            Verb::NEW => new,
            STOP => can(shelf.map(|shelf| press(shelf.stops()))),
            UNDO => can(shelf.and_then(Shelf::undoes)),
            SOFTER => can(shelf.and_then(Shelf::softer)),
            LOUDER => can(shelf.and_then(Shelf::louder)),
            CLEAR => can(shelf.and_then(Shelf::clears)),
            KEEP => can(shelf.and_then(Shelf::keep)),
            BEFORE => can(shelf.and_then(|shelf| shelf.opens(shelf.model.open.0.checked_sub(1)))),
            AFTER => can(shelf.and_then(|shelf| shelf.opens(shelf.model.open.0.checked_add(1)))),
            Verb::new("Circle 1", &[Char('1')]) => switch(0),
            Verb::new("Circle 2", &[Char('2')]) => switch(1),
            Verb::new("Circle 3", &[Char('3')]) => switch(2),
            Verb::new("Circle 4", &[Char('4')]) => switch(3),
            Verb::new("Circle 5", &[Char('5')]) => switch(4),
            Verb::new("Circle 6", &[Char('6')]) => switch(5),
            Verb::new("Circle 7", &[Char('7')]) => switch(6),
            Verb::new("Circle 8", &[Char('8')]) => switch(7),
            Verb::new("Circle 9", &[Char('9')]) => switch(8),
        ],
        Msg::Keys,
    )
}

/// The circles once there is a cycle, with what stands around them.
struct Shelf<'a> {
    model: &'a Model,
    cycle: Cycle,
    clock: Clock,
    cells: &'a [Cell],
}

impl Shelf<'_> {
    fn cell(&self, nth: Nth) -> Option<&Cell> {
        self.cells.get(usize::from(nth.0))
    }

    fn open(&self) -> Option<&Circle> {
        match self.cell(self.model.open)? {
            Cell::Circle(circle) => Some(circle),
            Cell::Cleared(_) => None,
        }
    }

    fn turn(&self, length: Length) -> Turn {
        let len = length.samples(self.cycle);
        match self.clock {
            Clock::Stopped => Turn::Stands { len },
            Clock::Going { origin, .. } => Turn::Goes { origin, len },
        }
    }

    fn ring(&self, circle: &Circle) -> Ring {
        Ring::of(
            circle,
            self.turn(circle.length),
            self.model.at,
            AHEAD,
            &self.model.now.band,
        )
    }

    /// What the recording that runs will be if it is finished now, and where it began.
    fn coming(&self) -> Option<(Length, Sample)> {
        match self.clock {
            Clock::Going {
                hands: Hands::New { from, longest },
                ..
            } => {
                let played = self.model.at - from;
                Some((Length::of(self.cycle, played, longest), from))
            }
            Clock::Stopped | Clock::Going { .. } => None,
        }
    }

    /// A new circle, and the length that it has if it is finished now.
    fn recording(&self, length: Length, from: Sample) -> Disc {
        let Model { at, now, .. } = self.model;
        let ring = Ring::bare(self.turn(length)).with(Onto::New, from, *at + AHEAD, &now.band);
        let words = ("Recording", format!("Press for {}", length.words()));
        records(self.model, "recording", ring, from, words)
    }

    fn disc(&self) -> Disc {
        let Model { at, open, now, .. } = self.model;
        let (at, open) = (*at, *open);
        if let Some((length, from)) = self.coming() {
            return self.recording(length, from);
        }
        let circle = match self.cell(open) {
            Some(Cell::Circle(circle)) => circle,
            Some(Cell::Cleared(_)) => {
                return Disc {
                    look: "ready",
                    ring: None,
                    sign: "round",
                    word: "Cleared",
                    words: "Press to put it back".to_owned(),
                    press: Ok(press(Press::One(open, Deed::Restore))),
                };
            }
            // The page opens only what is there, but a number can name a place without a circle.
            None => {
                return waits(
                    "ready",
                    Ring::bare(self.turn(Length::TURN)),
                    "Nothing here",
                    "Open a circle.",
                );
            }
        };
        let ring = self.ring(circle);
        let hands = match self.clock {
            Clock::Stopped => {
                return Disc {
                    look: "stopped",
                    ring: Some(ring),
                    sign: "triangle",
                    word: "Stopped",
                    words: "Press to play all".to_owned(),
                    press: Ok(press(Press::Play)),
                };
            }
            Clock::Going { hands, .. } => hands,
        };
        if let Hands::Layer { nth, since } = hands
            && nth == open
        {
            let ring = ring.with(Onto::Layer, since, at + AHEAD, &now.band);
            let words = ("Adding", "Press to finish".to_owned());
            return records(self.model, "adding", ring, since, words);
        }
        if circle.first.until > at {
            return waits("recording", ring, "Recording", "until the turn is full");
        }
        match (circle.switch.by(at), circle.switch.comes(at)) {
            (Heard::Off, Some(_)) => Disc {
                look: "stopped",
                ring: Some(ring),
                sign: "none",
                word: "Off",
                words: "On at the turn".to_owned(),
                press: Ok(press(Press::One(open, Deed::Switch))),
            },
            (Heard::Off, None) => Disc {
                look: "stopped",
                ring: Some(ring),
                sign: "triangle",
                word: "Off",
                words: "Press to turn on".to_owned(),
                press: Ok(press(Press::One(open, Deed::Switch))),
            },
            (Heard::On, Some(_)) => Disc {
                look: "playing",
                ring: Some(ring),
                sign: "none",
                word: "Playing",
                words: "Off at the turn".to_owned(),
                press: Ok(press(Press::One(open, Deed::Switch))),
            },
            (Heard::On, None) if !now.layers(circle) => {
                waits("playing", ring, "Playing", "No room for a layer")
            }
            (Heard::On, None) => Disc {
                look: "playing",
                ring: Some(ring),
                sign: "plus",
                word: "Playing",
                words: "Press to add a layer".to_owned(),
                press: Ok(press(Press::One(open, Deed::Layer))),
            },
        }
    }

    /// How the clock stands, for the style sheet.
    fn told(&self) -> &'static str {
        match self.clock {
            Clock::Stopped => "stopped",
            Clock::Going { .. } => "going",
        }
    }

    /// Which circle is in the big one, where there are several.
    fn title(&self) -> Page {
        let words = match (self.coming(), self.cells) {
            (Some(_), _) => "A new circle".to_owned(),
            (None, [] | [_]) => String::new(),
            (None, _) => {
                let length = self.cell(self.model.open).map(|cell| match cell {
                    Cell::Circle(circle) | Cell::Cleared(circle) => circle.length.words(),
                });
                format!(
                    "Circle {}, {}",
                    self.model.open.0 + 1,
                    length.unwrap_or_default()
                )
            }
        };
        view! { Span "title" [words] }
    }

    /// Whether something is recorded.
    fn records(&self) -> bool {
        match self.clock {
            Clock::Going {
                hands: Hands::New { .. } | Hands::Layer { .. },
                ..
            } => true,
            Clock::Stopped
            | Clock::Going {
                hands: Hands::Free { .. },
                ..
            } => false,
        }
    }

    fn undoes(&self) -> May {
        let open = self.model.open;
        match self.open().map(|circle| circle.last) {
            _ if self.records() => Err("Finish the recording first."),
            Some(Last::Layer(_)) => Ok(press(Press::One(open, Deed::Undo))),
            Some(Last::Undone(_)) => Ok(press(Press::One(open, Deed::PutBack))),
            Some(Last::Nothing) | None => Err("This circle has no layer to undo."),
        }
    }

    fn undo(&self, keys: &Keys<Msg>) -> Option<Page> {
        let words = match self.open()?.last {
            _ if self.records() => return None,
            Last::Nothing => return None,
            Last::Layer(_) => "Undo layer",
            Last::Undone(_) => "Put back",
        };
        keys.button_as(UNDO, words, When::Release)
    }

    fn stops(&self) -> Press {
        match self.clock {
            Clock::Stopped => Press::Play,
            Clock::Going { .. } => Press::Stop,
        }
    }

    fn stop(&self, keys: &Keys<Msg>) -> Option<Page> {
        let one = self.cells.len() == 1;
        let words = match self.clock {
            Clock::Stopped if one => "Play",
            Clock::Stopped => "Play all",
            Clock::Going { .. } if one => "Stop",
            Clock::Going { .. } => "Stop all",
        };
        keys.button_as(STOP, words, When::Down)
    }

    fn loudness(&self, step: fn(Loudness) -> Option<Loudness>, end: &'static str) -> May {
        match self.open().map(|circle| step(circle.loudness)) {
            Some(Some(loudness)) => {
                Ok(press(Press::One(self.model.open, Deed::Loudness(loudness))))
            }
            Some(None) => Err(end),
            None => Err("This circle is cleared."),
        }
    }

    fn softer(&self) -> May {
        self.loudness(Loudness::softer, "This is the softest.")
    }

    fn louder(&self) -> May {
        self.loudness(Loudness::louder, "This is the loudest.")
    }

    fn clears(&self) -> May {
        match self.open() {
            Some(circle) => match clears(circle, self.clock, self.model.at) {
                Ok(()) => Ok(press(Press::One(self.model.open, Deed::Clear))),
                Err(Stays::Sounds) => Err("Turn it off to clear"),
                Err(Stays::Records) => Err("Finish first to clear"),
            },
            None => Err("This circle is cleared."),
        }
    }

    /// What concerns the open circle alone, and not its recordings.
    fn line(&self, keys: &Keys<Msg>) -> Option<Page> {
        let circle = self.open()?;
        if self.coming().is_some() {
            return None;
        }
        let percent = format!("{}%", u32::from(circle.loudness.tenths()) * 10);
        let louder = match circle.loudness.louder() {
            Some(_) => "Louder",
            None => "Loudest",
        };
        let softer = match circle.loudness.softer() {
            Some(_) => "Softer",
            None => "Softest",
        };
        let clear = match self.clears() {
            Ok(_) => keys.button(CLEAR),
            Err(why) => Some(view! { Span "first" [why] }),
        };
        Some(view! { Div "moves" [
            pictured(keys, SOFTER, &self.softer(), softer.into(), When::Down),
            view! { Span "percent" {Role => "status"} [percent] },
            pictured(keys, LOUDER, &self.louder(), louder.into(), When::Down),
            clear,
        ] })
    }

    fn begins(&self) -> May {
        match (self.coming(), self.model.now.longest()) {
            (Some(_), _) => Ok(press(Press::Finish)),
            (None, Some(_)) => Ok(press(Press::New)),
            (None, None) => Err(NO_ROOM),
        }
    }

    fn keep(&self) -> May {
        match (self.model.now.kept(self.model.at), self.records()) {
            (Some(_), _) => Ok(press(Press::Keep)),
            (None, true) => Err("Finish the recording first."),
            (None, false) if self.model.now.left() < self.cycle.samples() => Err(NO_ROOM),
            (None, false) => Err("Play for a turn first."),
        }
    }

    fn opens(&self, nth: Option<u8>) -> May {
        match nth.map(Nth).filter(|nth| self.cell(*nth).is_some()) {
            _ if self.records() => Err("Finish the recording first."),
            Some(nth) => Ok(Handler::new(nth, |nth, _| Msg::Open(nth))),
            None => Err("There is no circle there."),
        }
    }

    fn switch(&self, nth: Nth) -> May {
        match self.cell(nth) {
            Some(Cell::Circle(_)) => Ok(press(Press::One(nth, Deed::Switch))),
            Some(Cell::Cleared(_)) if self.records() => Err("Finish the recording first."),
            Some(Cell::Cleared(_)) => Ok(press(Press::One(nth, Deed::Restore))),
            None => Err("There is no circle there."),
        }
    }

    fn drawn(&self, keys: &Keys<Msg>) -> Vec<Page> {
        let cells: Vec<Page> = (0..)
            .zip(self.cells)
            .map(|(n, cell)| self.small(Nth(n), cell))
            .collect();
        vec![
            view! { Div "makes" [self.make(keys), self.keeps(keys)] },
            view! { Div "cells" {Role => "group", AriaLabel => "All circles"} [cells] },
        ]
    }

    /// The place where a new circle is made: it begins one, and then it ends it.
    fn make(&self, keys: &Keys<Msg>) -> Option<Page> {
        let (state, words, when) = match (self.coming(), self.model.now.longest()) {
            (Some(_), _) => ("records", "Finish", When::Down),
            (None, Some(_)) => ("ready", "New", When::Down),
            (None, None) => ("full", "No room", When::Release),
        };
        let place = place(state, words, None);
        let shows = Shows::drawn(words, vec![place]);
        pictured(keys, Verb::NEW, &self.begins(), shows, when)
    }

    fn keeps(&self, keys: &Keys<Msg>) -> Option<Page> {
        let keep = self.keep();
        let state = match keep {
            Ok(_) => "keep",
            Err(_) => "waits",
        };
        let place = place(state, "Keep", Some("last turn"));
        let shows = Shows::drawn("Keep the last turn", vec![place]);
        pictured(keys, KEEP, &keep, shows, When::Down)
    }

    fn small(&self, nth: Nth, cell: &Cell) -> Page {
        let number = usize::from(nth.0) + 1;
        let (state, circle) = match cell {
            Cell::Circle(circle) => match self.middle(circle).0 {
                Middle::On | Middle::Waits { .. } => ("sounds", circle),
                Middle::Off => ("off", circle),
            },
            Cell::Cleared(circle) => ("cleared", circle),
        };
        let words = circle.length.words();
        let shown = match cell {
            Cell::Circle(circle) => {
                let (middle, told) = self.middle(circle);
                let small = Small::of(circle, self.turn(circle.length), middle);
                let key = format!("small-{number}");
                let picture = view! { Span "small" [drawn("small", &key, &Picture::Small(small))] };
                Shows::drawn(format!("Circle {number}, {words}, {told}"), vec![picture])
            }
            Cell::Cleared(_) => Shows::drawn(
                format!("Put circle {number} back"),
                vec![view! { Span "small" [view! { Span "ghost" [number.to_string()] }] }],
            ),
        };
        let press = round(self.switch(nth), shown, When::Down);
        let name = Shows::drawn(
            format!("Open circle {number}"),
            vec![view! { Span "name" [words] }],
        );
        let name = round(self.opens(Some(nth.0)), name, When::Release);
        let open = nth == self.model.open && self.coming().is_none();
        let open = if open { "here" } else { "elsewhere" };
        view! { Div "cell" {Data("cell") => state, Data("open") => open} [press, name] }
    }

    /// What is heard of a circle, as its small picture and in words.
    fn middle(&self, circle: &Circle) -> (Middle, &'static str) {
        let at = self.model.at;
        let comes = match self.clock {
            Clock::Stopped => None,
            Clock::Going { .. } => circle.switch.comes(at),
        };
        match (circle.switch.by(at), comes) {
            (_, Some((heard, when))) => {
                let waits = Middle::Waits {
                    at: when,
                    over: self.cycle.samples(),
                };
                let told = match heard {
                    Heard::On => "turns on at the turn",
                    Heard::Off => "turns off at the turn",
                };
                (waits, told)
            }
            (Heard::On, None) => (Middle::On, "on"),
            (Heard::Off, None) => (Middle::Off, "off"),
        }
    }
}

/// A round place at the left of the shelf, with its words under it.
fn place<M: 'static>(state: &str, words: &str, more: Option<&str>) -> Node<M> {
    view! { Span "make" {Data("make") => state} [
        view! { Span "small" [view! { Span "mark" }] },
        view! { Span "name" [words, more.map(|more| view! { Span "more" [more] })] },
    ] }
}

/// One line: the room, where there is little, or who plays.
fn says(model: &Model) -> String {
    let now = &model.now;
    match model.sound {
        Sound::Silent | Sound::Begins(_) | Sound::Plays(_) => {}
        Sound::Broke => return String::new(),
    }
    match &now.set {
        Set::Blank => return "Here a band plays for you, not your microphone.".to_owned(),
        Set::First { .. } | Set::Together { .. } => {}
    }
    if now.longest().is_none() {
        return NO_ROOM.to_owned();
    }
    if now.left() < LONGEST {
        return match now.left() / RATE {
            0 => "Room for less than a second".to_owned(),
            1 => "Room for 1 second more".to_owned(),
            seconds => format!("Room for {seconds} seconds more"),
        };
    }
    match (now.band.playing(model.at), now.band.who) {
        (Some(part), _) => format!("You play {} now", part.words()),
        (None, Who::Band) => String::new(),
        (None, Who::Nobody) => "You play nothing now".to_owned(),
    }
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
    let who = [(Who::Band, "A band".into()), (Who::Nobody, "Nobody".into())];
    Disclosure::new("For the trial", model.trial, "trial").drawn("trial", Msg::Trial, || {
        let players = match model.sound {
            Sound::Silent | Sound::Begins(_) | Sound::Plays(_) => vec![
                sentence(Telling::Note, "Who plays what you record"),
                choice(
                    "Who plays what you record",
                    &Chosen::Required(model.now.band.who),
                    who,
                    |who| down(Press::Band(*who)),
                ),
            ],
            Sound::Broke => vec![],
        };
        let about = sentence(
            Telling::Read,
            "This page plays what is in a design note. It makes its own sound and keeps nothing.",
        );
        let begins = vec![
            sentence(Telling::Note, "How many circles there are already"),
            choice(
                "How many circles there are already",
                &Chosen::Required(model.start),
                starts,
                |start| Go::Link(format!("#{}", hash(*start))),
            ),
            sentence(Telling::Note, link("The looper", "../")),
        ];
        std::iter::once(about)
            .chain(players)
            .chain(begins)
            .collect()
    })
}
