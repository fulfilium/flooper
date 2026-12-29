//! The signals of the circuit that is played, for the stroke that was heard last: what each value was, first over some
//! milliseconds and then over some seconds.

use std::convert::Infallible;

use circuits::wasm::Record;
use prodrome_json::FromJson;
use prosopon::Never;
use scene::{Affine, Item, Rect, Scene};
use serde::{Deserialize, Serialize};
use strings::record::{Row, rows, written};
use strings::written::{Given, Heard, given, numbers};
use strings::{Rate, Speed};

use crate::KEY;

/// A row of the inputs or of the outputs, in the order in which the circuit names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub enum Signal {
    Input(usize),
    Output(usize),
}

impl Signal {
    /// What comes out of the loudspeaker.
    pub const HEARD: Self = Self::Output(0);

    /// How many values it has at each sample.
    #[must_use]
    pub fn lanes(self) -> usize {
        let (given, heard) = (given(numbers(KEY, ANY), None), Heard::default());
        let (rows, at) = match self {
            Self::Input(at) => (rows(&given), at),
            Self::Output(at) => (rows(&heard), at),
        };
        rows.get(at).map_or(0, Row::places)
    }
}

/// The value of a signal that was furthest from zero, in words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, FromJson)]
pub struct Greatest {
    pub signal: Signal,
    pub words: String,
}

/// At any rate a stroke changes the same inputs.
const ANY: Rate = Rate::new(48_000).unwrap();

/// How long the two pictures of a signal are, in seconds: what a hammer does, and how a string rings.
pub const WINDOWS: [f64; 2] = [0.01, 3.0];
/// Into how many stretches each of them is cut. A screen has fewer pixels for one.
const STRETCHES: usize = 480;
/// How many pixels a mark is wide, and what is free between the two pictures.
const MARK: f32 = 2.0;
const BETWEEN: f32 = 10.0;
/// The share of the first picture.
const FIRST: f32 = 0.4;

/// The signal of each input, or none where no stroke changes it.
#[must_use]
pub fn inputs() -> Vec<Option<Signal>> {
    let numbers = numbers(KEY, ANY);
    let (rest, struck) = (given(numbers, None), given(numbers, Some(Speed::midi(64))));
    let (rest, struck) = (rows(&rest), rows(&struck));
    let same = rest.iter().zip(&struck).enumerate();
    same.map(|(at, (rest, struck))| (rest != struck).then_some(Signal::Input(at)))
        .collect()
}

pub fn outputs() -> impl Iterator<Item = Signal> {
    (0..rows(&Heard::default()).len()).map(Signal::Output)
}

/// The least and the greatest of a stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reach(f64, f64);

impl Reach {
    fn of(x: f64) -> Self {
        Self(x, x)
    }

    fn with(self, other: Self) -> Self {
        Self(self.0.min(other.0), self.1.max(other.1))
    }

    fn furthest(self) -> f64 {
        if -self.0 > self.1 { self.0 } else { self.1 }
    }
}

/// One value, over each of the two windows as far as it was heard.
#[derive(Clone, Default)]
struct Lane([Vec<Reach>; 2]);

/// One signal: where its row stands in a record, and a lane for each of its places.
struct Traced {
    signal: Signal,
    at: usize,
    wide: bool,
    lanes: Vec<Lane>,
    /// Over all places, with zero.
    reach: Reach,
}

impl Traced {
    fn hear(&mut self, record: &[u8], stretches: [usize; 2]) {
        let size = if self.wide { 8 } else { 4 };
        for (lane, bytes) in self.lanes.iter_mut().zip(record[self.at..].chunks(size)) {
            let x = match bytes {
                [a, b, c, d] => f64::from(f32::from_le_bytes([*a, *b, *c, *d])),
                _ => f64::from_le_bytes(std::array::from_fn(|n| bytes[n])),
            };
            let x = Reach::of(x);
            self.reach = self.reach.with(x);
            for (window, stretch) in lane.0.iter_mut().zip(stretches) {
                if let Some(reach) = window.get_mut(stretch) {
                    *reach = reach.with(x);
                } else if stretch < STRETCHES {
                    // A slow rate has fewer samples than stretches, and a sample lasts until the next.
                    window.resize(stretch + 1, x);
                }
            }
        }
    }
}

/// The colours of a picture, as `0xrrggbbaa`: of the signal, and of the line where it is zero.
#[derive(Clone, Copy, Debug)]
pub struct Inks {
    pub signal: u32,
    pub zero: u32,
}

/// What was heard of the last stroke.
pub struct Traces {
    second: f64,
    /// The record that goes in at a sample without a stroke.
    rest: Vec<u8>,
    /// How many samples were heard, and what went in at the first.
    heard: u32,
    first: Vec<u8>,
    signals: Vec<Traced>,
    /// The size of a record that comes out.
    gives: usize,
}

impl Traces {
    /// Nothing was heard. `takes` and `gives` are the records of the compiled circuit.
    #[must_use]
    pub fn new(rate: Rate, takes: &Record, gives: &Record) -> Self {
        let rest = given(numbers(KEY, rate), None);
        let heard = Heard::default();
        let trace = |signal, row: &Row, at| Traced {
            signal,
            at,
            wide: matches!(row, Row::Wide(_)),
            lanes: vec![Lane::default(); row.places()],
            reach: Reach(0.0, 0.0),
        };
        let changing = inputs().into_iter().zip(rows(&rest)).zip(&takes.rows);
        let changing = changing
            .filter_map(|((signal, row), (_, at))| signal.map(|signal| trace(signal, &row, *at)));
        let every = outputs().zip(rows(&heard)).zip(&gives.rows);
        let every = every.map(|((signal, row), (_, at))| trace(signal, &row, *at));
        let rest = written(&rest, takes);
        Self {
            second: f64::from(rate.get()),
            first: rest.clone(),
            rest,
            heard: 0,
            signals: changing.chain(every).collect(),
            gives: gives.size,
        }
    }

