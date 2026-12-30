//! The signals of the circuit that is played, for the stroke that was heard last: what each value was, first over some
//! milliseconds and then over some seconds.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::sync::LazyLock;

use circuits::numbers::Numbers;
use circuits::wasm::{Compiled, Held, Lane};
use circuits::{Definition, Id, Inside};
use prodrome_json::FromJson;
use prosopon::Never;
use scene::{Affine, Item, Rect, Scene};
use serde::{Deserialize, Serialize};
use strings::written::{Given, Lone, STRIKE, Sound, given, numbers};
use strings::{Rate, Speed};

use crate::{KEY, OPENED, STRING};

/// An output of [`OPENED`], by its number. Its first are the outputs of the string, and then comes each value inside its
/// calls, the inputs among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Signal(usize);

impl Signal {
    /// What comes out of the loudspeaker.
    pub const HEARD: Self = Self(0);

    /// The signal of a layer of the opened string, or none for an input that no stroke changes.
    #[must_use]
    pub fn of(layer: Id) -> Option<Self> {
        static CHANGING: LazyLock<BTreeMap<Id, Signal>> = LazyLock::new(|| {
            let still = STRING.inputs().filter(|(_, name)| *name != STRIKE);
            let still: BTreeSet<Id> = still.map(|(id, _)| OPENED.1.values()[&id]).collect();
            let outputs = OPENED.0.outputs().enumerate();
            outputs
                .filter(|(_, (layer, _))| !still.contains(layer))
                .map(|(at, (layer, _))| (layer, Signal(at)))
                .collect()
        });
        CHANGING.get(&layer).copied()
    }

    /// How many values it has at each sample.
    #[must_use]
    pub fn lanes(self) -> usize {
        let row = OPENED.0.outputs().nth(self.0);
        row.map_or(0, |(id, _)| OPENED.0.layer(id).places)
    }
}

/// The value of a signal that was furthest from zero, in words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, FromJson)]
pub struct Greatest {
    pub signal: Signal,
    pub words: String,
}

/// How long the two pictures of a signal are, in seconds: what a hammer does, and how a string rings.
pub const WINDOWS: [f64; 2] = [0.01, 3.0];
/// Into how many stretches each of them is cut. A screen has fewer pixels for one.
const STRETCHES: usize = 480;
/// How many pixels a mark is wide, and what is free between the two pictures.
const MARK: f32 = 2.0;
const BETWEEN: f32 = 10.0;
/// The share of the first picture.
const FIRST: f32 = 0.4;

/// The definitions of `circuits::numbers` that have a value only where their first input is a normal number above 0.
/// Elsewhere what they give and what they work out say nothing, and may be any number.
const ABOVE: [&str; 2] = ["ln", "power"];

/// Each layer of the opened string that says something only where another layer is above 0, with that one. The inputs of
/// such a definition are values that the caller has, and those say what they say.
pub(crate) fn only_above() -> &'static BTreeMap<Id, Id> {
    fn every(inside: &Inside) -> Vec<Id> {
        let below = inside.calls().iter().flat_map(every);
        inside.values().values().copied().chain(below).collect()
    }
    fn look(definition: &Definition<Numbers>, inside: &Inside, found: &mut BTreeMap<Id, Id>) {
        for (call, inside) in definition.calls().iter().zip(inside.calls()) {
            let definition = &call.definition;
            let inputs = definition.inputs();
            let arguments: Vec<Id> = inputs.map(|(id, _)| inside.values()[&id]).collect();
            match arguments.first() {
                Some(&first) if ABOVE.contains(&definition.name()) => {
                    let inner = every(inside).into_iter();
                    let inner = inner.filter(|layer| !arguments.contains(layer));
                    found.extend(inner.map(|layer| (layer, first)));
                }
                Some(_) | None => look(definition, inside, found),
            }
        }
    }
    static FOUND: LazyLock<BTreeMap<Id, Id>> = LazyLock::new(|| {
        let mut found = BTreeMap::new();
        look(&STRING, &OPENED.1, &mut found);
        found
    });
    &FOUND
}

/// The bytes of one sample, as the module takes them.
#[must_use]
pub fn tick(compiled: &Compiled<Numbers, Lone>, given: Given) -> Vec<u8> {
    let mut tick = vec![0; compiled.clocks[0].inputs.size];
    compiled.write::<Sound, _>(given, &mut tick);
    tick
}

/// The least and the greatest of a stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reach(f64, f64);

