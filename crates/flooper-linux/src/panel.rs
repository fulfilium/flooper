//! The window's side of the looper. It decides, as the page's program does, and draws the same picture as a scene: what stands
//! still is typeset, and the bars of the ring and its hand are fills that turn, made anew in each frame. A press is stamped
//! with the last sample that the card has made at its frame, for it does not say which one is heard, and the hand points at
//! that same sample.

use clocked::{Circuit, Latest, Queue, Read, Tick, Write};
use flooper::face::{Face, Look, NO_ANSWER, PRIVATE, Spot};
use flooper::heard::Said;
use flooper::log::{Instrument, Log, Phase, Press, Sample, Session};
use flooper::ring::{FILLS, Inks, Ring};
use flooper::sound::{Order, PRESSES, Reading};
use flooper::watch::{Fault, Watch};
use scene::{Affine, Canvas, Item, Memo, Place, Point, Rect, Scene, Time};
use typeset::Pixels;

use crate::clocks::{Frame, RATE};
use crate::device::{Microphone, Stands};
use crate::keyboards::Midi;
use crate::paper::{Paper, SIZE, mixed};
use crate::still::{ASKS, BUTTON, CHOICE, DISC, DOTS, FOOT, LINES, Part, Still, Typst, U};

/// The parts that are typeset. Each is drawn in every frame, with nothing in it where nothing stands.
pub const PLACES: usize = 8;
const RING: Place = Place(0);
const PLATE: Place = Place(1);
const CORNER: Place = Place(2);
const LAYER: Place = Place(3);
const STOP: Place = Place(4);
const PLAYS: Place = Place(5);
const SAYS: Place = Place(6);
const FOOTER: Place = Place(7);

/// Room for every part that a session shows by day or by night, so that each is typeset once.
pub const SLOTS: usize = 48;

pub type Stills = Memo<Frame, Typst, ASKS, SLOTS, PLACES>;

/// How many points the disc is high.
const ROWS: u16 = 222;

/// The middle of the disc and the ring. The corner of the box around them is free, and the button in the corner reaches into it.
const MIDDLE: Point = Point { x: 195.0, y: 215.0 };

/// Where the buttons and the lines have their top left.
const CORNER_AT: Point = Point { x: 16.0, y: 8.0 };
const LAYER_AT: Point = Point { x: 19.0, y: 402.0 };
const STOP_AT: Point = Point {
    x: SIZE.0 - LAYER_AT.x - BUTTON.0,
    ..LAYER_AT
};
const PLAYS_AT: Point = Point {
    x: LAYER_AT.x,
    y: LAYER_AT.y + BUTTON.1 + 16.0,
};
const SAYS_AT: Point = Point {
    x: LAYER_AT.x,
    y: PLAYS_AT.y + CHOICE.1 + 16.0,
};
const FOOT_AT: Point = Point {
    x: (SIZE.0 - LINES) / 2.0,
    y: SIZE.1 - 16.0 - FOOT,
};

/// What can be pressed in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Act(Spot),
    Choose(Instrument),
}

/// What a press does.
#[derive(Clone, Copy)]
enum Does {
    Press(Press),
    Choose(Instrument),
}

impl Target {
    /// What a press on it does where this face stands.
    fn does(self, face: &Face) -> Option<Does> {
        match self {
            Target::Act(spot) => face.at(spot).map(|act| Does::Press(act.press)),
            Target::Choose(plays) => {
                let other = face.choice.filter(|&chosen| chosen != plays);
                other.map(|_| Does::Choose(plays))
            }
        }
    }
}

/// Who has no sound any more reads this.
const GONE: [&str; 2] = [
    "The sound stopped, and your loop is kept.",
    "It goes on by itself when the sound system is back.",
];

/// Who plays to a microphone that is not there reads this.
const NO_MICROPHONE: [&str; 2] = [
    NO_ANSWER,
    "Plug one in and start flooper again, or choose “Strings”.",
];

/// Who is on a system that has no way to MIDI keyboards reads this.
const NO_KEYBOARDS: [&str; 2] = [
    "No way to a MIDI keyboard here.",
    "Load the module snd-seq and start again, or see the terminal.",
];

/// The ring at `now`.
fn ring(scene: &mut Scene<Target, Still>, ring: &Ring, look: Look, paper: Paper, now: Sample) {
    let colours = paper.light.colours();
    let (bar, layer) = match look {
        // There is no loop, and the dotted line stands where it will be.
        Look::Ready => return,
        Look::Stopped => (
            mixed(colours.ink, 40, colours.ground),
            mixed(colours.add, 50, colours.ground),
        ),
        Look::Recording | Look::Playing | Look::Adding => (colours.ink, colours.add),
    };
    let inks = Inks {
        bar,
        layer,
        ground: colours.ground,
        hand: colours.ink,
    };
    let place = Affine::scale(U, U).then(Affine::translate(MIDDLE.x, MIDDLE.y));
    ring.draw(scene, place, inks, now);
}

