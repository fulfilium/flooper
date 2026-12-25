//! The window's side of the looper. It decides, as the page's program does, and draws the same picture as a scene: what stands
//! still is typeset, and the bars of the ring and its hand are fills that turn, made anew in each frame. A press is stamped
//! with the last sample that the card has made at its frame, for it does not say which one is heard, and the hand points at
//! that same sample.

use clocked::{Latest, Machine, Queue, Read, Tick, Write};
use flooper::face::{Face, Look, PRIVATE, Spot};
use flooper::heard::Said;
use flooper::log::{Log, Phase, Press, Pressed, Sample, Session};
use flooper::ring::{FILLS, Inks, Ring};
use flooper::sound::{Order, PRESSES, Reading};
use flooper::watch::{Fault, Watch};
use scene::{Affine, Canvas, Item, Memo, Place, Point, Rect, Scene, Time};
use typeset::Pixels;

use crate::clocks::{Frame, RATE};
use crate::paper::{Paper, SIZE, mixed};
use crate::still::{ASKS, BUTTON, DISC, DOTS, FOOT, LINES, Part, Still, Typst, U};

/// The parts that are typeset. Each is drawn in every frame, with nothing in it where nothing stands.
pub const PLACES: usize = 7;
const RING: Place = Place(0);
const PLATE: Place = Place(1);
const CORNER: Place = Place(2);
const LAYER: Place = Place(3);
const STOP: Place = Place(4);
const SAYS: Place = Place(5);
const FOOTER: Place = Place(6);

/// Room for every part that a session shows by day or by night, so that each is typeset once.
pub const SLOTS: usize = 32;

pub type Stills = Memo<Frame, Typst, ASKS, SLOTS, PLACES>;

/// How many points the disc is high.
const ROWS: u16 = 222;

/// The middle of the disc and the ring.
const MIDDLE: Point = Point { x: 195.0, y: 235.0 };

/// Where the buttons and the lines have their top left.
const CORNER_AT: Point = Point { x: 16.0, y: 8.0 };
const LAYER_AT: Point = Point { x: 19.0, y: 422.0 };
const STOP_AT: Point = Point {
    x: SIZE.0 - LAYER_AT.x - BUTTON.0,
    ..LAYER_AT
};
const SAYS_AT: Point = Point {
    x: LAYER_AT.x,
    y: LAYER_AT.y + BUTTON.1 + 16.0,
};
const FOOT_AT: Point = Point {
    x: (SIZE.0 - LINES) / 2.0,
    y: SIZE.1 - 16.0 - FOOT,
};

/// The ring at `now`.
fn ring(scene: &mut Scene<Spot, Still>, ring: &Ring, look: Look, paper: Paper, now: Sample) {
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
    scene: &mut Scene<Spot, Still>,
    face: Face,
    fault: Option<Fault>,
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
    let says = match (fault, face.say) {
        (Some(fault), say) => Part::Fault(fault, say),
        (None, Some(say)) => Part::Say(say),
        (None, None) => Part::Nothing,
    };
    scene.items.extend([
        still(RING, around(DOTS), dots),
        still(PLATE, around(DISC), disc),
        still(CORNER, CORNER_AT, corner),
        still(LAYER, LAYER_AT, button(Spot::Layer)),
        still(STOP, STOP_AT, button(Spot::Stop)),
        still(SAYS, SAYS_AT, says),
        still(FOOTER, FOOT_AT, Part::Foot(PRIVATE)),
    ]);
}

/// Where a press lands. A region is upright, so the disc is one for each point of its height; and a button is as large as
/// it is typeset.
fn regions(scene: &mut Scene<Spot, Still>, stills: &Stills, paper: Paper) {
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
        (row, Spot::Disc)
    }));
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
            (button, spot)
        }));
    }
}

/// What the panel did with a frame's press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sent {
    /// There was none, or it means nothing where the loop is.
    Nothing,
    Queued(Pressed),
    /// The audio thread has taken nothing for as many presses as its queue holds, and nothing was decided.
    Refused,
}

/// How a person presses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// With a key, which has a place of its own.
    Key(Spot),
    /// Where the pointer went down.
    Pointer(Point),
}

/// What the window gives a frame.
#[derive(Clone, Copy, Debug)]
pub struct Given {
    pub now: Time<Frame>,
    pub touch: Option<Touch>,
    pub paper: Paper,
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
    scene: Scene<Spot, Still>,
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
            scene: Scene::with_capacity(FILLS + PLACES, usize::from(ROWS) + 3),
            stills,
        }
    }

    /// The scene the last frame drew.
    #[must_use]
    pub fn scene(&self) -> &Scene<Spot, Still> {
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

    fn press(&mut self, t: Tick<Frame>, now: Sample, press: Press) -> Sent {
        let Some(room) = self.presses.reserve(t) else {
            self.fault = Some(Fault::HeldUp);
            return Sent::Refused;
        };
        self.fault = None;
        let Some(pressed) = self.session.press(now, press) else {
            return Sent::Nothing;
        };
        room.put(Order::Decided(pressed));
        self.watch.follow(pressed);
        Sent::Queued(pressed)
    }
}

/// A press is what stood at its place in the frame before; then the panel draws anew. A button's words are a frame or two
/// behind what it does, for as long as they are typeset.
impl Machine for Panel {
    type Clock = Frame;
    type In<'t> = Given;
    type Out = Sent;
    fn step(&mut self, t: Tick<Frame>, given: Given) -> Sent {
        let reading = self.shown.read(t);
        let made = Time::ZERO + RATE.lasts(reading.at.0) / 1e3;
        let said = Said {
            heard: (given.now, made),
            made,
        };
        let now = self.watch.at(said, given.now);
        let room = self.watch.told().room;
        let faults = self.watch.hear(reading, Some(given.missed));
        let leaks = (room != reading.room)
            .then(|| Fault::of(reading.room, self.session.plays()))
            .flatten();
        self.fault = faults.last().or(leaks).or(self.fault);

        let spot = given.touch.and_then(|touch| match touch {
            Touch::Key(spot) => Some(spot),
            Touch::Pointer(at) => self.scene.hit(at),
        });
        let sent = match spot.and_then(|spot| self.face.at(spot)) {
            None => Sent::Nothing,
            Some(act) => self.press(t, now, act.press),
        };
        self.face = Face::of(self.session.phase(now), self.session.plays());
        draw(
            &mut self.scene,
            self.face,
            self.fault,
            self.watch.ring(),
            given.paper,
            now,
        );
        self.stills.frame(t, &self.scene);
        regions(&mut self.scene, &self.stills, given.paper);
        sent
    }
}