impl Reach {
    /// Of no value. It changes nothing that it is taken with.
    const NONE: Self = Self(f64::INFINITY, f64::NEG_INFINITY);

    /// A value that is not a finite number reaches nothing, so where there is nothing else there is nothing to draw.
    fn of(x: f64) -> Self {
        if x.is_finite() {
            Self(x, x)
        } else {
            Self::NONE
        }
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
struct Trace([Vec<Reach>; 2]);

/// One signal: where its row stands in a record, and a trace for each of its places.
struct Traced {
    signal: Signal,
    at: usize,
    lane: Lane,
    places: Vec<Trace>,
    /// The row of the value that must be above 0 for this one to say something, if there is such a value.
    above: Option<(usize, Lane)>,
    /// Over all places.
    reach: Reach,
}

impl Traced {
    fn hear(&mut self, record: &[u8], stretches: [usize; 2]) {
        for (place, trace) in self.places.iter_mut().enumerate() {
            let says = self
                .above
                .is_none_or(|(at, lane)| number(record, at, lane, place) >= f64::MIN_POSITIVE);
            let x = if says {
                Reach::of(number(record, self.at, self.lane, place))
            } else {
                Reach::NONE
            };
            self.reach = self.reach.with(x);
            for (window, stretch) in trace.0.iter_mut().zip(stretches) {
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

/// The number at a place of the row that begins at `at`.
fn number(record: &[u8], at: usize, lane: Lane, place: usize) -> f64 {
    let bytes = &record[at + place * lane.size()..][..lane.size()];
    match lane {
        Lane::Truth => f64::from(u8::from(bool::of(bytes))),
        Lane::F32 => f64::from(f32::of(bytes)),
        Lane::F64 => f64::of(bytes),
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
    /// How many samples were heard.
    heard: u32,
    signals: Vec<Traced>,
    /// The size of a record that comes out.
    gives: usize,
}

impl Traces {
    /// Nothing was heard of the opened string as it is compiled here.
    #[must_use]
    pub fn new(rate: Rate, opened: &Compiled<Numbers, Lone>) -> Self {
        let gives = &opened.clocks[0].outputs;
        let layers = OPENED.0.outputs().map(|(layer, _)| layer);
        let rows: BTreeMap<Id, (usize, Lane)> = layers
            .zip(&gives.rows)
            .map(|(layer, &(_, at, lane))| (layer, (at, lane)))
            .collect();
        let above = only_above();
        let signals = rows.iter().filter_map(|(layer, &(at, lane))| {
            let signal = Signal::of(*layer)?;
            Some(Traced {
                signal,
                at,
                lane,
                places: vec![Trace::default(); signal.lanes()],
                above: above.get(layer).and_then(|of| rows.get(of)).copied(),
                reach: Reach::NONE,
            })
        });
        Self {
            second: f64::from(rate.get()),
            heard: 0,
            signals: signals.collect(),
            gives: gives.size,
        }
    }

    /// A new stroke begins.
    pub fn begin(&mut self) {
        self.heard = 0;
        for trace in &mut self.signals {
            trace.reach = Reach::NONE;
            trace.places.fill(Trace::default());
        }
    }

    /// The records that came out at the next samples.
    pub fn hear(&mut self, records: &[u8]) {
        for record in records.chunks_exact(self.gives) {
            let at = f64::from(self.heard) / self.second;
            // The stretches are whole numbers, and there are few.
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let stretches = WINDOWS.map(|window| (at / window * STRETCHES as f64) as usize);
            for trace in &mut self.signals {
                trace.hear(record, stretches);
            }
            self.heard += 1;
        }
    }

    #[must_use]
    pub fn greatest(&self) -> Vec<Greatest> {
        let heard = self
            .signals
            .iter()
            .filter(|trace| trace.reach != Reach::NONE);
        let traces = heard.map(|trace| Greatest {
            signal: trace.signal,
            words: short(trace.reach.with(Reach::of(0.0)).furthest()),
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
            let each = high / trace.places.len() as f32;
            // The scale has zero, for its line.
            let Reach(least, greatest) = trace.reach.with(Reach::of(0.0));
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
            for place in &trace.places {
                for ((left, wide), window) in panes.into_iter().zip(&place.0) {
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
        if own == Reach::NONE {
            before = None;
            continue;
        }
        let joins = before.is_some();
        before = Some(own);
        let to = (n + 1) as f32 * MARK;
        match marks.last_mut() {
            Some((_, end, last)) if joins && *last == reach => *end = to,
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
