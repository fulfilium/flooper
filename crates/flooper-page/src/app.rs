//! The program of the page: what stands, and what it does with a press and with what it is told.

use clocked::{Crosses, Permission, Sends};
use components::disclosure::Fold;
use flooper::log::{Late, Log, Opened, Phase, Press, Rate, Sample, Session, TAPE, Wall};
use flooper::sound::{Order, PRESSES, Reading};
use prodrome_json::{At, FromJson, Refused};
use prosopon::{Never, Reply, answered};
use serde::Serialize;
use viewtree::host::Hosted;
use viewtree::{Answer, Beside, Handle, Node, Program, Subs};

use crate::watch::News;

/// Asks for the microphone, and starts the audio thread when it is there.
const MICROPHONE: &str = "/microphone";
/// Asks for the sample that was heard when the person pressed.
const HEARD: &str = "/heard";
/// Asks for the sample that is heard now.
const NOW: &str = "/now";
/// Where an order goes to the audio thread, and where the page's script tells what is news of it.
const SOUND: &str = "/sound";
/// Keeps how late this device is for the next time.
const LATE: &str = "/late";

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
    sends: Sends<Order, PRESSES>,
    /// The latest sample that this page knows was heard.
    pub now: Sample,
    pub told: Report,
    pub trouble: Trouble,
    pub browser: Browser,
    pub memory: Memory,
    pub clicks: Clicks,
}

/// How the measurement of the device stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clicks {
    NotPlayed,
    Playing,
    Unheard,
    Heard(Late),
}

/// What went wrong last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Nothing,
    /// The audio thread has taken nothing for as long as there were permissions, so the press was not decided.
    HeldUp,
    /// It was told of so late that a piece of the microphone was gone.
    Behind,
    /// The browser had no sound ready in time.
    Gap,
    /// The microphone hears the loop.
    Leaks,
    /// The browser held the sound, and the loop was stopped.
    Held,
    /// The microphone went away. This lasts.
    Unplugged,
}

impl Trouble {
    /// What stands when `next` comes, which is [`Trouble::Nothing`] at a press. A microphone that went away stays away.
    #[must_use]
    pub fn then(self, next: Trouble) -> Trouble {
        match self {
            Trouble::Unplugged => Trouble::Unplugged,
            Trouble::Nothing
            | Trouble::HeldUp
            | Trouble::Behind
            | Trouble::Gap
            | Trouble::Leaks
            | Trouble::Held => next,
        }
    }
}

/// Whether the browser lets the sound run. Where it holds it, only a whole press gives it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browser {
    Runs,
    Holds,
}

/// Whether the browser keeps for the next visit how late this device is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Memory {
    /// It has not answered, or was not asked.
    Unknown,
    Keeps,
    /// It keeps nothing for this page, or has no room.
    Forgets,
}

/// What the audio thread answers a decision with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report {
    /// How many orders the audio thread has taken.
    pub popped: u32,
    pub reading: Reading,
    /// How often the browser had no sound ready in time; nothing where it does not count.
    pub missed: Option<u32>,
}

#[derive(Clone)]
pub struct Model {
    pub stage: Stage,
    /// "Do layers sound late?"
    pub late: Fold,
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
    News(News),
    /// Ask whether the recording that began at this sample has filled the tape.
    Fills(Sample),
    /// This sample is heard, and that recording may go on.
    Heard(Sample, Sample),
    Click,
    Broke,
    Late,
    Kept(Memory),
    /// Move the last layer by ear to where it lies on a device that is this late, and take this device for one.
    Move(Late),
}

/// The audio clock as it began, and the sample heard when it did.
#[derive(Clone, Copy, Debug)]
pub struct Begun {
    pub opened: Opened,
    pub heard: Sample,
    pub late: Late,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Microphone,
    Heard(Press),
    Told,
    Fills(Sample),
    Now(Sample),
    Kept,
}

viewtree::kinded!(Ask: Microphone, Heard, Told, Fills, Now, Kept);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stream {
    Sound,
}

viewtree::kinded!(Stream: Sound);

/// What the program posts: a question, an order as its bytes, or a number of samples.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Parcel {
    Question,
    Order(Vec<u8>),
    Samples(u32),
}

