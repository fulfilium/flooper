//! The program of the page: what stands, and what it does with a press and with what it is told.

use clocked::{Crosses, Permission, Sends};
use components::disclosure::Fold;
use components::{Keyboard, Pressed};
use flooper::leak::Room;
use flooper::log::{
    Back, Instrument, Late, Log, Opened, Phase, Press, Rate, Sample, Session, TAPE, Wall,
};
use flooper::sound::{Order, PRESSES, Reading};
use flooper::tape::pieces;
use flooper::watch::Fault;
use prodrome_json::{At, FromJson, Refused};
use prosopon::{Asks, Keeping, Never, Reply, Waits};
use serde::Serialize;
use viewtree::host::Hosted;
use viewtree::{Beside, Handle, Moment, Node, Program, Subs};

use crate::watch::News;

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, FromJson)]
pub enum Lack {
    /// The person or the browser said no.
    Refused,
    /// There is none, or another program holds it.
    Missing,
}

/// How the page and the microphone stand while the sound runs. One that went away can be asked for as if it never was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    NotAsked,
    /// The browser asks the person for it.
    Asked(Wish),
    There,
}

/// What is done when the microphone is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Nothing: the person did something else meanwhile.
    Nothing,
    /// It is what the person plays from then on, and nothing more.
    Plays,
    Press(Press),
    Clicks,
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
    pub fn lower(self) -> Octave {
        Octave((self.0 - 1).max(1))
    }

    #[must_use]
    pub fn higher(self) -> Octave {
        Octave((self.0 + 1).min(Self::LAST))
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
    pub access: Access,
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
    /// The microphone was asked for while the sound runs, and there is none.
    Without(Lack),
    /// The microphone went away while it was what the person plays.
    Unplugged,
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
    pub keyboard: Keyboard,
}

#[derive(Clone)]
pub enum Msg {
    /// Ask for the microphone, and do this press when it is there.
    Begin(Press),
    /// The sound has begun, with what was asked for.
    Began(Begun),
    Lacks(Lack),
    Choose(Instrument),
    /// The microphone is there while the sound runs, when this sample is heard, and it is this late.
    Joined(Sample, Late),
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
    Move(Late, Moment),
    /// A key, or a press of what has one.
    Keys(Pressed<Msg>),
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
    Microphone(Waits<(), Microphone>),
    Strings(Waits<(), Begun>),
    Join(Waits<(), Joined>),
    Keyboards(Waits<(), Plugged>),
    /// Which sample was heard, for this press.
    Heard(Waits<Press, u64>),
    Told(Waits<(), Report>),
    Fills(Sample),
    Now(Waits<Sample, u64>),
    /// Whether how late this device is was kept.
    Kept(Waits<(), Keeping>),
    /// Whether the loop is kept, by the number of the ask.
    Placed(Waits<u32, Came>),
}

viewtree::kinded!(Ask: Microphone, Strings, Join, Keyboards, Heard, Told, Fills, Now, Kept, Placed);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stream {
    Sound(Waits<(), News>),
}

viewtree::kinded!(Stream: Sound);

/// What this program asks of its own page's script, with an ask an `A`. `web/page/flooper.d.ts` says the same to the
/// script.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
pub enum Own<A> {
    /// Ask for the microphone, and start the audio thread when it is there.
    Microphone { ask: Waits<A, Microphone> },
    /// Start the audio thread without a microphone.
    Strings { ask: Waits<A, Begun> },
    /// Ask for the microphone while the sound runs.
    Join { ask: Waits<A, Joined> },
    /// Ask for the MIDI keyboards.
    Keyboards { ask: Waits<A, Plugged> },
    /// The sample that was heard at this moment.
    Heard { ask: Waits<A, u64>, moment: i64 },
    /// The sample that is heard now.
    Now { ask: Waits<A, u64> },
    /// An order for the audio thread, as its bytes. The answer is the permission for the next.
    Order {
        ask: Waits<A, Report>,
        order: Vec<u8>,
    },
    /// Keep how late this device is for the next time.
    Late {
        ask: Waits<A, Keeping>,
        samples: u32,
    },
    /// Keep the loop for the next time: what is to be kept of it beside its samples.
    Loop {
        ask: Waits<A, Came>,
        /// How many recordings had begun when the loop was so.
        begun: u32,
        pieces: Vec<u32>,
        events: Vec<String>,
    },
}

