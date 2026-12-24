//! The looper's panel as a scene: four buttons, each a fill, a typeset label and a region; the loop's phase as a typeset
//! line; the meter and the play head as fills. The panel decides: a press is stamped with the sample that is heard at
//! its frame, and the play head is at that same sample, whatever the frame rate.

use clocked::{Latest, Machine, Queue, Read, Tick, Write};
use flooper::heard::{Heard, Said};
use flooper::log::{Log, Phase, Press, Pressed, Sample, Session, TAPE};
use flooper::sound::{DECAY, Order, PRESSES, Reading, turned};
use scene::{Canvas, Item, Memo, Place, Point, Rect, Scene, Time};

use crate::clocks::Frame;
use crate::font::Pixels;

/// The panel's buttons. "Clear" and "Put back" have a key alone.
pub const BUTTONS: [Press; 4] = [Press::Record, Press::Stop, Press::Overdub, Press::Play];

/// The places a frame draws a layer at: one for each button's label and one for the phase.
pub const PLACES: usize = BUTTONS.len() + 1;

/// Where the phase's line is typeset.
const STATUS: Place = Place(BUTTONS.len());

/// The width of the meter, and of the play head's track.
const WIDE: f32 = 412.0;

/// The size of the panel, in points.
pub const SIZE: (f32, f32) = (436.0, 108.0);

/// The panel's typeset layers: a slot for each place's last label and one for its next, and a few more for labels shown
/// before.
pub type Labels = Memo<Frame, Pixels, 8, 16, PLACES>;

#[allow(clippy::cast_precision_loss)]
fn button(index: usize) -> Rect {
    Rect {
        x: 12.0 + 106.0 * index as f32,
        y: 12.0,
        w: 100.0,
        h: 24.0,
    }
}

/// The meter's level at `now`: the level read, falling as the meter falls each sample, as if nothing louder came.
#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn meter(reading: Reading, now: Sample) -> f32 {
    reading.level * DECAY.powf(now.since(reading.at) as f32)
}

/// The play head at `now`, as a fraction: of the loop while it sounds, of the tape while recording, and at the start
/// when there is nothing to play.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
#[must_use]
pub fn head(phase: Phase, now: Sample) -> f32 {
    let phase = phase.by(now);
    match phase {
        Phase::Recording { from, .. } => now.since(from) as f32 / TAPE as f32,
        Phase::Empty(_) | Phase::Stopped(_) | Phase::Playing { .. } | Phase::Overdubbing { .. } => {
            phase
                .sounds()
                .map_or(0.0, |(from, looped)| turned(from, looped.len, now) as f32)
        }
    }
}

fn label(press: Press) -> &'static str {
    match press {
        Press::Record => "RECORD",
        Press::Stop => "STOP",
        Press::Overdub => "OVERDUB",
        Press::Play => "PLAY",
        Press::Clear => "CLEAR",
        Press::Undo => "UNDO",
        Press::PutBack => "PUT BACK",
        Press::Move => "MOVE",
    }
}

fn name(phase: Phase) -> &'static str {
    match phase {
        Phase::Empty(_) => "EMPTY",
        Phase::Recording { .. } => "RECORDING",
        Phase::Stopped { .. } => "STOPPED",
        Phase::Playing { .. } => "PLAYING",
        Phase::Overdubbing { .. } => "OVERDUBBING",
    }
}

/// The panel when `now` is heard, drawn into `scene` in place.
pub fn draw(scene: &mut Scene<Press, &'static str>, phase: Phase, reading: Reading, now: Sample) {
    scene.clear();
    for (index, press) in BUTTONS.into_iter().enumerate() {
        let rect = button(index);
        scene.items.push(Item::Fill {
            rect,
            rgba: 0x3a3a_3aff,
        });
        scene.items.push(Item::Layer {
            at: Point {
                x: rect.x + 8.0,
                y: rect.y + 5.0,
            },
            place: Place(index),
            content: label(press),
        });
        scene.regions.push((rect, press));
    }
    scene.items.push(Item::Layer {
        at: Point { x: 12.0, y: 46.0 },
        place: STATUS,
        content: name(phase.by(now)),
    });
    scene.items.push(Item::Fill {
        rect: Rect {
            x: 12.0,
            y: 66.0,
            w: WIDE * meter(reading, now).min(1.0),
            h: 8.0,
        },
        rgba: 0x4caf_50ff,
    });
    scene.items.push(Item::Fill {
        rect: Rect {
            x: 12.0 + (WIDE - 2.0) * head(phase, now),
            y: 78.0,
            w: 2.0,
            h: 8.0,
        },
        rgba: 0xffff_ffff,
    });
}

/// What the panel did with a frame's press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sent {
    /// There was none, or it means nothing where the loop is.
    Nothing,
    Queued(Pressed),
    /// The audio thread has taken nothing for as many presses as its queue holds, and nothing was decided.
    Refused(Press),
}

/// What the window gives a frame: the time of the frame, and a key's press or where the pointer went down, if one did.
/// A key, parsed at the window's edge, wins over a pointer in the same frame.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub now: Time,
    pub key: Option<Press>,
    pub pointer: Option<Point>,
}

/// The frame clock's root: the session it writes, the map to what is heard, the queue's writing end that decisions go
/// through, the latest the looper's reading comes from, the scene it drew last, and its labels.
pub struct Panel {
    session: Session,
    heard: Heard,
    presses: Write<Frame, Queue<Order, PRESSES>>,
    shown: Read<Frame, Latest<Reading>>,
    scene: Scene<Press, &'static str>,
    labels: Labels,
}

impl Panel {
    #[must_use]
    pub fn new(
        session: Session,
        presses: Write<Frame, Queue<Order, PRESSES>>,
        shown: Read<Frame, Latest<Reading>>,
        labels: Labels,
    ) -> Self {
        Self {
            heard: Heard::new(session.rate()),
            session,
            presses,
            shown,
            scene: Scene::with_capacity(16, BUTTONS.len()),
            labels,
        }
    }

    /// The scene the last frame drew.
    #[must_use]
    pub fn scene(&self) -> &Scene<Press, &'static str> {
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
    pub fn paint(&self, canvas: &mut impl Canvas<Vec<Rect>>) {
        self.scene.paint(&self.labels, canvas);
    }
}

/// A press lands on the scene the frame before drew, which is what the pointer pressed; then the panel draws anew. The
/// sample that is heard is the last one the looper told of, as of the frame that reads it: the card says no more.
impl Machine for Panel {
    type Clock = Frame;
    type In<'t> = Look;
    type Out = Sent;
    fn step(&mut self, t: Tick<Frame>, look: Look) -> Sent {
        let reading = self.shown.read(t);
        let moment = look.now.seconds() * 1e3;
        // A sound of 2^53 samples lasts six thousand years.
        #[allow(clippy::cast_precision_loss)]
        let heard = reading.at.0 as f64;
        let now = self.heard.at(
            Said {
                heard,
                moment,
                made: heard,
            },
            moment,
        );
        let press = look
            .key
            .or_else(|| look.pointer.and_then(|at| self.scene.hit(at)));
        let sent = match press {
            None => Sent::Nothing,
            Some(press) => match self.presses.reserve(t) {
                None => Sent::Refused(press),
                Some(room) => match self.session.press(now, press) {
                    None => Sent::Nothing,
                    Some(pressed) => {
                        room.put(Order::Decided(pressed));
                        Sent::Queued(pressed)
                    }
                },
            },
        };
        draw(&mut self.scene, self.session.phase(now), reading, now);
        self.labels.frame(t, &self.scene);
        sent
    }
}
