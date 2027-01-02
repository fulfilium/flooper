//! The program of the page: the presses, when each was heard, and what the audio thread is told.

use circles::set::{Cell, Circles, Hands, Nth, Press, Pressed, Set};
use circles::start::Start;
use circles::{RATE, Sample};
use clocked::Crosses;
use components::{Fold, Keyboard, Pressed as Struck, Switch};
use hands::Octave;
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
    /// The circle that the line and the keys are for: one of [`Model::places`].
    pub focus: Nth,
    pub view: View,
    /// How many circles stand beside each other.
    across: u8,
    pub plays: Plays,
    pub octave: Octave,
    pub trial: Fold,
    pub keyboard: Keyboard,
}

/// What the page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    All,
    /// What is in this circle, which has circles in it.
    Inside(Nth),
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

/// What the person plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plays {
    Strings,
    /// The browser asks the person for the microphone. The strings play.
    Asks,
    Microphone,
    /// There is no microphone, so the strings play.
    Lacks(Lack),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, FromJson)]
pub enum Lack {
    /// The person or the browser said no.
    Refused,
    /// There is none, or another program holds it.
    Missing,
    /// This browser does not join it to a sound of the circles' rate.
    Apart,
    /// It was there, and is gone.
    Unplugged,
}

/// What the browser answers who asks for the microphone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, FromJson)]
#[serde(tag = "type")]
pub enum Listens {
    Listens,
    Lacks { lack: Lack },
}

/// What the page's script tells by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, FromJson)]
#[serde(tag = "type")]
pub enum News {
    /// What is heard now.
    Plays { heard: Heard },
    /// So many circles stand beside each other.
    Across { columns: u8 },
    /// A string is struck before there is sound.
    Struck,
    /// The microphone that is heard is gone.
    Unplugged,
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
    /// A press that is for this circle, which takes the focus.
    On(Nth, Press, Moment),
    Focus(Nth),
    /// Shows what is in this circle.
    Open(Nth),
    /// Shows all circles again. Taps that are recorded are thrown away.
    Leave(Moment),
    Listens(Listens),
    News(News),
    Strings,
    Microphone,
    Lower,
    Higher,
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
    Strings(Waits<(), Sent>),
    Microphone(Waits<(), Listens>),
}

viewtree::kinded!(Ask: Open, Press, Close, Strings, Microphone);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stream {
    Sound(Waits<(), News>),
    Page(Waits<(), News>),
}