impl<A, B> Asks<A, B> for Own<A> {
    type Mapped = Own<B>;

    fn map(self, f: &mut impl FnMut(A) -> B) -> Own<B> {
        match self {
            Own::Microphone { ask } => Own::Microphone { ask: ask.map(f) },
            Own::Strings { ask } => Own::Strings { ask: ask.map(f) },
            Own::Join { ask } => Own::Join { ask: ask.map(f) },
            Own::Keyboards { ask } => Own::Keyboards { ask: ask.map(f) },
            Own::Heard { ask, moment } => Own::Heard {
                ask: ask.map(f),
                moment,
            },
            Own::Now { ask } => Own::Now { ask: ask.map(f) },
            Own::Order { ask, order } => Own::Order {
                ask: ask.map(f),
                order,
            },
            Own::Late { ask, samples } => Own::Late {
                ask: ask.map(f),
                samples,
            },
            Own::Loop {
                ask,
                begun,
                pieces,
                events,
            } => Own::Loop {
                ask: ask.map(f),
                begun,
                pieces,
                events,
            },
        }
    }
}

/// What came of asking for the microphone.
#[derive(FromJson)]
#[serde(tag = "type")]
pub enum Microphone {
    Began { begun: Begun },
    Lacks { lack: Lack },
}

/// What came of asking for it while the sound runs, with the sample that was heard then, and how many samples late it is.
#[derive(FromJson)]
#[serde(tag = "type")]
pub enum Joined {
    There { heard: u64, late: u32 },
    Lacks { lack: Lack },
}

/// What came of asking for the MIDI keyboards: those that are heard, by the names that the system gives them.
#[derive(FromJson)]
#[serde(tag = "type")]
pub enum Plugged {
    Heard { names: Vec<String> },
    Lacks { lack: Lack },
}

/// What came of keeping the loop: the device may have no room or not let us, and another recording may have begun
/// meanwhile.
#[derive(Clone, Copy, FromJson)]
pub enum Came {
    Kept,
    NoRoom,
    Barred,
    Gone,
}

pub type Effect = prosopon::Effect<Ask, Never, Own<Ask>>;
type Slot = prosopon::Slot<Never, Ask, Stream>;
type Input<B> = prosopon::Input<Never, Never, Ask, Stream, B>;

/// The order, in the bytes that the port carries.
fn sent(room: Permission<Order, PRESSES>, order: &Order) -> Effect {
    let mut bytes = vec![0; Order::LEN];
    room.send(order, &mut bytes);
    Effect::Other(Own::Order {
        ask: Waits::with(Ask::Told, ()),
        order: bytes,
    })
}

