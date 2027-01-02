//! The program of the page: the presses, when each was heard, and what the audio thread is told.

use circles::set::{Cell, Circles, Deed, Nth, Press, Pressed, Set};
use circles::start::Start;
use circles::{RATE, Sample};
use clocked::Crosses;
use components::{Fold, Keyboard, Pressed as Struck, Switch};
use prodrome_json::{At, FromJson, Refused};
use prosopon::{Asks, Never, Reply, Waits};
use serde::Serialize;
use viewtree::host::Hosted;
use viewtree::{Beside, Handle, Moment, Node, Program, Subs};

#[derive(Clone)]
pub struct Model {
    /// What the page began with.
    pub start: Start,
    pub sound: Sound,
    /// After the presses. The audio thread folds the same ones.
    circles: Circles,
    /// The same at the sample that is heard now.
    pub now: Circles,
    pub at: Sample,
    /// The sample of the last press.
    last: Sample,
    /// The circle that stands in the big one.
    pub open: Nth,
    pub trial: Fold,
    pub keyboard: Keyboard,
}

/// How the sound stands. A browser lets no page sound before a press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    Silent,
    /// It begins in a moment, at sample 0. So these presses, which it has not been told of, are at sample 0.
    Begins(Vec<Press>),
    Plays(Heard),
    /// This browser cannot make the sound, or it ended by itself.
    Broke,
}

/// That a sample was heard at this time of the wall clock, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, FromJson)]
pub struct Heard {
    sample: u64,
    ms: u64,
}

impl Heard {
    /// The sample that is heard at another moment.
    fn at(self, Moment(ms): Moment) -> Sample {
        self.sample.cast_signed() + (ms - self.ms.cast_signed()) * (RATE / 1000)
    }
}

#[derive(Clone, Debug)]
pub enum Msg {
    Press(Press, Moment),
    Open(Nth),
    Heard(Heard),
    Broke,
    /// The address names another start.
    Moved(String),
    Trial,
    Keys(Struck<Msg>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Open(Waits<(), Heard>),
    Press(Waits<(), Sent>),
    Close(Waits<(), Sent>),
}

viewtree::kinded!(Ask: Open, Press, Close);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stream {
    Sound(Waits<(), Heard>),
}

viewtree::kinded!(Stream: Sound);

/// It is on its way to the audio thread.
#[derive(FromJson)]
pub enum Sent {
    Sent,
}

/// What this program asks of its own page's script, with an ask an `A`. `web/circles/circles.d.ts` says the same to the
/// script.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
pub enum Own<A> {
    /// Begins the sound with the start of this number.
    Open {
        ask: Waits<A, Heard>,
        start: usize,
    },
    Press {
        ask: Waits<A, Sent>,
        pressed: Vec<u8>,
    },
    Close {
        ask: Waits<A, Sent>,
    },
}

impl<A, B> Asks<A, B> for Own<A> {
    type Mapped = Own<B>;

    fn map(self, f: &mut impl FnMut(A) -> B) -> Own<B> {
        match self {
            Own::Open { ask, start } => Own::Open {
                ask: ask.map(f),
                start,
            },
            Own::Press { ask, pressed } => Own::Press {
                ask: ask.map(f),
                pressed,
            },
            Own::Close { ask } => Own::Close { ask: ask.map(f) },
        }
    }
}

type Slot = prosopon::Slot<Never, Ask, Stream>;
type Effect = prosopon::Effect<Ask, Never, Own<Ask>>;
type Input<B> = prosopon::Input<Never, Never, Ask, Stream, B>;

/// The part of the address after its `#`, which names a start.
pub struct Hash(String);

impl FromJson for Hash {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        at.read().map(Hash)
    }
}

/// What the address of a start ends with.
#[must_use]
pub fn hash(start: Start) -> &'static str {
    match start {
        Start::Nothing => "0",
        Start::Two => "2",
        Start::Five => "5",
        Start::Twelve => "12",
        Start::Thirty => "30",
        Start::AlmostFull => "almost-full",
    }
}

fn read(address: &str) -> Start {
    let named = address.trim_start_matches('#');
    Start::ALL
        .into_iter()
        .find(|start| hash(*start) == named)
        .unwrap_or(Start::Nothing)
}

impl Model {
    fn new(start: Start) -> Model {
        let circles = start.circles_then();
        Model {
            start,
            sound: Sound::Silent,
            now: circles.clone(),
            circles,
            at: 0,
            last: 0,
            open: Nth(0),
            trial: Fold::Shut,
            keyboard: Keyboard::new(Switch::On),
        }
    }

    /// The page at sample `at`. A circle that was not there before is opened.
    fn by(&mut self, at: Sample) {
        self.at = self.at.max(at);
        let mut now = self.circles.clone();
        now.by(self.at);
        if let Some(new) = new(&self.now.set, &now.set) {
            self.open = new;
        }
        self.now = now;
    }