viewtree::kinded!(Stream: Sound, Page);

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
    Strings {
        ask: Waits<A, Sent>,
    },
    Microphone {
        ask: Waits<A, Listens>,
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
            Own::Strings { ask } => Own::Strings { ask: ask.map(f) },
            Own::Microphone { ask } => Own::Microphone { ask: ask.map(f) },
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

/// Where one goes from a circle.
#[derive(Clone, Copy)]
pub enum Way {
    Before,
    After,
    Above,
    Below,
}

/// The circle on which something is recorded.
#[must_use]
pub fn records(circles: &Circles) -> Option<Nth> {
    match (&circles.set, circles.hands()) {
        (Set::First { .. }, _) => Some(Nth(0)),
        (Set::Blank | Set::Together { .. }, Hands::New { nth, .. } | Hands::Layer { nth, .. }) => {
            Some(*nth)
        }
        // Taps that are recorded take the place of others, and no circle records.
        (Set::Blank | Set::Together { .. }, Hands::Free | Hands::Taps { .. }) => None,
    }
}

impl Model {
    fn new(start: Start) -> Model {
        let circles = start.made().0;
        Model {
            start,
            sound: Sound::Silent,
            now: circles.clone(),
            circles,
            at: 0,
            last: 0,
            focus: Nth(0),
            view: View::All,
            across: 1,
            plays: Plays::Strings,
            octave: Octave::MIDDLE,
            trial: Fold::Shut,
            keyboard: Keyboard::new(Switch::On),
        }
    }

    /// The empty circle, where a new one is made.
    #[must_use]
    pub fn empty(&self) -> Nth {
        self.now.empty()
    }

    /// The circles that stand on the page, in their order: those that there are, and the empty one.
    #[must_use]
    pub fn places(&self) -> Vec<Nth> {
        let empty = self.empty();
        let cells = (0..).map(Nth).zip(self.now.cells());
        let there = cells
            .filter(|(nth, cell)| *nth == empty || matches!(cell, Cell::Circle(..)))
            .map(|(nth, _)| nth);
        let mut places: Vec<Nth> = there.collect();
        if !places.contains(&empty) {
            places.push(empty);
        }
        places
    }

    /// The circle that one comes to from the one that has the focus.
    #[must_use]
    pub fn toward(&self, way: Way) -> Option<Nth> {
        let places = self.places();
        let here = places.iter().position(|nth| *nth == self.focus)?;
        let across = usize::from(self.across);
        let there = match way {
            Way::Before => here.checked_sub(1),
            Way::After => here.checked_add(1),
            Way::Above => here.checked_sub(across),
            Way::Below => here.checked_add(across),
        };
        places.get(there?).copied()
    }

    /// The page at sample `at`.
    fn by(&mut self, at: Sample) {
        self.at = self.at.max(at);
        let mut now = self.circles.clone();
        now.by(self.at);
        self.now = now;
        // A circle that has no circles in it any more, or is gone, has nothing to show.
        match self.view {
            View::Inside(nth) if self.inside(nth).is_none() => self.view = View::All,
            View::Inside(_) | View::All => {}
        }
    }

    /// Begins the sound if there is none.
    fn begin(&mut self) -> Vec<Effect> {
        match self.sound {
            Sound::Silent => {
                self.sound = Sound::Begins(vec![]);
                vec![Effect::Other(Own::Open {
                    ask: Waits::with(Ask::Open, ()),
                    start: self.start as usize,
                })]
            }
            Sound::Begins(_) | Sound::Plays(_) | Sound::Broke => vec![],
        }
    }

    /// The person plays the strings again, for what `plays` says.
    fn strings(&mut self, plays: Plays) -> Vec<Effect> {
        match std::mem::replace(&mut self.plays, plays) {
            Plays::Strings | Plays::Lacks(_) => vec![],
            Plays::Asks | Plays::Microphone => vec![Effect::Other(Own::Strings {
                ask: Waits::with(Ask::Strings, ()),
            })],
        }
    }

    /// Begins again with another start.
    fn moved(&mut self, start: Start) -> Vec<Effect> {
        if start == self.start {
            return vec![];
        }
        let fresh = Model {
            trial: self.trial,
            across: self.across,
            octave: self.octave,
            ..Model::new(start)
        };
        match std::mem::replace(self, fresh).sound {
            Sound::Silent => vec![],
            Sound::Begins(_) | Sound::Plays(_) | Sound::Broke => {
                vec![Effect::Other(Own::Close {
                    ask: Waits::with(Ask::Close, ()),
                })]
            }
        }
    }

    fn press(&mut self, press: Press, moment: Moment) -> Vec<Effect> {
        let mut effects = self.begin();
        let at = match &mut self.sound {
            Sound::Begins(queued) => {
                queued.push(press);
                0
            }
            Sound::Plays(heard) => {
                // What was pressed later is later, whatever the two clocks say.
                let at = heard.at(moment).max(self.last);
                effects.push(send(Pressed { at, press }));
                at
            }
            // A press that was on its way when the sound ended.
            Sound::Silent | Sound::Broke => return vec![],
        };
        self.last = at;
        self.circles.press(Pressed { at, press });
        self.by(at);
        if let Some(nth) = records(&self.now) {
            self.focus = nth;
        } else if !self.places().contains(&self.focus) {
            self.focus = self.empty();
        }
        effects
    }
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
    type Sub = prosopon::Sub<Never, Waits<&'static str, News>>;

    fn init(Hash(hash): Hash) -> (Model, Vec<Effect>) {
        (Model::new(read(&hash)), vec![])
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Press(press, moment) => model.press(press, moment),
            Msg::On(nth, press, moment) => {
                // What is recorded keeps the focus until it ends.
                if records(&model.now).is_none() {
                    model.focus = nth;
                }
                model.press(press, moment)
            }
            Msg::Focus(nth) => {
                model.focus = nth;
                vec![]
            }
            Msg::Open(nth) => {
                model.focus = nth;
                model.view = View::Inside(nth);
                vec![]
            }
            Msg::Leave(moment) => {
                model.view = View::All;
                match model.now.hands() {
                    Hands::Taps { .. } => model.press(Press::Drop, moment),
                    Hands::Free | Hands::New { .. } | Hands::Layer { .. } => vec![],
                }
            }
            Msg::Strings => model.strings(Plays::Strings),
            Msg::Microphone => {
                let mut effects = model.begin();
                match model.plays {
                    Plays::Asks | Plays::Microphone => {}
                    Plays::Strings | Plays::Lacks(_) => {
                        model.plays = Plays::Asks;
                        effects.push(Effect::Other(Own::Microphone {
                            ask: Waits::with(Ask::Microphone, ()),
                        }));
                    }
                }
                effects
            }
            Msg::Listens(listens) => {
                model.plays = match (model.plays, listens) {
                    (Plays::Asks, Listens::Listens) => Plays::Microphone,
                    (Plays::Asks, Listens::Lacks { lack }) => Plays::Lacks(lack),
                    // The person chose the strings meanwhile.
                    (plays @ (Plays::Strings | Plays::Microphone | Plays::Lacks(_)), _) => plays,
                };
                vec![]
            }
            Msg::News(News::Across { columns }) => {
                model.across = columns;
                vec![]
            }
            Msg::News(News::Plays { heard }) => Self::update(model, Msg::Heard(heard)),
            Msg::News(News::Struck) => model.begin(),
            Msg::News(News::Unplugged) => model.strings(Plays::Lacks(Lack::Unplugged)),
            Msg::Lower => {
                model.octave = model.octave.lower();
                vec![]
            }
            Msg::Higher => {
                model.octave = model.octave.higher();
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
            Msg::Moved(hash) => model.moved(read(&hash)),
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
        let page = prosopon::says(Stream::Page, (), "page");
        sound.into_iter().chain([page]).collect()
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
            Ask::Press(ask) | Ask::Close(ask) | Ask::Strings(ask) => sent(ask.answered(answer).1),
            Ask::Microphone(ask) => Some(ask.answered(answer).1.map_or(Msg::Broke, Msg::Listens)),
        },
        Input::Heard {
            ask: Stream::Sound(ask) | Stream::Page(ask),
            frame,
            ..
        } => Some(ask.heard(&frame).1.map_or(Msg::Broke, Msg::News)),
        Input::Lost {
            ask: Stream::Sound(_) | Stream::Page(_),
        } => Some(Msg::Broke),
        Input::Moved { hash } => Some(Msg::Moved(hash)),
        Input::Opened {
            ask: Stream::Sound(_) | Stream::Page(_),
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
