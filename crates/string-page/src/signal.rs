//! The signals of the circuit that is played, for the stroke that was heard last: what each value was, first over some
//! milliseconds and then over some seconds.

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::ops::Range;
use std::sync::LazyLock;

use circuits::numbers::Numbers;
use circuits::wasm::{Compiled, Held, Lane};
use circuits::{Definition, Id, Inside};
use prodrome_json::FromJson;
use prosopon::Never;
use scene::{Affine, Item, Rect, Scene};
use serde::{Deserialize, Serialize};
use strings::Rate;

use crate::{CIRCUIT, OPENED, OneKey, PLACES, STRINGS};

/// An output of [`OPENED`], by its number. The first is what is heard, and then comes each named value, the inputs among
/// them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Signal(usize);

impl Signal {
    /// What comes out of the loudspeaker.
    pub const HEARD: Self = Self(0);

    /// The signal of a layer of the opened circuit, or none for a number that no stroke changes: one of another clock than that
    /// of the samples, or what a sample hears of it.
    #[must_use]
    pub fn of(layer: Id) -> Option<Self> {
        static CHANGING: LazyLock<BTreeMap<Id, Signal>> = LazyLock::new(|| {
            let clock = |layer| OPENED.0.layer(layer).clock;
            let outputs = OPENED.0.outputs().enumerate();
            let sound = OPENED.0.outputs().next().map(|(heard, _)| clock(heard));
            let changes = |layer| {
                let mut hears = OPENED.0.parts(layer).into_iter().chain([layer]);
                hears.all(|layer| Some(clock(layer)) == sound)
            };
            outputs
                .filter(|(_, (layer, _))| changes(*layer))
                .map(|(at, (layer, _))| (layer, Signal(at)))
                .collect()
        });
        CHANGING.get(&layer).copied()
    }

    #[must_use]
    pub fn shape(self) -> Shape {
        let row = OPENED.0.outputs().nth(self.0);
        match row.map_or(1, |(id, _)| OPENED.0.layer(id).places) {
            PLACES => Shape::Partials,
            places => Shape::Lines(places),
        }
    }
}

/// How many values a signal has at each sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// So few that each has a line.
    Lines(usize),
    /// One for each place of the key.
    Partials,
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

/// Each layer of the opened circuit that says something only where another layer is above 0, with that one. The inputs of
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
        look(&CIRCUIT, &OPENED.1, &mut found);
        found
    });
    &FOUND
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

/// How strong each partial was at the most, in each stretch of the two windows as far as it was heard, and in all of them.
pub struct Field {
    windows: [Vec<Strengths>; 2],
    most: Strengths,
}

type Strengths = [f32; PLACES];

impl Field {
    const NONE: Self = Self {
        windows: [vec![], vec![]],
        most: [0.0; PLACES],
    };

    fn hear(&mut self, row: &[u8], stretches: [usize; 2]) {
        let (row, _) = row.as_chunks();
        let sizes = || row.iter().map(|bytes| f32::from_le_bytes(*bytes).abs());
        for (window, stretch) in self.windows.iter_mut().zip(stretches) {
            if stretch < STRETCHES {
                if window.len() <= stretch {
                    // A slow rate has fewer samples than stretches, and a sample lasts until the next.
                    window.resize(stretch + 1, [0.0; PLACES]);
                }
                raise(&mut window[stretch], sizes());
            }
        }
        raise(&mut self.most, sizes());
    }

    fn most(&self) -> f32 {
        self.most.iter().copied().fold(0.0, f32::max)
    }
}

/// Raises each strength to the one in its place of a row, if that is greater. A page has little time for as many
/// numbers as a second of all partials has, so this asks for `simd128`.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
fn raise(strengths: &mut Strengths, sizes: impl IntoIterator<Item = f32>) {
    for (strength, size) in strengths.iter_mut().zip(sizes) {
        *strength = if size > *strength { size } else { *strength };
    }
}

/// What is kept of one signal.
enum Kept {
    Lines {
        lane: Lane,
        places: Vec<Trace>,
        /// The row of the value that must be above 0 for this one to say something, if there is such a value.
        above: Option<(usize, Lane)>,
        /// Over all places.
        reach: Reach,
    },
    Partials(Box<Field>),
}

/// One signal, and where its row stands in a record.
struct Traced {
    signal: Signal,
    at: usize,
    kept: Kept,
}