    fn press(&mut self, press: Press, moment: Moment) -> Vec<Effect> {
        let (at, effects) = match &mut self.sound {
            Sound::Silent => {
                self.sound = Sound::Begins(vec![press]);
                let open = Own::Open {
                    ask: Waits::with(Ask::Open, ()),
                    start: self.start as usize,
                };
                (0, vec![Effect::Other(open)])
            }
            Sound::Begins(queued) => {
                queued.push(press);
                (0, vec![])
            }
            Sound::Plays(heard) => {
                // What was pressed later is later, whatever the two clocks say.
                let at = heard.at(moment).max(self.last);
                (at, vec![send(Pressed { at, press })])
            }
            // A press that was on its way when the sound ended.
            Sound::Broke => return vec![],
        };
        if let Press::One(nth, Deed::Layer) = press {
            self.open = nth;
        }
        self.last = at;
        self.circles.press(Pressed { at, press });
        self.by(at);
        effects
    }
}

/// The circle that is in `after` and was not in `before`.
fn new(before: &Set, after: &Set) -> Option<Nth> {
    let Set::Together { cells, .. } = after else {
        return None;
    };
    let there = |n: usize| match before {
        Set::Blank | Set::First { .. } => false,
        Set::Together { cells, .. } => matches!(cells.get(n), Some(Cell::Circle(_))),
    };
    let new = |(n, cell): (usize, &Cell)| matches!(cell, Cell::Circle(_)) && !there(n);
    let n = cells.iter().enumerate().position(new)?;
    u8::try_from(n).ok().map(Nth)
}

fn send(pressed: Pressed) -> Effect {
    let mut bytes = vec![0; Pressed::LEN];
    pressed.depart(&mut bytes);
    Effect::Other(Own::Press {
        ask: Waits::with(Ask::Press, ()),
        pressed: bytes,
    })
}

pub struct Page;

impl Program for Page {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Hash;
    type Slot = Slot;
    type Sub = prosopon::Sub<Never, Waits<&'static str, Heard>>;

    fn init(Hash(hash): Hash) -> (Model, Vec<Effect>) {
        (Model::new(read(&hash)), vec![])
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Press(press, moment) => model.press(press, moment),
            Msg::Open(nth) => {
                model.open = nth;
                vec![]
            }
            Msg::Heard(heard) => {
                let before = std::mem::replace(&mut model.sound, Sound::Plays(heard));
                model.by(heard.sample.cast_signed());
                match before {
                    Sound::Begins(queued) => queued
                        .into_iter()
                        .map(|press| send(Pressed { at: 0, press }))
                        .collect(),
                    Sound::Plays(_) => vec![],
                    // It was closed, and this was on its way.
                    Sound::Silent | Sound::Broke => {
                        model.sound = before;
                        vec![]
                    }
                }
            }
            Msg::Broke => {
                model.sound = Sound::Broke;
                vec![]
            }
            Msg::Moved(hash) => {
                let start = read(&hash);
                if start == model.start {
                    return vec![];
                }
                let sound = model.sound.clone();
                *model = Model {
                    trial: model.trial,
                    ..Model::new(start)
                };
                match sound {
                    Sound::Silent => vec![],
                    Sound::Begins(_) | Sound::Plays(_) | Sound::Broke => {
                        vec![Effect::Other(Own::Close {
                            ask: Waits::with(Ask::Close, ()),
                        })]
                    }
                }
            }
            Msg::Trial => {
                model.trial = model.trial.flip();
                vec![]
            }
            Msg::Keys(struck) => match model.keyboard.heard(struck) {
                Some(msg) => Self::update(model, msg),
                None => vec![],
            },
        }
    }

    fn view(model: &Model) -> Node<Msg> {
        crate::view::page(model)
    }

    fn subscriptions(model: &Model) -> Subs<Slot, Self::Sub> {
        let sound = match model.sound {
            Sound::Plays(_) => Some(prosopon::says(Stream::Sound, (), "sound")),
            Sound::Silent | Sound::Begins(_) | Sound::Broke => None,
        };
        sound.into_iter().collect()
    }
}

/// What the page says, read once.
fn heard(input: Input<viewtree::Text>) -> Option<Msg> {
    let sent = |sent: Result<Sent, _>| match sent {
        Ok(Sent::Sent) => None,
        Err(_) => Some(Msg::Broke),
    };
    match input {
        Input::Answered { ask, answer } => match ask {
            Ask::Open(ask) => Some(ask.answered(answer).1.map_or(Msg::Broke, Msg::Heard)),
            Ask::Press(ask) | Ask::Close(ask) => sent(ask.answered(answer).1),
        },
        Input::Heard {
            ask: Stream::Sound(ask),
            frame,
            ..
        } => Some(ask.heard(&frame).1.map_or(Msg::Broke, Msg::Heard)),
        Input::Lost {
            ask: Stream::Sound(_),
        } => Some(Msg::Broke),
        Input::Moved { hash } => Some(Msg::Moved(hash)),
        Input::Opened {
            ask: Stream::Sound(_),
        }
        | Input::Kept { .. }
        | Input::Changed { .. } => None,
        Input::Context(never) => match never {},
        Input::Held { ask, .. } => match ask {},
    }
}

impl Hosted for Page {
    type Told = prosopon::Effect<Handle, Never, Own<Handle>>;
    fn told(effect: Effect, ask: impl FnMut(Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = prosopon::Input<Never, Handle, Handle, Handle, Beside>;
    fn input(input: Self::Input, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
        input.resolve(ask).and_then(|input| heard(input.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Slot>,
    ) -> Option<Msg> {
        reply.resolve(ask).and_then(|reply| heard(reply.with(text)))
    }
}