    #[must_use]
    pub fn rest(&self) -> &[u8] {
        &self.rest
    }

    /// A new stroke begins, and this goes in at its first sample.
    pub fn begin(&mut self, first: Vec<u8>) {
        self.first = first;
        self.heard = 0;
        for trace in &mut self.signals {
            trace.reach = Reach(0.0, 0.0);
            trace.lanes.fill(Lane::default());
        }
    }

    /// The records that came out at the next samples.
    pub fn hear(&mut self, records: &[u8]) {
        for record in records.chunks_exact(self.gives) {
            let given = if self.heard == 0 {
                &self.first
            } else {
                &self.rest
            };
            let at = f64::from(self.heard) / self.second;
            // The stretches are whole numbers, and there are few.
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let stretches = WINDOWS.map(|window| (at / window * STRETCHES as f64) as usize);
            for trace in &mut self.signals {
                let record = match trace.signal {
                    Signal::Input(_) => given,
                    Signal::Output(_) => record,
                };
                trace.hear(record, stretches);
            }
            self.heard += 1;
        }
    }

    #[must_use]
    pub fn greatest(&self) -> Vec<Greatest> {
        let traces = self.signals.iter().map(|trace| Greatest {
            signal: trace.signal,
            words: short(trace.reach.furthest()),
        });
        traces.collect()
    }

    /// The two pictures of a signal beside each other, as [`Scene::fills`] writes them. Each mark goes from the least to
    /// the greatest of its stretch, and all places of a row have one scale.
    #[must_use]
    pub fn draw(&self, signal: Signal, wide: f32, high: f32, inks: Inks) -> Vec<u32> {
        let mut scene = Scene::<Never, Infallible>::with_capacity(512, 0);
        let mut fill = |x: f32, y: f32, w: f32, h: f32, rgba| {
            scene.items.push(Item::Fill {
                to: Affine::IDENTITY,
                rect: Rect { x, y, w, h },
                round: 0.0,
                rgba,
            });
        };
        let first = ((wide - BETWEEN) * FIRST).floor();
        let panes = [(0.0, first), (first + BETWEEN, wide - first - BETWEEN)];
        for trace in self.signals.iter().filter(|trace| trace.signal == signal) {
            #[allow(clippy::cast_precision_loss)]
            let each = high / trace.lanes.len() as f32;
            let Reach(least, greatest) = trace.reach;
            let room = f64::from(each - 2.0);
            // A signal that is always zero has its line in the middle.
            let up = |x: f64| {
                let up = if greatest > least {
                    (greatest - x) / (greatest - least)
                } else {
                    0.5
                };
                #[allow(clippy::cast_possible_truncation)]
                let up = (up * room) as f32;
                up + 0.5
            };
            let mut top = 0.0;
            for lane in &trace.lanes {
                for ((left, wide), window) in panes.into_iter().zip(&lane.0) {
                    fill(left, top + up(0.0), wide, 1.0, inks.zero);
                    for (from, to, Reach(least, greatest)) in marks(window, wide) {
                        let (y, foot) = (up(greatest), up(least));
                        fill(left + from, top + y, to - from, foot - y + 1.0, inks.signal);
                    }
                }
                top += each;
            }
        }
        scene.fills()
    }
}

/// The marks of a window that is `wide` pixels: from where, to where, and what they reach. Marks that are alike are one.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn marks(window: &[Reach], wide: f32) -> Vec<(f32, f32, Reach)> {
    let count = ((wide / MARK) as usize).clamp(1, STRETCHES);
    let mut marks: Vec<(f32, f32, Reach)> = vec![];
    let mut before: Option<Reach> = None;
    for n in 0..count {
        let stretch = n * STRETCHES / count..(n + 1) * STRETCHES / count;
        let heard = window.get(stretch.start..stretch.end.min(window.len()));
        let Some(own) = heard.and_then(|heard| heard.iter().copied().reduce(Reach::with)) else {
            break;
        };
        // A mark reaches the one before it, so a steep signal is one line.
        let reach = match before {
            Some(Reach(_, below)) if below < own.0 => Reach(below, own.1),
            Some(Reach(above, _)) if above > own.1 => Reach(own.0, above),
            Some(_) | None => own,
        };
        before = Some(own);
        let to = (n + 1) as f32 * MARK;
        match marks.last_mut() {
            Some((_, end, last)) if *last == reach => *end = to,
            Some(_) | None => marks.push((to - MARK, to, reach)),
        }
    }
    marks
}

/// A number with three digits that count.
fn short(x: f64) -> String {
    if x < 0.0 {
        return format!("−{}", short(-x));
    }
    if x == 0.0 {
        return "0".to_owned();
    }
    let written = format!("{x:.2e}");
    match written.split_once('e') {
        Some((digits, power)) if x < 0.001 => {
            let raised = |c| match c {
                '-' => '⁻',
                '0' => '⁰',
                '1' => '¹',
                '2' => '²',
                '3' => '³',
                other => char::from_u32(other as u32 - '4' as u32 + '⁴' as u32).unwrap_or(other),
            };
            format!(
                "{digits} × 10{}",
                power.chars().map(raised).collect::<String>()
            )
        }
        Some((_, power)) => {
            let after = 2 - power.parse::<i32>().unwrap_or(0);
            format!("{x:.*}", usize::try_from(after).unwrap_or(0))
        }
        None => written,
    }
}

/// What goes in at the sample of a stroke.
#[must_use]
pub fn stroke(rate: Rate, speed: Speed) -> Given {
    given(numbers(KEY, rate), Some(speed))
}
