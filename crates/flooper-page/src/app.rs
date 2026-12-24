//! The program of the page: what stands, and what it does with a press and with what it is told.

use clocked::{Crosses, Permission, Sends};
use components::disclosure::Fold;
use flooper::leak::Room;
use flooper::log::{
    Back, Instrument, Late, Log, Opened, Phase, Press, Rate, Sample, Session, TAPE, Wall,
};
use flooper::sound::{Order, PRESSES, Reading};
use flooper::tape::pieces;
use flooper::watch::Fault;
use prodrome_json::{At, FromJson, Refused};
use prosopon::{Never, Reply, answered};
use serde::Serialize;
use viewtree::host::Hosted;
use viewtree::{Answer, Beside, Handle, Moment, Node, Program, Subs};

use crate::watch::News;

/// Asks for the microphone, and starts the audio thread when it is there.
const MICROPHONE: &str = "/microphone";
/// Starts the audio thread without a microphone.
const STRINGS: &str = "/strings";
/// Asks for the microphone while the sound runs.
const JOIN: &str = "/join";
/// Says whose hands are heard: with the strings the keyboards and the page's own keys, and with the microphone none.
const PLAYS: &str = "/plays";
/// Asks for the MIDI keyboards.
const KEYBOARDS: &str = "/keyboards";
/// Asks for the sample that was heard at a moment.
const HEARD: &str = "/heard";
/// Asks for the sample that is heard now.
const NOW: &str = "/now";
/// Where an order goes to the audio thread, and where the page's script tells what is news of it.
const SOUND: &str = "/sound";
/// Keeps how late this device is for the next time.
const LATE: &str = "/late";
/// Keeps the loop for the next time.
const KEEP: &str = "/keep";

/// The page that stands.
#[derive(Clone)]
pub enum Stage {
    /// Before the sound, with what the device kept: a log that folds to a loop, or an empty one.
    Silent(Box<Log>, Quiet),
    Sounding(Box<Sounding>),
    /// The audio thread ended by itself, or did not begin.
    Broken,
}

/// Why nothing sounds yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quiet {
    /// Nothing was asked for.
    Ready,
    /// The browser asks the person for the microphone, for this press.
    Asked(Press),
    Without(Lack),
    /// The strings were chosen, and the sound begins.
    Strings,
}

/// Why the browser gives no way to a device: a microphone, or MIDI keyboards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    /// The person or the browser said no.
    Refused,
    /// There is none, or another program holds it.
    Missing,
}

/// How the page and the microphone stand while the sound runs. The person plays to the microphone only when it was there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Microphone {
    NotAsked,
    /// The browser asks the person for it.
    Asked,
    There,
    /// It went away. This lasts.
    Gone,
}

/// How the page and the MIDI keyboards stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Midi {
    NotAsked,
    /// The browser asks the person for them.
    Asked,
    Without(Lack),
    /// Those that are heard, by the names that the system gives them.
    Heard(Vec<String>),
}

/// Where the keys of the page begin: at a C.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Octave(u8);

impl Octave {
    /// The last one of which each key is among the 88 of the strings.
    const LAST: u8 = 6;

    /// The note of the first key, as MIDI counts them.
    #[must_use]
    pub fn first(self) -> u8 {
        12 * (self.0 + 1)
    }

    /// Its number in the name of a note.
    #[must_use]
    pub fn number(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn lower(self) -> Option<Octave> {
        (self.0 > 1).then(|| Octave(self.0 - 1))
    }

    #[must_use]
    pub fn higher(self) -> Option<Octave> {
        (self.0 < Self::LAST).then(|| Octave(self.0 + 1))
    }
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
    pub place: Place,
    pub microphone: Microphone,
    /// Whether the microphone hears the loop, as it was last told.
    room: Room,
    pub midi: Midi,
    pub octave: Octave,
    /// How often the device was asked to keep the loop.
    asked: u32,
}

/// Where the loop is, as it stands now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On the page alone.
    Here,
    /// On its way to the device, which was asked this ask.
    Leaving(u32),
    /// On the device too.
    Kept,
    /// The device has no room for it.
    NoRoom,
    /// The browser keeps nothing for this page.
    Barred,
    /// Another tab kept its own in the place of this one.
    Elsewhere,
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
    /// The sound went wrong, as it can on any host.
    Sound(Fault),
    /// The browser held the sound, and the loop was stopped.
    Held,
    /// The microphone was asked for beside the strings, and there is none.
    Without(Lack),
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
    /// Ask for the microphone, and do this press when it is there.
    Begin(Press),
    /// The sound has begun, with what was asked for.
    Began(Begun),
    Lacks(Lack),
    Choose(Instrument),
    /// The microphone is there while the sound runs, and it is this late.
    Joined(Late),
    NotJoined(Lack),
    Lower,
    Higher,
    /// Ask for the MIDI keyboards.
    Midi,
    Keyboards(Midi),
    /// The person pressed at this moment; which sample was that?
    Press(Press, Moment),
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
    /// The device answered this ask to keep the loop.
    Placed(u32, Place),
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
    /// Whether the sound begins.
    Open,
    Join,
    Plays,
    Keyboards,
    Heard(Press),
    Told,
    Fills(Sample),
    Now(Sample),
    Kept,
    /// Whether the loop is kept, by the number of the ask.
    Placed(u32),
}