/// The whole picture at `now`, drawn into `scene` in place. The disc lies on the ring.
fn draw(
    scene: &mut Scene<Target, Still>,
    face: Face,
    says: Part,
    bars: &Ring,
    paper: Paper,
    now: Sample,
) {
    let around = |size: f32| Point {
        x: MIDDLE.x - size / 2.0,
        y: MIDDLE.y - size / 2.0,
    };
    let still = |place, at, part| Item::Layer {
        at,
        place,
        content: Still { part, paper },
    };
    scene.clear();
    ring(scene, bars, face.look, paper, now);
    let dots = match face.look {
        Look::Ready => Part::Dots,
        Look::Recording | Look::Playing | Look::Adding | Look::Stopped => Part::Nothing,
    };
    let disc = Part::Disc {
        look: face.look,
        sign: face.sign,
        word: face.word,
        words: face.disc.words,
    };
    let button = |spot| {
        face.at(spot)
            .map_or(Part::Nothing, |act| Part::Button(act.words))
    };
    let corner = face
        .corner
        .map_or(Part::Nothing, |act| Part::Corner(act.words));
    scene.items.extend([
        still(RING, around(DOTS), dots),
        still(PLATE, around(DISC), disc),
        still(CORNER, CORNER_AT, corner),
        still(LAYER, LAYER_AT, button(Spot::Layer)),
        still(STOP, STOP_AT, button(Spot::Stop)),
        still(
            PLAYS,
            PLAYS_AT,
            face.choice.map_or(Part::Nothing, Part::Choice),
        ),
        still(SAYS, SAYS_AT, says),
        still(FOOTER, FOOT_AT, Part::Foot(PRIVATE)),
    ]);
}

/// Where a press lands. A region is upright, so the disc is one for each point of its height; and a button is as large as
/// it is typeset.
fn regions(scene: &mut Scene<Target, Still>, stills: &Stills, face: &Face, paper: Paper) {
    let radius = DISC / 2.0;
    scene.regions.extend((0..ROWS).map(|row| {
        let y = f32::from(row) + 0.5 - radius;
        let half = (radius * radius - y * y).sqrt();
        let row = Rect {
            x: MIDDLE.x - half,
            y: MIDDLE.y + y - 0.5,
            w: 2.0 * half,
            h: 1.0,
        };
        (row, Target::Act(Spot::Disc))
    }));
    if face.choice.is_some() {
        let half = CHOICE.0 / 2.0;
        let lefts = [PLAYS_AT.x, PLAYS_AT.x + half];
        let option = |(x, plays)| {
            let option = Rect {
                x,
                y: PLAYS_AT.y,
                w: half,
                h: CHOICE.1,
            };
            (option, Target::Choose(plays))
        };
        let options = lefts.into_iter().zip(Instrument::ALL);
        scene.regions.extend(options.map(option));
    }
    for (place, at, spot) in [
        (CORNER, CORNER_AT, Spot::Corner),
        (LAYER, LAYER_AT, Spot::Layer),
        (STOP, STOP_AT, Spot::Stop),
    ] {
        let pages = stills.shown(place).into_iter().flatten();
        // A window is narrower than 2^23 pixels.
        #[allow(clippy::cast_precision_loss)]
        let size = |pixels: usize| pixels as f32 / paper.per_point();
        scene.regions.extend(pages.map(|page| {
            let button = Rect {
                x: at.x,
                y: at.y,
                w: size(page.wide()),
                h: size(page.rows().len()),
            };
            (button, Target::Act(spot))
        }));
    }
}

/// What the panel did with a frame's press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sent {
    /// There was none, or it means nothing where the loop is.
    Nothing,
    Queued(Order),
    /// The audio thread has taken nothing for as many presses as its queue holds, and nothing was decided.
    Refused,
}

/// How a person presses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// With a key, which has a place of its own.
    Key(Target),
    /// Where the pointer went down.
    Pointer(Point),
}

/// What the window gives a frame.
#[derive(Clone, Copy, Debug)]
pub struct Given {
    pub now: Time<Frame>,
    pub touch: Option<Touch>,
    pub paper: Paper,
    pub sound: Stands,
    pub keyboards: Midi,
    /// How many blocks missed their deadline.
    pub missed: u32,
}

/// The frame clock's root: the session it writes, what it keeps of the sound, the queue's writing end that decisions go
/// through, the latest that the looper's reading comes from, and what it drew last.
pub struct Panel {
    session: Session,
    watch: Watch,
    /// What went wrong since the last press.
    fault: Option<Fault>,
    presses: Write<Frame, Queue<Order, PRESSES>>,
    shown: Read<Frame, Latest<Reading>>,
    face: Face,
    scene: Scene<Target, Still>,
    stills: Stills,
}

