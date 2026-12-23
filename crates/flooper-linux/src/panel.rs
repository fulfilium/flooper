//! The looper's panel as a scene: four buttons, each a fill, a typeset label and a region; the loop's phase as a typeset
//! line; the meter, the play head and the gain as fills. The meter and the play head are behaviours of the looper's last
//! reading, sampled at the frame's time, so they move between readings at any frame rate.

use clocked::{Full, Latest, Machine, Periodic, Queue, Read, Tick, Write};
use scene::{Behaviour, Canvas, Item, Memo, Place, Point, Rect, Scene, Time, time};

use crate::font::Pixels;
use flooper::clocks::{Card, Frame, Stepped};
use flooper::log::{Phase, Press, Sample, TAPE};
use flooper::sound::{DECAY, PRESSES, Seen};

/// The panel's buttons, one a press.
pub const BUTTONS: [Press; 4] = [Press::Record, Press::Stop, Press::Overdub, Press::Play];

/// The places a frame draws a layer at: one for each button's label and one for the phase.
pub const PLACES: usize = BUTTONS.len() + 1;

/// Where the phase's line is typeset.
const STATUS: Place = Place(BUTTONS.len());

/// The width of the meter, the play head's track and the gain.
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

/// The samples from `seen` to `t`, none before it.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn samples(seen: Seen, t: Time) -> u64 {
    ((t.seconds() - seen.at.seconds()) * f64::from(Card::<Stepped>::RATE)).max(0.0) as u64
}

/// The meter's level at each time: the level read, falling as the meter falls each sample, as if nothing louder came.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
#[must_use]
pub fn meter(seen: Seen) -> Behaviour<impl Fn(Time) -> f32> {
    time().map(move |t| seen.reading.level * DECAY.powf(samples(seen, t) as f32))
}

/// The play head at each time, as a fraction of the loop: it runs on from where the loop was read, round the loop while
/// it sounds, toward the tape's end while recording, and stays at the start when there is nothing to play.
#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn head(seen: Seen) -> Behaviour<impl Fn(Time) -> f32> {
    time().map(move |t| {
        let now = Sample(seen.reading.at.0 + samples(seen, t));
        match seen.reading.state.phase {
            Phase::Playing { from, len } | Phase::Overdubbing { from, len } => {
                flooper::sound::position(from, len, now) as f32 / len.get() as f32
            }
            Phase::Recording { from } => (now.since(from) as f32).min(TAPE as f32) / TAPE as f32,
            Phase::Empty | Phase::Stopped { .. } => 0.0,
        }
    })
}

/// The meter's level and the play head's place at one time.
struct Gauges {
    level: f32,
    head: f32,
}

fn label(press: Press) -> &'static str {
    match press {
        Press::Record => "RECORD",
        Press::Stop => "STOP",
        Press::Overdub => "OVERDUB",
        Press::Play => "PLAY",
        Press::Gain(_) => "GAIN",
    }
}

fn name(phase: Phase) -> &'static str {
    match phase {
        Phase::Empty => "EMPTY",
        Phase::Recording { .. } => "RECORDING",
        Phase::Stopped { .. } => "STOPPED",
        Phase::Playing { .. } => "PLAYING",
        Phase::Overdubbing { .. } => "OVERDUBBING",
    }
}

/// The panel at `now`, from the looper's last reading, drawn into `scene` in place.
pub fn draw(scene: &mut Scene<Press, &'static str>, seen: Seen, now: Time) {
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
        content: name(seen.reading.state.phase),
    });
    let Gauges { level, head } = meter(seen)
        .map2(head(seen), |level, head| Gauges { level, head })
        .at(now);
    scene.items.push(Item::Fill {
        rect: Rect {
            x: 12.0,
            y: 66.0,
            w: WIDE * level.min(1.0),
            h: 8.0,
        },
        rgba: 0x4caf_50ff,
    });
    scene.items.push(Item::Fill {
        rect: Rect {
            x: 12.0 + (WIDE - 2.0) * head,
            y: 78.0,
            w: 2.0,
            h: 8.0,
        },
        rgba: 0xffff_ffff,
    });
    scene.items.push(Item::Fill {
        rect: Rect {
            x: 12.0,
            y: 92.0,
            w: WIDE * (seen.reading.state.gain / 2.0).clamp(0.0, 1.0),
            h: 4.0,
        },
        rgba: 0x4f8f_dfff,
    });
}

/// What the panel did with a frame's press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sent {
    Nothing,
    Queued,
    Refused(Press),
}

/// What a frame draws: the looper's latest reading, and what became of the frame's press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub seen: Seen,
    pub sent: Sent,
}

/// What the window gives a frame: the time of the frame, and a key's press or where the pointer went down, if one did.
/// A key, parsed at the window's edge, wins over a pointer in the same frame.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub now: Time,
    pub key: Option<Press>,
    pub pointer: Option<Point>,
}

/// The frame clock's root: the queue's writing end presses go through, the latest the looper's reading comes from, the
/// scene it drew last, and its labels.
pub struct Panel {
    presses: Write<Frame, Queue<Press, PRESSES>>,
    shown: Read<Frame, Latest<Seen>>,
    scene: Scene<Press, &'static str>,
    labels: Labels,
}

impl Panel {
    #[must_use]
    pub fn new(
        presses: Write<Frame, Queue<Press, PRESSES>>,
        shown: Read<Frame, Latest<Seen>>,
        labels: Labels,
    ) -> Self {
        Self {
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

    /// Paints the last frame onto `canvas`.
    pub fn paint(&self, canvas: &mut impl Canvas<Vec<Rect>>) {
        self.scene.paint(&self.labels, canvas);
    }
}

/// A press lands on the scene the frame before drew, which is what the pointer pressed; then the panel draws anew.
impl Machine for Panel {
    type Clock = Frame;
    type In<'t> = Look;
    type Out = Drawn;
    fn step(&mut self, t: Tick<Frame>, look: Look) -> Drawn {
        let press = look
            .key
            .or_else(|| look.pointer.and_then(|at| self.scene.hit(at)));
        let sent = match press.map(|press| self.presses.push(t, press)) {
            None => Sent::Nothing,
            Some(Ok(())) => Sent::Queued,
            Some(Err(Full(press))) => Sent::Refused(press),
        };
        let seen = self.shown.read(t);
        draw(&mut self.scene, seen, look.now);
        self.labels.frame(t, &self.scene);
        Drawn { seen, sent }
    }
}
