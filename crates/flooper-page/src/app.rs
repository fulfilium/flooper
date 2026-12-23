//! The program of the page: what stands, and what it does with a press and with what it is told.

use components::disclosure::Fold;
use flooper::log::{Log, Opened, Phase, Press, Pressed, Rate, Sample, Session, TAPE, Wall};
use flooper::sound::{PRESSES, Reading};
use port::{Crosses, Sends};
use prodrome_json::{At, FromJson, Refused};
use prosopon::{Never, Nothing, Reply, answered};
use serde::Serialize;
use viewtree::host::Hosted;
use viewtree::{Answer, Beside, Handle, Node, Program, Subs};

/// Asks for the microphone, and starts the audio thread when it is there.
const MICROPHONE: &str = "/microphone";
/// Asks for the sample that was heard when the person pressed.
const HEARD: &str = "/heard";
/// Where a decision goes to the audio thread, and where the thread is heard to end.
const SOUND: &str = "/sound";

/// The page that stands.
#[derive(Clone)]
pub enum Stage {
    /// Nothing was asked for.
    Ready,
    /// The browser asks the person for the microphone.
    Asked,
    Without(Lack),
    Sounding(Box<Sounding>),
    /// The audio thread ended by itself, or did not begin.
    Broken,
}

/// Why there is no microphone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    /// The person or the browser said no.
    Refused,
    /// There is none, or another program holds it.
    Missing,
}

/// A run of the audio clock.
#[derive(Clone)]
pub struct Sounding {
    pub session: Session,
    sends: Sends<Pressed, PRESSES>,
    /// The latest sample that this page knows was heard.
    pub now: Sample,
    pub told: Report,
    pub trouble: Trouble,
}

/// What the last press met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Nothing,
    /// The audio thread has taken nothing for as long as there were permissions, so the press was not decided.
    HeldUp,
    /// It was told of so late that a piece of the microphone was gone.
    Behind,
}

/// What the audio thread answers a decision with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report {
    pub reading: Reading,
    /// How often the browser had no sound ready in time; nothing where it does not count.
    pub missed: Option<u32>,
}

#[derive(Clone)]
pub struct Model {
    pub stage: Stage,
    pub more: Fold,
}

#[derive(Clone)]
pub enum Msg {
    /// Ask for the microphone, and record when it is there.
    Begin,
    /// The microphone is there, and the sound has begun.
    Began(Begun),
    Lacks(Lack),
    /// The person pressed; which sample was that?
    Press(Press),
    Decide(Press, Sample),
    Told(Report),
    /// The recording that began at this sample has filled the tape.
    Full(Sample),
    Broke,
    More,
}

/// The audio clock as it began, and the sample heard when it did.
#[derive(Clone, Copy, Debug)]
pub struct Begun {
    pub opened: Opened,
    pub heard: Sample,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Microphone,
    Heard(Press),
    Told,
    Full(Sample),
}

viewtree::kinded!(Ask: Microphone, Heard, Told, Full);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stream {
    Sound,
}

viewtree::kinded!(Stream: Sound);

/// What the program posts: a question, or a decision as its bytes.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Parcel {
    Question,
    Decision(Vec<u8>),
}

pub type Effect = prosopon::Effect<Ask, Parcel, Never>;
type Slot = prosopon::Slot<Never, Ask, Stream>;
type Input<B> = prosopon::Input<Nothing, Never, Ask, Stream, B>;

fn post(ask: Ask, path: &str, body: Parcel) -> Effect {
    Effect::Post {
        ask,
        path: path.to_owned(),
        body,
    }
}

impl Sounding {
    fn new(Begun { opened, heard }: Begun) -> Self {
        Self {
            session: Session::open(Log::default(), opened),
            sends: Sends::default(),
            now: heard,
            told: Report {
                reading: Reading::REST,
                missed: None,
            },
            trouble: Trouble::Nothing,
        }
    }

    #[must_use]
    pub fn phase(&self) -> Phase {
        self.session.phase(self.now)
    }

    fn decide(&mut self, press: Press, at: Sample) -> Vec<Effect> {
        self.now = self.now.max(at);
        let Some(room) = self.sends.reserve() else {
            self.trouble = Trouble::HeldUp;
            return Vec::new();
        };
        self.trouble = Trouble::Nothing;
        let Some(pressed) = self.session.press(at, press) else {
            return Vec::new();
        };
        let sent = post(Ask::Told, SOUND, Parcel::Decision(room.put(&pressed)));
        let full = match self.phase() {
            Phase::Recording { from } => Some(self.fills(from)),
            Phase::Empty
            | Phase::Stopped { .. }
            | Phase::Playing { .. }
            | Phase::Overdubbing { .. } => None,
        };
        [sent].into_iter().chain(full).collect()
    }

    /// Asks to be told when a recording that began at `from` has filled the tape. Nobody presses then, and the page has
    /// to say that it plays.
    // A minute is below 2^32 milliseconds.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn fills(&self, from: Sample) -> Effect {
        let left = (from.0 + TAPE as u64).saturating_sub(self.now.0);
        Effect::Timer {
            ask: Ask::Full(from),
            after: self.session.rate().lasts(left).ceil() as u32,
        }
    }

    fn hear(&mut self, told: Report) {
        self.sends.back();
        if told.reading.lost.forgotten > self.told.reading.lost.forgotten {
            self.trouble = Trouble::Behind;
        }
        self.told = told;
    }
}