impl Panel {
    #[must_use]
    pub fn new(
        session: Session,
        presses: Write<Frame, Queue<Order, PRESSES>>,
        shown: Read<Frame, Latest<Reading>>,
        stills: Stills,
    ) -> Self {
        Self {
            watch: Watch::new(session.rate(), Ring::default()),
            fault: None,
            presses,
            shown,
            face: Face::of(session.phase(Sample(0)), session.plays()),
            session,
            scene: Scene::with_capacity(FILLS + PLACES, usize::from(ROWS) + 5),
            stills,
        }
    }

    /// The scene the last frame drew.
    #[must_use]
    pub fn scene(&self) -> &Scene<Target, Still> {
        &self.scene
    }

    /// Where the loop is at `now`, by what was decided.
    #[must_use]
    pub fn phase(&self, now: Sample) -> Phase {
        self.session.phase(now)
    }

    #[must_use]
    pub fn log(&self) -> &Log {
        self.session.log()
    }

    /// Paints the last frame onto `canvas`.
    pub fn paint(&self, canvas: &mut impl Canvas<Vec<Pixels>>) {
        self.scene.paint(&self.stills, canvas);
    }

    fn press(&mut self, t: Tick<Frame>, now: Sample, does: Does) -> Sent {
        let Some(room) = self.presses.reserve(t) else {
            self.fault = Some(Fault::HeldUp);
            return Sent::Refused;
        };
        self.fault = None;
        let order = match does {
            Does::Press(press) => {
                let Some(pressed) = self.session.press(now, press) else {
                    return Sent::Nothing;
                };
                self.watch.follow(pressed);
                Order::Decided(pressed)
            }
            Does::Choose(plays) => {
                self.session.choose(plays);
                self.fault = Fault::of(self.watch.told().room, plays);
                Order::Plays(plays)
            }
        };
        room.put(order);
        Sent::Queued(order)
    }

    /// What stands under the choice: that a press was not taken, or that there is no sound, or what else went wrong, or who plays the strings, or what the face says.
    fn says(&self, given: &Given) -> Part {
        let microphone = match (self.fault, given.sound) {
            (Some(Fault::HeldUp), _) => return Part::Notice(Fault::HeldUp.says()),
            (_, Stands::Gone) => return Part::Notice(GONE),
            (Some(fault), Stands::Open(_)) => return Part::Notice(fault.says()),
            (None, Stands::Open(microphone)) => microphone,
        };
        match (self.session.plays(), microphone, given.keyboards) {
            (Instrument::Microphone, Microphone::Missing, _) => Part::Notice(NO_MICROPHONE),
            (Instrument::Microphone, Microphone::There(_), _) => {
                self.face.say.map_or(Part::Nothing, Part::Say)
            }
            (Instrument::Strings, _, Midi::Heard(words)) => Part::Plays(words),
            (Instrument::Strings, _, Midi::Missing) => Part::Notice(NO_KEYBOARDS),
        }
    }
}

/// A press is what stood at its place in the frame before; then the panel draws anew. A button's words are a frame or two
/// behind what it does, for as long as they are typeset.
impl Circuit for Panel {
    type Clock = Frame;
    type In<'t> = Given;
    type Out = Sent;
    fn step(&mut self, t: Tick<Frame>, given: Given) -> Sent {
        if let Stands::Open(Microphone::There(late)) = given.sound {
            self.session.set_late(late);
        }
        let reading = self.shown.read(t);
        let made = Time::ZERO + RATE.lasts(reading.at.0) / 1e3;
        let said = Said {
            heard: (given.now, made),
            made,
        };
        let now = self.watch.at(said, given.now);
        let (room, faults) = self.watch.hear(reading, Some(given.missed));
        let leaks = room.and_then(|room| Fault::of(room, self.session.plays()));
        self.fault = faults.last().or(leaks).or(self.fault);

        let target = given.touch.and_then(|touch| match touch {
            Touch::Key(target) => Some(target),
            Touch::Pointer(at) => self.scene.hit(at),
        });
        let sent = match target.and_then(|target| target.does(&self.face)) {
            None => Sent::Nothing,
            Some(does) => self.press(t, now, does),
        };
        self.face = Face::of(self.session.phase(now), self.session.plays());
        let says = self.says(&given);
        draw(
            &mut self.scene,
            self.face,
            says,
            self.watch.ring(),
            given.paper,
            now,
        );
        self.stills.frame(t, &self.scene);
        regions(&mut self.scene, &self.stills, &self.face, given.paper);
        sent
    }
}