viewtree::kinded!(Ask: Open, Join, Plays, Keyboards, Heard, Told, Fills, Now, Kept, Placed);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stream {
    Sound,
}

viewtree::kinded!(Stream: Sound);

/// What the program posts: a question, the name of an instrument, an order as its bytes, a number of samples, a moment, or what is to be kept of the loop beside its
/// samples.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Parcel {
    Question,
    Plays(&'static str),
    Order(Vec<u8>),
    Samples(u32),
    Moment(i64),
    Loop {
        /// How many recordings had begun when the loop was so.
        begun: u32,
        pieces: Vec<u32>,
        events: Vec<String>,
    },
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
        log: Log,
        Begun {
            opened,
            heard,
            late,
        }: Begun,
        microphone: Microphone,
    ) -> Self {
        Self {
            session: Session::open(log, opened, late),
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
            place: Place::Kept,
            asked: 0,
            microphone,
            room: Room::Apart,
            midi: Midi::NotAsked,
            octave: Octave(3),
        }
    }

    /// From now on the person plays this, and only its hands are heard.
    fn play(&mut self, plays: Instrument) -> Vec<Effect> {
        self.session.choose(plays);
        self.trouble = Trouble::Nothing;
        self.leaks();
        let name = match plays {
            Instrument::Microphone => "Microphone",
            Instrument::Strings => "Strings",
        };
        vec![post(Ask::Plays, PLAYS, Parcel::Plays(name))]
    }

    /// Warns of a loop that comes back by the microphone, for a person who plays to it.
    fn leaks(&mut self) {
        if (self.session.plays(), self.room) == (Instrument::Microphone, Room::Leaks) {
            self.trouble = Trouble::Sound(Fault::Leaks);
        }
    }

    fn choose(&mut self, plays: Instrument) -> Vec<Effect> {
        match (plays, self.microphone) {
            (Instrument::Strings, _)
            | (Instrument::Microphone, Microphone::There | Microphone::Gone) => self.play(plays),
            (Instrument::Microphone, Microphone::NotAsked) => {
                self.microphone = Microphone::Asked;
                self.trouble = Trouble::Nothing;
                vec![post(Ask::Join, JOIN, Parcel::Question)]
            }
            (Instrument::Microphone, Microphone::Asked) => Vec::new(),
        }
    }

    /// The microphone is there. What is being recorded of the strings goes on.
    fn joined(&mut self, late: Late) -> Vec<Effect> {
        self.microphone = Microphone::There;
        self.session.set_late(late);
        if self.phase().records() {
            Vec::new()
        } else {
            self.play(Instrument::Microphone)
        }
    }

    #[must_use]
    pub fn phase(&self) -> Phase {
        self.session.phase(self.now)
    }

    fn decide(&mut self, press: Press, at: Sample) -> Vec<Effect> {
        let before = self.phase();
        self.now = self.now.max(at);
        let Some(room) = self.sends.reserve() else {
            self.trouble = Trouble::Sound(Fault::HeldUp);
            return Vec::new();
        };
        self.trouble = Trouble::Nothing;
        let Some(pressed) = self.session.press(at, press) else {
            return Vec::new();
        };
        let sent = post(Ask::Told, SOUND, sent(room, &Order::Decided(pressed)));
        let keeps = self.keeps(before);
        let full = match self.phase() {
            Phase::Recording { from, .. } => Some(self.fills(from)),
            Phase::Empty(_)
            | Phase::Stopped(_)
            | Phase::Playing { .. }
            | Phase::Overdubbing { .. } => None,
        };
        [sent].into_iter().chain(full).chain(keeps).collect()
    }

    /// Asks the device to keep the loop, where it is no longer as the device has it, or was refused. A recording is kept when
    /// it has ended.
    fn keeps(&mut self, before: Phase) -> Option<Effect> {
        let after = self.phase();
        let looped = match after {
            Phase::Recording { .. } | Phase::Overdubbing { .. } => {
                self.place = Place::Here;
                return None;
            }
            Phase::Empty(Back::Nothing) => return None,
            // Who clears the loop in front of them does not mean the one of another tab.
            Phase::Empty(Back::Cleared(_)) if self.place == Place::Elsewhere => return None,
            Phase::Empty(Back::Cleared(looped))
            | Phase::Stopped(looped)
            | Phase::Playing { looped, .. } => looped,
        };
        let same = before.reopened() == after.reopened();
        match self.place {
            Place::Leaving(_) | Place::Kept if same => return None,
            Place::Leaving(_)
            | Place::Kept
            | Place::Here
            | Place::NoRoom
            | Place::Barred
            | Place::Elsewhere => {}
        }
        self.asked += 1;
        self.place = Place::Leaving(self.asked);
        let body = Parcel::Loop {
            begun: self.session.begun(),
            pieces: pieces(looped.len),
            events: self.session.log().prints(),
        };
        Some(post(Ask::Placed(self.asked), KEEP, body))
    }

    /// The answer to an ask. The loop has changed since every ask but the last.
    fn placed(&mut self, asked: u32, place: Place) {
        if self.place == Place::Leaving(asked) {
            self.place = place;
        }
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

    /// When the recording that began at `from` has filled the tape, it is ended as if the person had pressed.
    fn heard(&mut self, now: Sample, from: Sample) -> Vec<Effect> {
        let records =
            |phase| matches!(phase, Phase::Recording { from: began, .. } if began == from);
        if !records(self.phase()) {
            return Vec::new();
        }
        self.now = self.now.max(now);
        if records(self.phase()) {
            vec![self.fills(from)]
        } else {
            self.decide(Press::Play, now)
        }
    }

    fn click(&mut self) -> Vec<Effect> {
        let Some(room) = self.sends.reserve() else {
            self.trouble = Trouble::Sound(Fault::HeldUp);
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
            News::Gap => self.trouble = Trouble::Sound(Fault::Gap),
            News::Leaks => {
                self.room = Room::Leaks;
                self.leaks();
            }
            News::Apart => self.room = Room::Apart,
            News::Unplugged => self.microphone = Microphone::Gone,
            News::Keyboards { names } => self.midi = Midi::Heard(names),
            News::Runs => self.browser = Browser::Runs,
            News::Elsewhere => self.place = Place::Elsewhere,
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
                self.trouble = stopped;
                self.browser = Browser::Holds;
                return effects;
            }
        }
        Vec::new()
    }

    fn hear(&mut self, told: Report) {
        self.sends.popped(told.popped);
        if told.reading.fell_behind(self.told.reading) {
            self.trouble = Trouble::Sound(Fault::Behind);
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
    type Flags = Before;
    type Slot = Slot;
    type Sub = prosopon::Sub<Never, Never>;

    fn init(Before(log): Before) -> (Model, Vec<Effect>) {
        let model = Model {
            stage: Stage::Silent(Box::new(log), Quiet::Ready),
            late: Fold::Shut,
        };
        (model, Vec::new())
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Begin(press) => model.silent(|quiet| {
                *quiet = Quiet::Asked(press);
                vec![post(Ask::Open, MICROPHONE, Parcel::Question)]
            }),
            Msg::Began(begun) => {
                let Stage::Silent(log, quiet) = &mut model.stage else {
                    return Vec::new();
                };
                let mut open = |microphone| {
                    let log = std::mem::take(&mut **log);
                    Box::new(Sounding::new(log, begun, microphone))
                };
                let (sounding, effects) = match *quiet {
                    Quiet::Asked(press) => {
                        let mut sounding = open(Microphone::There);
                        let effects = sounding.decide(press, begun.heard);
                        (sounding, effects)
                    }
                    Quiet::Strings => {
                        let mut sounding = open(Microphone::NotAsked);
                        let effects = sounding.play(Instrument::Strings);
                        (sounding, effects)
                    }
                    Quiet::Ready | Quiet::Without(_) => return Vec::new(),
                };
                model.stage = Stage::Sounding(sounding);
                effects
            }
            Msg::Lacks(lack) => model.silent(|quiet| {
                *quiet = Quiet::Without(lack);
                Vec::new()
            }),
            Msg::Choose(plays) => match &mut model.stage {
                Stage::Sounding(sounding) => sounding.choose(plays),
                Stage::Silent(_, quiet) => match plays {
                    Instrument::Strings => {
                        *quiet = Quiet::Strings;
                        vec![post(Ask::Open, STRINGS, Parcel::Question)]
                    }
                    Instrument::Microphone => Vec::new(),
                },
                Stage::Broken => Vec::new(),
            },
            Msg::Joined(late) => model.sounding(|sounding| sounding.joined(late)),
            Msg::NotJoined(lack) => model.sounding(|sounding| {
                sounding.microphone = Microphone::NotAsked;
                sounding.trouble = Trouble::Without(lack);
                Vec::new()
            }),
            Msg::Lower => model.sounding(|sounding| {
                sounding.octave = sounding.octave.lower().unwrap_or(sounding.octave);
                Vec::new()
            }),
            Msg::Higher => model.sounding(|sounding| {
                sounding.octave = sounding.octave.higher().unwrap_or(sounding.octave);
                Vec::new()
            }),
            Msg::Midi => model.sounding(|sounding| {
                sounding.midi = Midi::Asked;
                vec![post(Ask::Keyboards, KEYBOARDS, Parcel::Question)]
            }),
            Msg::Keyboards(midi) => model.sounding(|sounding| {
                sounding.midi = midi;
                Vec::new()
            }),
            Msg::Press(press, Moment(at)) => {
                vec![post(Ask::Heard(press), HEARD, Parcel::Moment(at))]
            }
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
            Msg::Placed(asked, place) => model.sounding(|sounding| {
                sounding.placed(asked, place);
                Vec::new()
            }),
            Msg::Move(late) => {
                let mut effects = model.sounding(|sounding| vec![sounding.set_late(late)]);
                effects.push(post(Ask::Heard(Press::Move), NOW, Parcel::Question));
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
            Stage::Silent(..) | Stage::Broken => None,
        };
        sound.into_iter().collect()
    }
}

impl Model {
    /// Does `then` while the sound runs. What was asked before it broke is answered to nobody.
    fn sounding(&mut self, then: impl FnOnce(&mut Sounding) -> Vec<Effect>) -> Vec<Effect> {
        match &mut self.stage {
            Stage::Sounding(sounding) => then(sounding),
            Stage::Silent(..) | Stage::Broken => Vec::new(),
        }
    }

    fn silent(&mut self, then: impl FnOnce(&mut Quiet) -> Vec<Effect>) -> Vec<Effect> {
        match &mut self.stage {
            Stage::Silent(_, quiet) => then(quiet),
            Stage::Sounding(_) | Stage::Broken => Vec::new(),
        }
    }
}

/// The log that the device kept, which the page's script tells as its prints; an empty one when it kept none.
pub struct Before(Log);

impl FromJson for Before {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        Log::parse(&at.read::<Vec<String>>()?)
            .map(Before)
            .ok_or_else(|| Refused::message(&"the prints are no log"))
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

/// What the page's script answers when the person said no to a device, and when there is none.
const REFUSED: u16 = 403;
const MISSING: u16 = 404;

/// What it answers when another tab took the place of the loop, when another recording began before it was kept, and when
/// the device has no room.
const TAKEN: u16 = 409;
const GONE: u16 = 410;
const FULL: u16 = 507;

/// Why there is no such device, where that is the answer.
fn lacks(answer: &Answer) -> Option<Lack> {
    match answer {
        Answer::Refused { status, .. } => match *status {
            REFUSED => Some(Lack::Refused),
            MISSING => Some(Lack::Missing),
            _ => None,
        },
        Answer::Unreached | Answer::Done { .. } => None,
    }
}

/// What the page says, read once.
fn heard(input: Input<viewtree::Text>) -> Option<Msg> {
    match input {
        Input::Answered {
            ask: Ask::Open,
            answer,
        } => Some(match lacks(&answer) {
            Some(lack) => Msg::Lacks(lack),
            None => answered(answer).map_or(Msg::Broke, Msg::Began),
        }),
        // The sound runs, whatever keeps the microphone from it.
        Input::Answered {
            ask: Ask::Join,
            answer,
        } => Some(match lacks(&answer) {
            Some(lack) => Msg::NotJoined(lack),
            None => answered(answer).map_or(Msg::NotJoined(Lack::Missing), |samples| {
                Msg::Joined(Late::clamped(samples))
            }),
        }),
        Input::Answered {
            ask: Ask::Keyboards,
            answer,
        } => Some(Msg::Keyboards(match lacks(&answer) {
            Some(lack) => Midi::Without(lack),
            None => answered(answer).map_or(Midi::Without(Lack::Missing), Midi::Heard),
        })),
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
        Input::Answered {
            ask: Ask::Placed(asked),
            answer,
        } => match answer {
            Answer::Refused { status, .. } if status == GONE => None,
            Answer::Refused { status, .. } if status == FULL => {
                Some(Msg::Placed(asked, Place::NoRoom))
            }
            Answer::Refused { status, .. } if status == TAKEN => {
                Some(Msg::Placed(asked, Place::Elsewhere))
            }
            Answer::Refused { .. } | Answer::Unreached => Some(Msg::Placed(asked, Place::Barred)),
            Answer::Done { .. } => Some(Msg::Placed(asked, Place::Kept)),
        },
        Input::Heard {
            ask: Stream::Sound,
            frame,
            ..
        } => Some(prodrome_json::from_slice(frame.as_bytes()).map_or(Msg::Broke, Msg::News)),
        Input::Lost { ask: Stream::Sound } => Some(Msg::Broke),
        // What the hands do is told by the sound. The program does not ask the device to keep anything, and it has one place, so a move of the address goes nowhere.
        Input::Answered {
            ask: Ask::Plays, ..
        }
        | Input::Opened { ask: Stream::Sound }
        | Input::Kept { .. }
        | Input::Added { .. }
        | Input::Moved { .. } => None,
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
    use std::num::NonZeroU32;

    use proptest::prelude::*;
    use viewtree::Program;

    use super::*;

    fn placed(model: &Model) -> Place {
        match &model.stage {
            Stage::Sounding(sounding) => sounding.place,
            Stage::Silent(..) | Stage::Broken => panic!("it sounds"),
        }
    }

    /// The asks to keep the loop that are among `effects`.
    fn asks(effects: &[Effect]) -> Vec<u32> {
        let asked = |effect: &Effect| match effect {
            Effect::Post {
                ask: Ask::Placed(asked),
                ..
            } => Some(*asked),
            _ => None,
        };
        effects.iter().filter_map(asked).collect()
    }

    proptest! {
        /// A layer is undone while it is still on its way to the device. Whatever the two answers are, and in whichever order
        /// they come, the place is what the device said of the loop without the layer.
        #[test]
        fn the_place_is_what_the_last_ask_was_answered(
            answers in proptest::sample::subsequence(vec![Place::Kept, Place::NoRoom, Place::Barred, Place::Elsewhere], 2).prop_shuffle(),
            swapped: bool,
        ) {
            let (mut model, _) = Flooper::init(Before(Log::default()));
            let begun = Begun {
                opened: Opened { rate: Rate(NonZeroU32::new(48_000).unwrap()), began: Wall(0) },
                heard: Sample(0),
                late: Late::NONE,
            };
            Flooper::update(&mut model, Msg::Begin(Press::Record));
            Flooper::update(&mut model, Msg::Began(begun));
            let mut asked = Vec::new();
            for (at, press) in [(10_000, Press::Play), (20_000, Press::Overdub), (30_000, Press::Play), (40_000, Press::Undo)] {
                asked.extend(asks(&Flooper::update(&mut model, Msg::Decide(press, Sample(at)))));
            }
            let [_, layer, undone] = asked[..] else { panic!("{asked:?}") };
            let mut told = [(layer, answers[0]), (undone, answers[1])];
            if swapped {
                told.reverse();
            }
            for (asked, place) in told {
                Flooper::update(&mut model, Msg::Placed(asked, place));
                prop_assert!(asked == undone || placed(&model) != place);
            }
            prop_assert_eq!(placed(&model), answers[1]);
        }
    }
}