impl Sounding {
    fn new(
        log: Log,
        Begun {
            opened,
            heard,
            late,
        }: Begun,
        access: Access,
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
            access,
            room: Room::Apart,
            midi: Midi::NotAsked,
            octave: Octave(3),
        }
    }

    /// From now on the person plays this.
    fn play(&mut self, plays: Instrument) -> Vec<Effect> {
        let Some(room) = self.sends.reserve() else {
            self.trouble = Trouble::Sound(Fault::HeldUp);
            return Vec::new();
        };
        let sent = sent(room, &Order::Plays(plays));
        self.session.choose(plays);
        self.trouble = Trouble::Nothing;
        self.leaks();
        vec![sent]
    }

    /// Warns of a loop that comes back by the microphone, for a person who plays to it.
    fn leaks(&mut self) {
        if let Some(fault) = Fault::of(self.room, self.session.plays()) {
            self.trouble = Trouble::Sound(fault);
        }
    }

    fn choose(&mut self, plays: Instrument) -> Vec<Effect> {
        match (plays, self.access) {
            (Instrument::Strings, _) | (Instrument::Microphone, Access::There) => {
                self.withdraw();
                self.play(plays)
            }
            (Instrument::Microphone, Access::NotAsked | Access::Asked(_)) => self.ask(Wish::Plays),
        }
    }

    /// Asks for the microphone, to do this when it is there.
    fn ask(&mut self, wish: Wish) -> Vec<Effect> {
        self.trouble = Trouble::Nothing;
        match std::mem::replace(&mut self.access, Access::Asked(wish)) {
            Access::Asked(_) => Vec::new(),
            Access::NotAsked | Access::There => vec![Effect::Other(Own::Join {
                ask: Waits::with(Ask::Join, ()),
            })],
        }
    }

    /// Who does something else while the browser asks no longer waits for what the disc or the clicks were to do.
    fn withdraw(&mut self) {
        self.access = match self.access {
            Access::Asked(Wish::Press(_) | Wish::Clicks) => Access::Asked(Wish::Nothing),
            Access::Asked(Wish::Nothing | Wish::Plays) | Access::NotAsked | Access::There => {
                self.access
            }
        };
    }

    /// Whether what the person plays can be heard.
    fn listens(&self) -> bool {
        match self.session.plays() {
            Instrument::Strings => true,
            Instrument::Microphone => self.access == Access::There,
        }
    }

    /// The microphone is there. What is being recorded of the strings goes on.
    fn joined(&mut self, now: Sample, late: Late) -> Vec<Effect> {
        let Access::Asked(wish) = std::mem::replace(&mut self.access, Access::There) else {
            return Vec::new();
        };
        self.session.set_late(late);
        if self.phase().records() {
            return Vec::new();
        }
        match wish {
            Wish::Nothing => Vec::new(),
            Wish::Plays => self.play(Instrument::Microphone),
            Wish::Press(press) => self.decide(press, now),
            Wish::Clicks => self.click(),
        }
    }

    /// Whether this press waits for a microphone that is not there, because it records.
    #[must_use]
    pub fn asks(&self, press: Press) -> bool {
        match press {
            Press::Record | Press::Overdub => !self.listens(),
            Press::Stop
            | Press::Play
            | Press::Clear
            | Press::Undo
            | Press::PutBack
            | Press::Move => false,
        }
    }

    fn press(&mut self, press: Press, at: Sample) -> Vec<Effect> {
        if self.asks(press) {
            self.ask(Wish::Press(press))
        } else {
            self.decide(press, at)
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
        let sent = sent(room, &Order::Decided(pressed));
        self.withdraw();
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
        Some(Effect::Other(Own::Loop {
            ask: Waits::with(Ask::Placed, self.asked),
            begun: self.session.begun(),
            pieces: pieces(looped.len),
            events: self.session.log().prints(),
        }))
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
        if !self.listens() {
            return self.ask(Wish::Clicks);
        }
        let Some(room) = self.sends.reserve() else {
            self.trouble = Trouble::Sound(Fault::HeldUp);
            return Vec::new();
        };
        self.clicks = Clicks::Playing;
        vec![sent(room, &Order::Click)]
    }

    /// From now on this device is late by `late`, also at the next visit.
    fn set_late(&mut self, late: Late) -> Effect {
        self.session.set_late(late);
        self.memory = Memory::Unknown;
        Effect::Other(Own::Late {
            ask: Waits::with(Ask::Kept, ()),
            samples: late.samples(),
        })
    }

    fn news(&mut self, news: News) -> Vec<Effect> {
        match news {
            News::Gap => self.trouble = Trouble::Sound(Fault::Gap),
            News::Leaks => {
                self.room = Room::Leaks;
                self.leaks();
            }
            News::Apart => self.room = Room::Apart,
            News::Unplugged => {
                self.access = Access::NotAsked;
                if !self.listens() {
                    self.trouble = Trouble::Unplugged;
                }
            }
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
                self.withdraw();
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
    type Sub = prosopon::Sub<Never, Waits<&'static str, News>>;

    fn init(Before(log): Before) -> (Model, Vec<Effect>) {
        let model = Model {
            stage: Stage::Silent(Box::new(log), Quiet::Ready),
            late: Fold::Shut,
            keyboard: Keyboard::default(),
        };
        (model, Vec::new())
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Keys(pressed) => match model.keyboard.heard(pressed) {
                Some(msg) => Self::update(model, msg),
                None => Vec::new(),
            },
            Msg::Begin(press) => model.silent(|quiet| {
                *quiet = Quiet::Asked(press);
                vec![Effect::Other(Own::Microphone {
                    ask: Waits::with(Ask::Microphone, ()),
                })]
            }),
            Msg::Began(begun) => model.began(begun),
            Msg::Lacks(lack) => model.silent(|quiet| {
                *quiet = Quiet::Without(lack);
                Vec::new()
            }),
            Msg::Choose(plays) => model.choose(plays),
            Msg::Joined(now, late) => model.sounding(|sounding| sounding.joined(now, late)),
            Msg::NotJoined(lack) => model.sounding(|sounding| {
                sounding.access = Access::NotAsked;
                sounding.trouble = Trouble::Without(lack);
                Vec::new()
            }),
            Msg::Lower => model.sounding(|sounding| {
                sounding.octave = sounding.octave.lower();
                Vec::new()
            }),
            Msg::Higher => model.sounding(|sounding| {
                sounding.octave = sounding.octave.higher();
                Vec::new()
            }),
            Msg::Midi => model.sounding(|sounding| {
                sounding.midi = Midi::Asked;
                vec![Effect::Other(Own::Keyboards {
                    ask: Waits::with(Ask::Keyboards, ()),
                })]
            }),
            Msg::Keyboards(midi) => model.sounding(|sounding| {
                sounding.midi = midi;
                Vec::new()
            }),
            Msg::Press(press, Moment(moment)) => vec![Effect::Other(Own::Heard {
                ask: Waits::with(Ask::Heard, press),
                moment,
            })],
            Msg::Decide(press, at) => model.sounding(|sounding| sounding.press(press, at)),
            Msg::Told(report) => model.sounding(|sounding| {
                sounding.hear(report);
                Vec::new()
            }),
            Msg::News(news) => model.sounding(|sounding| sounding.news(news)),
            Msg::Fills(from) => vec![Effect::Other(Own::Now {
                ask: Waits::with(Ask::Now, from),
            })],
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
            Msg::Move(late, at) => {
                let mut effects = model.sounding(|sounding| vec![sounding.set_late(late)]);
                effects.extend(Self::update(model, Msg::Press(Press::Move, at)));
                effects
            }
        }
    }

    fn view(model: &Model) -> Node<Msg> {
        crate::view::page(model)
    }

    fn subscriptions(model: &Model) -> Subs<Slot, Self::Sub> {
        let sound = match model.stage {
            Stage::Sounding(_) => Some(prosopon::says(Stream::Sound, (), "sound")),
            Stage::Silent(..) | Stage::Broken => None,
        };
        sound.into_iter().collect()
    }
}

impl Model {
    /// The sound has begun, with what was asked for.
    fn began(&mut self, begun: Begun) -> Vec<Effect> {
        let Stage::Silent(log, quiet) = &mut self.stage else {
            return Vec::new();
        };
        let mut open = |access| {
            let log = std::mem::take(&mut **log);
            Box::new(Sounding::new(log, begun, access))
        };
        let (sounding, effects) = match *quiet {
            Quiet::Asked(press) => {
                let mut sounding = open(Access::There);
                let effects = sounding.decide(press, begun.heard);
                (sounding, effects)
            }
            Quiet::Strings => {
                let mut sounding = open(Access::NotAsked);
                let effects = sounding.play(Instrument::Strings);
                (sounding, effects)
            }
            Quiet::Ready | Quiet::Without(_) => return Vec::new(),
        };
        self.stage = Stage::Sounding(sounding);
        effects
    }

    fn choose(&mut self, plays: Instrument) -> Vec<Effect> {
        match &mut self.stage {
            Stage::Sounding(sounding) => sounding.choose(plays),
            Stage::Silent(_, quiet) => match plays {
                Instrument::Strings => {
                    *quiet = Quiet::Strings;
                    vec![Effect::Other(Own::Strings {
                        ask: Waits::with(Ask::Strings, ()),
                    })]
                }
                Instrument::Microphone => Vec::new(),
            },
            Stage::Broken => Vec::new(),
        }
    }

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

/// What the page says, read once.
fn heard(input: Input<viewtree::Text>) -> Option<Msg> {
    match input {
        Input::Answered { ask, answer } => Some(match ask {
            Ask::Microphone(ask) => ask
                .answered(answer)
                .1
                .map_or(Msg::Broke, |came| match came {
                    Microphone::Began { begun } => Msg::Began(begun),
                    Microphone::Lacks { lack } => Msg::Lacks(lack),
                }),
            Ask::Strings(ask) => ask.answered(answer).1.map_or(Msg::Broke, Msg::Began),
            // The sound runs, whatever keeps the microphone from it.
            Ask::Join(ask) => match ask.answered(answer).1 {
                Ok(Joined::There { heard, late }) => {
                    Msg::Joined(Sample(heard), Late::clamped(late))
                }
                Ok(Joined::Lacks { lack }) => Msg::NotJoined(lack),
                Err(_) => Msg::NotJoined(Lack::Missing),
            },
            Ask::Keyboards(ask) => Msg::Keyboards(match ask.answered(answer).1 {
                Ok(Plugged::Heard { names }) => Midi::Heard(names),
                Ok(Plugged::Lacks { lack }) => Midi::Without(lack),
                Err(_) => Midi::Without(Lack::Missing),
            }),
            Ask::Heard(ask) => {
                let (press, at) = ask.answered(answer);
                at.map_or(Msg::Broke, |at| Msg::Decide(press, Sample(at)))
            }
            Ask::Told(ask) => ask.answered(answer).1.map_or(Msg::Broke, Msg::Told),
            Ask::Fills(from) => Msg::Fills(from),
            Ask::Now(ask) => {
                let (from, now) = ask.answered(answer);
                now.map_or(Msg::Broke, |now| Msg::Heard(Sample(now), from))
            }
            // Where the browser keeps nothing, the number holds until the page is closed.
            Ask::Kept(ask) => Msg::Kept(match ask.answered(answer).1 {
                Ok(Keeping::Kept) => Memory::Keeps,
                Ok(Keeping::Unkept(_)) | Err(_) => Memory::Forgets,
            }),
            Ask::Placed(ask) => {
                let (asked, came) = ask.answered(answer);
                let place = match came {
                    Ok(Came::Kept) => Place::Kept,
                    Ok(Came::NoRoom) => Place::NoRoom,
                    Ok(Came::Barred) | Err(_) => Place::Barred,
                    Ok(Came::Gone) => return None,
                };
                Msg::Placed(asked, place)
            }
        }),
        Input::Heard {
            ask: Stream::Sound(ask),
            frame,
            ..
        } => Some(ask.heard(&frame).1.map_or(Msg::Broke, Msg::News)),
        Input::Lost {
            ask: Stream::Sound(_),
        } => Some(Msg::Broke),
        // The program does not ask the device to keep anything, and it has one place, so a move of the address goes nowhere.
        Input::Opened {
            ask: Stream::Sound(_),
        }
        | Input::Kept { .. }
        | Input::Changed { .. }
        | Input::Moved { .. } => None,
        Input::Context(never) => match never {},
        Input::Held { ask, .. } => match ask {},
    }
}

impl Hosted for Flooper {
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

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use proptest::prelude::*;
    use viewtree::{Answer, Program};

    use super::*;

    fn placed(model: &Model) -> Place {
        match &model.stage {
            Stage::Sounding(sounding) => sounding.place,
            Stage::Silent(..) | Stage::Broken => panic!("it sounds"),
        }
    }

    /// The asks to keep the loop that are among `effects`.
    fn asks(effects: &[Effect]) -> Vec<u32> {
        let asked = |effect: &Effect| {
            let Effect::Other(Own::Loop { ask, .. }) = effect else {
                return None;
            };
            let Ask::Placed(ask) = ask.answered(Answer::Unreached).0 else {
                return None;
            };
            Some(ask.answered(Answer::Unreached).0)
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