pub type Effect = prosopon::Effect<Ask, Parcel, Never>;
type Slot = prosopon::Slot<Never, Ask, Stream>;
type Input<B> = prosopon::Input<Never, Never, Ask, Stream, B>;

fn post(ask: Ask, path: &str, body: Parcel) -> Effect {
    Effect::Post {
        ask,
        path: path.to_owned(),
        body,
    }
}

/// `order` as the bytes that the port carries.
fn sent(room: Permission<Order, PRESSES>, order: &Order) -> Parcel {
    let mut bytes = vec![0; Order::LEN];
    room.send(order, &mut bytes);
    Parcel::Order(bytes)
}

impl Sounding {
    fn new(
        Begun {
            opened,
            heard,
            late,
        }: Begun,
    ) -> Self {
        Self {
            session: Session::open(Log::default(), opened, late),
            sends: Sends::default(),
            now: heard,
            told: Report {
                popped: 0,
                reading: Reading::REST,
                missed: None,
            },
            trouble: Trouble::Nothing,
            browser: Browser::Runs,
            memory: Memory::Unknown,
            clicks: Clicks::NotPlayed,
        }
    }

    #[must_use]
    pub fn phase(&self) -> Phase {
        self.session.phase(self.now)
    }

    fn decide(&mut self, press: Press, at: Sample) -> Vec<Effect> {
        self.now = self.now.max(at);
        let Some(room) = self.sends.reserve() else {
            self.trouble = self.trouble.then(Trouble::HeldUp);
            return Vec::new();
        };
        self.trouble = self.trouble.then(Trouble::Nothing);
        self.browser = Browser::Runs;
        let Some(pressed) = self.session.press(at, press) else {
            return Vec::new();
        };
        let sent = post(Ask::Told, SOUND, sent(room, &Order::Decided(pressed)));
        let full = match self.phase() {
            Phase::Recording { from, .. } => Some(self.fills(from)),
            Phase::Empty(_)
            | Phase::Stopped(_)
            | Phase::Playing { .. }
            | Phase::Overdubbing { .. } => None,
        };
        [sent].into_iter().chain(full).collect()
    }

    /// Asks again when a recording that began at `from` should have filled the tape. Nobody presses then, and the page
    /// has to say that it plays. The timer runs on the page's clock and the tape on the sound's, so the sound is asked.
    // A minute is below 2^32 milliseconds.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn fills(&self, from: Sample) -> Effect {
        let left = (from.0 + TAPE as u64).saturating_sub(self.now.0);
        Effect::Timer {
            ask: Ask::Fills(from),
            after: (self.session.rate().lasts(left).ceil() as u32).max(AGAIN),
        }
    }

    fn heard(&mut self, now: Sample, from: Sample) -> Vec<Effect> {
        self.now = self.now.max(now);
        match self.phase() {
            Phase::Recording { from: began, .. } if began == from => vec![self.fills(from)],
            Phase::Empty(_)
            | Phase::Recording { .. }
            | Phase::Stopped(_)
            | Phase::Playing { .. }
            | Phase::Overdubbing { .. } => Vec::new(),
        }
    }

    fn click(&mut self) -> Vec<Effect> {
        let Some(room) = self.sends.reserve() else {
            self.trouble = self.trouble.then(Trouble::HeldUp);
            return Vec::new();
        };
        self.clicks = Clicks::Playing;
        vec![post(Ask::Told, SOUND, sent(room, &Order::Click))]
    }

    /// From now on this device is late by `late`, also at the next visit.
    fn set_late(&mut self, late: Late) -> Effect {
        self.session.set_late(late);
        self.memory = Memory::Unknown;
        post(Ask::Kept, LATE, Parcel::Samples(late.samples()))
    }

    fn news(&mut self, news: News) -> Vec<Effect> {
        match news {
            News::Gap => self.trouble = self.trouble.then(Trouble::Gap),
            News::Leaks => self.trouble = self.trouble.then(Trouble::Leaks),
            News::Unplugged => self.trouble = self.trouble.then(Trouble::Unplugged),
            News::Unheard => self.clicks = Clicks::Unheard,
            News::Late { samples } => {
                let late = Late::clamped(samples);
                self.clicks = Clicks::Heard(late);
                return vec![self.set_late(late)];
            }
            News::Held { at } => {
                let stopped = match self.session.phase(Sample(at)) {
                    Phase::Empty(_) | Phase::Stopped(_) => self.trouble,
                    Phase::Recording { .. } | Phase::Playing { .. } | Phase::Overdubbing { .. } => {
                        Trouble::Held
                    }
                };
                let effects = self.decide(Press::Stop, Sample(at));
                self.trouble = self.trouble.then(stopped);
                self.browser = Browser::Holds;
                return effects;
            }
        }
        Vec::new()
    }

    fn hear(&mut self, told: Report) {
        self.sends.popped(told.popped);
        if told.reading.lost.forgotten > self.told.reading.lost.forgotten {
            self.trouble = self.trouble.then(Trouble::Behind);
        }
        self.told = told;
    }
}