/// The program.
pub struct Flooper;

impl Program for Flooper {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = ();
    type Slot = Slot;
    type Sub = prosopon::Sub<Never, Never>;

    fn init((): ()) -> (Model, Vec<Effect>) {
        let model = Model {
            stage: Stage::Ready,
            more: Fold::Shut,
        };
        (model, Vec::new())
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Begin => {
                model.stage = Stage::Asked;
                vec![post(Ask::Microphone, MICROPHONE, Parcel::Question)]
            }
            Msg::Began(begun) => {
                let mut sounding = Box::new(Sounding::new(begun));
                let effects = sounding.decide(Press::Record, begun.heard);
                model.stage = Stage::Sounding(sounding);
                effects
            }
            Msg::Lacks(lack) => {
                model.stage = Stage::Without(lack);
                Vec::new()
            }
            Msg::Press(press) => vec![post(Ask::Heard(press), HEARD, Parcel::Question)],
            Msg::Decide(press, at) => model.sounding(|sounding| sounding.decide(press, at)),
            Msg::Told(report) => model.sounding(|sounding| {
                sounding.hear(report);
                Vec::new()
            }),
            Msg::Full(from) => model.sounding(|sounding| {
                // Of a recording that was ended by hand, it says nothing new.
                sounding.now = sounding.now.max(Sample(from.0 + TAPE as u64));
                Vec::new()
            }),
            Msg::Broke => {
                model.stage = Stage::Broken;
                Vec::new()
            }
            Msg::More => {
                model.more = model.more.flip();
                Vec::new()
            }
        }
    }

    fn view(model: &Model) -> Node<Msg> {
        crate::view::page(model)
    }

    fn subscriptions(model: &Model) -> Subs<Slot, Self::Sub> {
        let sound = match model.stage {
            Stage::Sounding(_) => Some(prosopon::stream(Stream::Sound, SOUND.to_owned())),
            Stage::Ready | Stage::Asked | Stage::Without(_) | Stage::Broken => None,
        };
        sound.into_iter().collect()
    }
}

impl Model {
    /// Does `then` while the sound runs. What was asked before it broke is answered to nobody.
    fn sounding(&mut self, then: impl FnOnce(&mut Sounding) -> Vec<Effect>) -> Vec<Effect> {
        match &mut self.stage {
            Stage::Sounding(sounding) => then(sounding),
            Stage::Ready | Stage::Asked | Stage::Without(_) | Stage::Broken => Vec::new(),
        }
    }
}

#[derive(FromJson)]
struct BegunWire {
    rate: u32,
    began: u64,
    heard: u64,
}

impl FromJson for Begun {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let wire = BegunWire::read(at)?;
        let rate = wire.rate.try_into().map(Rate);
        Ok(Begun {
            opened: Opened {
                rate: rate.map_err(|_| Refused::message(&"the rate is zero"))?,
                began: Wall(wire.began),
            },
            heard: Sample(wire.heard),
        })
    }
}

#[derive(FromJson)]
struct ReportWire {
    reading: Vec<u8>,
    missed: Option<u32>,
}

impl FromJson for Report {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let wire = ReportWire::read(at)?;
        Ok(Report {
            reading: Reading::arrive(&wire.reading)
                .ok_or_else(|| Refused::message(&"the reading is cut short"))?,
            missed: wire.missed,
        })
    }
}

/// What the page's script answers when the person said no to the microphone, and when there is none.
const REFUSED: u16 = 403;
const MISSING: u16 = 404;

/// What the page says, read once.
fn heard(input: Input<viewtree::Text>) -> Option<Msg> {
    match input {
        Input::Answered {
            ask: Ask::Microphone,
            answer,
        } => Some(match answer {
            Answer::Refused { status, .. } if status == REFUSED => Msg::Lacks(Lack::Refused),
            Answer::Refused { status, .. } if status == MISSING => Msg::Lacks(Lack::Missing),
            Answer::Refused { .. } | Answer::Unreached => Msg::Broke,
            Answer::Done { .. } => answered(answer).map_or(Msg::Broke, Msg::Began),
        }),
        Input::Answered {
            ask: Ask::Heard(press),
            answer,
        } => Some(answered(answer).map_or(Msg::Broke, |at| Msg::Decide(press, Sample(at)))),
        Input::Answered {
            ask: Ask::Told,
            answer,
        } => Some(answered(answer).map_or(Msg::Broke, Msg::Told)),
        Input::Answered {
            ask: Ask::Full(from),
            ..
        } => Some(Msg::Full(from)),
        Input::Lost { ask: Stream::Sound } => Some(Msg::Broke),
        Input::Opened { ask: Stream::Sound }
        | Input::Heard {
            ask: Stream::Sound, ..
        }
        | Input::Context(Nothing {}) => None,
        Input::Held { ask, .. } => match ask {},
    }
}

impl Hosted for Flooper {
    type Told = prosopon::Effect<Handle, Parcel, Never>;
    fn told(effect: Effect, ask: impl FnMut(Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = prosopon::Input<Nothing, Handle, Handle, Handle, Beside>;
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