impl Traced {
    fn hear(&mut self, record: &[u8], stretches: [usize; 2]) {
        match &mut self.kept {
            Kept::Partials(field) => field.hear(&record[self.at..], stretches),
            Kept::Lines {
                lane,
                places,
                above,
                reach,
            } => {
                for (place, trace) in places.iter_mut().enumerate() {
                    let says = above.is_none_or(|(at, lane)| {
                        number(record, at, lane, place) >= f64::MIN_POSITIVE
                    });
                    let x = if says {
                        Reach::of(number(record, self.at, *lane, place))
                    } else {
                        Reach::NONE
                    };
                    *reach = reach.with(x);
                    for (window, stretch) in trace.0.iter_mut().zip(stretches) {
                        if let Some(reach) = window.get_mut(stretch) {
                            *reach = reach.with(x);
                        } else if stretch < STRETCHES {
                            window.resize(stretch + 1, x);
                        }
                    }
                }
            }
        }
    }

    fn begin(&mut self) {
        match &mut self.kept {
            Kept::Lines { places, reach, .. } => {
                *reach = Reach::NONE;
                places.fill(Trace::default());
            }
            Kept::Partials(field) => **field = Field::NONE,
        }
    }

    /// The value that was furthest from zero, if it had one. Of the partials it is the strength.
    fn greatest(&self) -> Option<f64> {
        match &self.kept {
            Kept::Lines { reach, .. } => {
                (*reach != Reach::NONE).then(|| reach.with(Reach::of(0.0)).furthest())
            }
            Kept::Partials(field) => Some(f64::from(field.most())),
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
    /// How many strokes were heard before this one.
    strokes: u32,
    /// How many samples were heard.
    heard: u32,
    signals: Vec<Traced>,
    /// The size of a record that comes out.
    gives: usize,
}

impl Traces {
    /// Nothing was heard of the opened circuit as it is compiled here.
    #[must_use]
    pub fn new(rate: Rate, opened: &Compiled<Numbers, OneKey>) -> Self {
        let gives = &opened.clocks[0].outputs;
        let rows = gives.rows.iter();
        let rows: BTreeMap<Id, (usize, Lane)> =
            rows.map(|&(layer, at, lane)| (layer, (at, lane))).collect();
        let above = only_above();
        let signals = rows.iter().filter_map(|(layer, &(at, lane))| {
            let signal = Signal::of(*layer)?;
            let kept = match signal.shape() {
                Shape::Lines(places) => Kept::Lines {
                    lane,
                    places: vec![Trace::default(); places],
                    above: above.get(layer).and_then(|of| rows.get(of)).copied(),
                    reach: Reach::NONE,
                },
                Shape::Partials => Kept::Partials(Box::new(Field::NONE)),
            };
            Some(Traced { signal, at, kept })
        });
        Self {
            second: f64::from(rate.get()),
            strokes: 0,
            heard: 0,
            signals: signals.collect(),
            gives: gives.size,
        }
    }

    /// A new stroke begins.
    pub fn begin(&mut self) {
        self.strokes += 1;
        self.heard = 0;
        self.signals.iter_mut().for_each(Traced::begin);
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
        if self.heard == 0 {
            return vec![];
        }
        let traces = self.signals.iter().filter_map(|trace| {
            let words = short(trace.greatest()?);
            let signal = trace.signal;
            Some(Greatest { signal, words })
        });
        traces.collect()
    }

    /// The two pictures of a signal of few values beside each other, as [`Scene::fills`] writes them.
    #[must_use]
    pub fn lines(&self, signal: Signal, wide: f32, high: f32, inks: Inks) -> Vec<u32> {
        let mut scene = Scene::<Never, Infallible>::with_capacity(512, 0);
        let fill = |x: f32, y: f32, w: f32, h: f32, rgba| {
            scene.items.push(Item::Fill {
                to: Affine::IDENTITY,
                rect: Rect { x, y, w, h },
                round: 0.0,
                rgba,
            });
        };
        let mut own = self.signals.iter().filter(|trace| trace.signal == signal);
        let own = own.find_map(|trace| match &trace.kept {
            Kept::Lines { places, reach, .. } => Some((places, *reach)),
            Kept::Partials(_) => None,
        });
        if let Some((places, reach)) = own {
            lines(places, reach, panes(wide), high, inks, fill);
        }
        scene.fills()
    }

    /// What the two pictures of a signal of all partials are drawn from.
    #[must_use]
    pub fn field(&self, signal: Signal) -> Option<&Field> {
        let mut own = self.signals.iter().filter(|trace| trace.signal == signal);
        own.find_map(|trace| match &trace.kept {
            Kept::Partials(field) => Some(&**field),
            Kept::Lines { .. } => None,
        })
    }

    /// Which picture of a field stands, `wide` pixels wide: another text with each stroke, with each mark that begins, and when
    /// the last mark has all its samples.
    #[must_use]
    pub fn version(&self, field: &Field, wide: u16) -> String {
        let whole = f64::from(self.heard) / self.second >= WINDOWS[1];
        format!("{} {} {whole}", self.strokes, field.marks(wide))
    }
}

/// Where a pane begins, and how wide it is.
type Pane = (f32, f32);

fn panes(wide: f32) -> [Pane; 2] {
    let first = ((wide - BETWEEN) * FIRST).floor();
    [(0.0, first), (first + BETWEEN, wide - first - BETWEEN)]
}

/// Each mark goes from the least to the greatest of its stretch, and all places have one scale.
fn lines(
    places: &[Trace],
    reach: Reach,
    panes: [Pane; 2],
    high: f32,
    inks: Inks,
    mut fill: impl FnMut(f32, f32, f32, f32, u32),
) {
    #[allow(clippy::cast_precision_loss)]
    let each = high / places.len() as f32;
    // The scale has zero, for its line.
    let Reach(least, greatest) = reach.with(Reach::of(0.0));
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
    for place in places {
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

/// How many shades a partial can have. Each is half as strong as the next: the faintest is 60 dB below the strongest.
const SHADES: u8 = 10;
/// The free rows between two strings.
const APART: usize = 4;

/// The shade of a strength, or 0 for one that is too faint for any.
fn shade(strength: f32, most: f32) -> u8 {
    if strength == 0.0 {
        return 0;
    }
    // The power of two of a part of 1, which is 0 for the whole and −1 from a half on.
    let halvings = 127_u32.saturating_sub((strength / most).to_bits() >> 23);
    SHADES.saturating_sub(u8::try_from(halvings).unwrap_or(SHADES))
}

/// How many marks stand beside each other in a picture that is `wide` pixels.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn across(wide: u16) -> usize {
    (f32::from(wide) / MARK).ceil() as usize
}

impl Field {
    /// How many marks the two pictures have, if they are `wide` pixels.
    fn marks(&self, wide: u16) -> usize {
        let both = panes(f32::from(wide)).into_iter().zip(&self.windows);
        both.map(|((_, wide), window)| stretches(wide, window.len()).count())
            .sum()
    }

    /// The two pictures beside each other for a place `wide` pixels: red, green, blue and ink of each of their own pixels,
    /// row by row, and only the ink is above 0. Such a pixel is as wide as a mark. Each partial of each string has a row, and
    /// the first is at the foot of its string. The stronger the partial, the more ink.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn pixels(&self, wide: u16) -> Vec<u8> {
        let each = PLACES / STRINGS;
        let across = self::across(wide);
        let mut pixels = vec![[0; 4]; across * (PLACES + (STRINGS - 1) * APART)];
        let most = self.most();
        for ((left, wide), window) in panes(f32::from(wide)).into_iter().zip(&self.windows) {
            let first = (left / MARK) as usize;
            for (mark, stretch) in (first..).zip(stretches(wide, window.len())) {
                let mut strengths = [0.0; PLACES];
                for heard in &window[stretch] {
                    raise(&mut strengths, heard.iter().copied());
                }
                for (place, strength) in strengths.into_iter().enumerate() {
                    let (string, partial) = (place / each, place % each);
                    let row = string * (each + APART) + each - 1 - partial;
                    let ink = shade(strength, most) * (u8::MAX / SHADES);
                    pixels[row * across + mark] = [0, 0, 0, ink];
                }
            }
        }
        pixels.into_flattened()
    }
}

/// The stretches of each mark of a window that is `wide` pixels, as far as `heard` of them go.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn stretches(wide: f32, heard: usize) -> impl Iterator<Item = Range<usize>> {
    let count = ((wide / MARK) as usize).clamp(1, STRETCHES);
    let each = (0..count).map(move |n| n * STRETCHES / count..(n + 1) * STRETCHES / count);
    each.map(move |stretch| stretch.start..stretch.end.min(heard))
        .take_while(|stretch| !stretch.is_empty())
}

/// The marks of a window that is `wide` pixels: from where, to where, and what they reach. Marks that are alike are one.
#[allow(clippy::cast_precision_loss)]
fn marks(window: &[Reach], wide: f32) -> Vec<(f32, f32, Reach)> {
    let mut marks: Vec<(f32, f32, Reach)> = vec![];
    let mut before: Option<Reach> = None;
    for (n, stretch) in stretches(wide, window.len()).enumerate() {
        let own = window[stretch]
            .iter()
            .copied()
            .fold(Reach::NONE, Reach::with);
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