/// The shortest wait before the sound is asked again, in milliseconds: while a phone holds it, it stands.
const AGAIN: u32 = 100;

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
            late: Fold::Shut,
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
            Msg::News(news) => model.sounding(|sounding| sounding.news(news)),
            Msg::Fills(from) => vec![post(Ask::Now(from), NOW, Parcel::Question)],
            Msg::Heard(now, from) => model.sounding(|sounding| sounding.heard(now, from)),
            Msg::Click => model.sounding(Sounding::click),
            Msg::Broke => {
                model.stage = Stage::Broken;
                Vec::new()
            }
            Msg::Late => {
                model.late = model.late.flip();
                Vec::new()
            }
            Msg::Kept(memory) => model.sounding(|sounding| {
                sounding.memory = memory;
                Vec::new()
            }),
            Msg::Move(late) => {
                let mut effects = model.sounding(|sounding| vec![sounding.set_late(late)]);
                effects.extend(Self::update(model, Msg::Press(Press::Move)));
                effects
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
    late: u32,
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
            late: Late::clamped(wire.late),
        })
    }
}

#[derive(FromJson)]
struct ReportWire {
    popped: u32,
    reading: Vec<u8>,
    missed: Option<u32>,
}

impl FromJson for Report {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let wire = ReportWire::read(at)?;
        Ok(Report {
            popped: wire.popped,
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
            ask: Ask::Fills(from),
            ..
        } => Some(Msg::Fills(from)),
        Input::Answered {
            ask: Ask::Now(from),
            answer,
        } => Some(answered(answer).map_or(Msg::Broke, |now| Msg::Heard(Sample(now), from))),
        // Where the browser keeps nothing, the number holds until the page is closed.
        Input::Answered {
            ask: Ask::Kept,
            answer,
        } => Some(Msg::Kept(match answer {
            Answer::Done { .. } => Memory::Keeps,
            Answer::Refused { .. } | Answer::Unreached => Memory::Forgets,
        })),
        Input::Heard {
            ask: Stream::Sound,
            frame,
            ..
        } => Some(prodrome_json::from_slice(frame.as_bytes()).map_or(Msg::Broke, Msg::News)),
        Input::Lost { ask: Stream::Sound } => Some(Msg::Broke),
        // The program does not ask the device to keep anything.
        Input::Opened { ask: Stream::Sound } | Input::Kept { .. } | Input::Added { .. } => None,
        Input::Context(never) => match never {},
        Input::Held { ask, .. } => match ask {},
    }
}

impl Hosted for Flooper {
    type Told = prosopon::Effect<Handle, Parcel, Never>;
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

#[cfg(test)]
mod tests {
    use super::Trouble;

    /// Nothing takes the place of a microphone that went away, and it takes the place of all else.
    #[test]
    fn a_microphone_that_went_away_stays_away() {
        for next in [
            Trouble::Nothing,
            Trouble::HeldUp,
            Trouble::Behind,
            Trouble::Gap,
            Trouble::Leaks,
            Trouble::Held,
        ] {
            assert_eq!(Trouble::Unplugged.then(next), Trouble::Unplugged);
            assert_eq!(next.then(Trouble::Unplugged), Trouble::Unplugged);
        }
    }
}
