//! The program of the page: which definition stands on it, and what a stroke does.

use prodrome_json::{At, FromJson, Refused};
use prosopon::{Asks, Never, Reply, Waits};
use serde::Serialize;
use strings::written::Rings;
use viewtree::host::Hosted;
use viewtree::{Beside, Handle, Node, Program, Subs};

use crate::level::Place;
use crate::signal::Greatest;

#[derive(Clone)]
pub struct Model {
    pub stage: Stage,
    pub place: Place,
    /// Which form of the one equation stands on the page and plays.
    pub rings: Rings,
}

/// How the sound stands. What there is to read stands in every stage.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// The page makes the sound ready, which takes no press.
    Opening(Asked),
    /// It sounds at a press. What was heard of the last stroke so far is here; before the first there is nothing.
    Ready(Vec<Greatest>),
    Lacks(Lack),
    /// The audio thread ended by itself. What was heard of the last stroke stays.
    Broke(Vec<Greatest>),
}

/// What was asked of a sound that was not ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Nothing,
    Stroke(How),
}

/// What this browser does not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    Sound,
    Circuit,
}

/// How the key is struck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Softly,
    Firmly,
    Hard,
}

impl How {
    pub const ALL: [Self; 3] = [Self::Softly, Self::Firmly, Self::Hard];

    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Softly => "Softly",
            Self::Firmly => "Firmly",
            Self::Hard => "Hard",
        }
    }

    /// As a keyboard says it. The hammer flies at about half a metre a second, two metres and five.
    #[must_use]
    pub fn velocity(self) -> u8 {
        match self {
            Self::Softly => 27,
            Self::Firmly => 77,
            Self::Hard => 110,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    Opened,
    Lacks(Lack),
    Strike(How),
    Change(Rings),
    Heard(Vec<Greatest>),
    Broke,
    /// The address names another definition.
    Moved(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Open(Waits<(), Opened>),
    Strike(Waits<(), Struck>),
    Change(Waits<(), Changed>),
}

viewtree::kinded!(Ask: Open, Strike, Change);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stream {
    Sound(Waits<(), Vec<Greatest>>),
}

viewtree::kinded!(Stream: Sound);

/// What came of making the sound ready.
#[derive(FromJson)]
pub enum Opened {
    Ready,
    NoSound,
    NoCircuit,
}

/// The stroke is on its way to the audio thread.
#[derive(FromJson)]
pub enum Struck {
    Struck,
}

/// The change is on its way to the audio thread, which makes it before its next block.
#[derive(FromJson)]
pub enum Changed {
    Changed,
}

/// What this program asks of its own page's script, with an ask an `A`. `web/string/string.d.ts` says the same to the
/// script.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
pub enum Own<A> {
    Open { ask: Waits<A, Opened> },
    Strike { ask: Waits<A, Struck>, velocity: u8 },
    Change { ask: Waits<A, Changed>, form: usize },
}

impl<A, B> Asks<A, B> for Own<A> {
    type Mapped = Own<B>;

    fn map(self, f: &mut impl FnMut(A) -> B) -> Own<B> {
        match self {
            Own::Open { ask } => Own::Open { ask: ask.map(f) },
            Own::Strike { ask, velocity } => Own::Strike {
                ask: ask.map(f),
                velocity,
            },
            Own::Change { ask, form } => Own::Change {
                ask: ask.map(f),
                form,
            },
        }
    }
}

type Slot = prosopon::Slot<Never, Ask, Stream>;
type Effect = prosopon::Effect<Ask, Never, Own<Ask>>;
type Input<B> = prosopon::Input<Never, Never, Ask, Stream, B>;

/// The part of the address after its `#`, which the page begins at.
pub struct Hash(String);

impl FromJson for Hash {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        at.read().map(Hash)
    }
}

pub struct Page;

impl Program for Page {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Hash;
    type Slot = Slot;
    type Sub = prosopon::Sub<Never, Waits<&'static str, Vec<Greatest>>>;

    fn init(Hash(hash): Hash) -> (Model, Vec<Effect>) {
        let model = Model {
            stage: Stage::Opening(Asked::Nothing),
            place: Place::read(&hash, Rings::On),
            rings: Rings::On,
        };
        let open = Own::Open {
            ask: Waits::with(Ask::Open, ()),
        };
        (model, vec![Effect::Other(open)])
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Opened => {
                let before = std::mem::replace(&mut model.stage, Stage::Ready(vec![]));
                match before {
                    Stage::Opening(Asked::Stroke(how)) => vec![change(model.rings), strike(how)],
                    Stage::Opening(Asked::Nothing) => vec![change(model.rings)],
                    Stage::Ready(_) | Stage::Lacks(_) | Stage::Broke(_) => {
                        model.stage = before;
                        vec![]
                    }
                }
            }
            Msg::Strike(how) => match &mut model.stage {
                Stage::Opening(asked) => {
                    *asked = Asked::Stroke(how);
                    vec![]
                }
                Stage::Ready(_) => vec![strike(how)],
                Stage::Lacks(_) | Stage::Broke(_) => vec![],
            },
            Msg::Change(rings) => {
                model.rings = rings;
                model.place = Place::read(&model.place.names.join("/"), rings);
                match model.stage {
                    Stage::Ready(_) => vec![change(rings)],
                    // The sound that gets ready begins with the form that stands on the page then.
                    Stage::Opening(_) | Stage::Lacks(_) | Stage::Broke(_) => vec![],
                }
            }
            Msg::Heard(greatest) => {
                if let Stage::Ready(heard) = &mut model.stage {
                    *heard = greatest;
                }
                vec![]
            }
            Msg::Lacks(lack) => {
                model.stage = Stage::Lacks(lack);
                vec![]
            }
            Msg::Broke => {
                let heard = match &mut model.stage {
                    Stage::Ready(heard) | Stage::Broke(heard) => std::mem::take(heard),
                    Stage::Opening(_) | Stage::Lacks(_) => vec![],
                };
                model.stage = Stage::Broke(heard);
                vec![]
            }
            Msg::Moved(hash) => {
                model.place = Place::read(&hash, model.rings);
                vec![]
            }
        }
    }

    fn view(model: &Model) -> Node<Msg> {
        crate::view::page(model)
    }

    fn subscriptions(model: &Model) -> Subs<Slot, Self::Sub> {
        let sound = match model.stage {
            Stage::Ready(_) => Some(prosopon::says(Stream::Sound, (), "sound")),
            Stage::Opening(_) | Stage::Lacks(_) | Stage::Broke(_) => None,
        };
        sound.into_iter().collect()
    }
}

fn strike(how: How) -> Effect {
    Effect::Other(Own::Strike {
        ask: Waits::with(Ask::Strike, ()),
        velocity: how.velocity(),
    })
}

fn change(rings: Rings) -> Effect {
    Effect::Other(Own::Change {
        ask: Waits::with(Ask::Change, ()),
        form: rings as usize,
    })
}

/// What the page says, read once.
fn heard(input: Input<viewtree::Text>) -> Option<Msg> {
    match input {
        Input::Answered { ask, answer } => match ask {
            Ask::Open(ask) => Some(match ask.answered(answer).1 {
                Ok(Opened::Ready) => Msg::Opened,
                Ok(Opened::NoSound) => Msg::Lacks(Lack::Sound),
                Ok(Opened::NoCircuit) => Msg::Lacks(Lack::Circuit),
                Err(_) => Msg::Broke,
            }),
            Ask::Strike(ask) => match ask.answered(answer).1 {
                Ok(Struck::Struck) => None,
                Err(_) => Some(Msg::Broke),
            },
            Ask::Change(ask) => match ask.answered(answer).1 {
                Ok(Changed::Changed) => None,
                Err(_) => Some(Msg::Broke),
            },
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
