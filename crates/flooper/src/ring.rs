//! The loop as a ring. It begins at the top and goes round as a clock does; each bar is how loud its part of the loop is.
//! The ring follows the decisions and the readings, as the audio thread follows the decisions and the microphone. While a
//! loop is being recorded, the ring is the loop that a press would make now: it closes up as the person plays.

use std::num::NonZeroUsize;

use scene::{Affine, Item, Rect, Scene};

use crate::log::{Last, Late, Loop, Phase, Pressed, Sample, Source, TAPE};
use crate::sound::{Reading, position, turned};
use crate::tape::{float, heard};

/// The bars of the ring.
pub const BARS: usize = 180;

/// Readings that are closer than this many samples are one, as loud as the louder. A browser's block is as
/// long, and there is one reading in a block.
const APART: usize = 128;

/// The most readings that a first turn has.
const READINGS: usize = TAPE / APART + 1;

/// How wide the picture is in its own measure, whose disc has a radius of 124.
pub const WIDE: f32 = 400.0;

/// The most fills of a picture: two for each bar, and three for the hand.
pub const FILLS: usize = 2 * BARS + 3;

/// How far from the middle a bar begins, and how far the hand reaches.
const INNER: f32 = 136.0;
const HAND: f32 = 190.0;

/// The colours of the picture, as `0xrrggbbaa`: of all the layers but the last, of the last, of what is behind them, and
/// of the hand.
#[derive(Clone, Copy, Debug)]
pub struct Inks {
    pub bar: u32,
    pub layer: u32,
    pub ground: u32,
    pub hand: u32,
}

/// A sound half as loud is a bar much more than half as high, as it is to the ear.
fn high(level: f32) -> f32 {
    level.min(1.0).sqrt()
}

/// How loud each part of a loop is.
pub type Bars = [f32; BARS];

/// Which bars a recorded stretch is drawn on.
#[derive(Clone, Copy)]
enum Onto {
    First,
    Layer { from: Sample, len: NonZeroUsize },
}

/// A stretch that is recorded, from `since` up to `until`.
#[derive(Clone, Copy)]
struct Stretch {
    onto: Onto,
    since: Sample,
    until: Sample,
}

pub struct Ring {
    phase: Phase,
    /// What the last recording is made of, as it was recorded.
    source: Source,
    stretch: Stretch,
    /// How loud the first turn was at each sample that was read, counted from its start. It has room for [`READINGS`], so a
    /// frame allocates nothing.
    first: Vec<(u64, f32)>,
    /// All the layers but the last, and the last.
    under: Bars,
    last: Bars,
    /// The sample that was read last in the stretch, or its start.
    read: Sample,
}

/// The bar of a loop of `len` samples that `place` is in.
// A place is below the length, so the bar is below their number.
#[allow(clippy::cast_possible_truncation)]
fn bar(place: u64, len: u64) -> usize {
    ((place * BARS as u64 / len.max(1)) as usize).min(BARS - 1)
}

/// Raises the bars from the place `after` to `place` of a loop of `len` samples: a sound is as loud as it was read last
/// for as long as nothing else was read. The places may go over the seam.
pub fn raise(bars: &mut Bars, after: u64, place: u64, len: u64, level: f32) {
    let (from, to) = (bar(after, len), bar(place, len));
    let steps = (to + BARS - from) % BARS;
    for at in (from..=from + steps).map(|at| at % BARS) {
        bars[at] = bars[at].max(level);
    }
}

impl Default for Ring {
    fn default() -> Self {
        Ring::of(Phase::REST, Source::Microphone(Late::NONE))
    }
}

impl Ring {
    /// A ring with no bar yet, on which nothing is recorded.
    fn of(phase: Phase, source: Source) -> Ring {
        Ring {
            phase,
            source,
            stretch: Stretch {
                onto: Onto::First,
                since: Sample(0),
                until: Sample(0),
            },
            first: Vec::with_capacity(READINGS),
            under: [0.0; BARS],
            last: [0.0; BARS],
            read: Sample(0),
        }
    }

    /// The ring of a loop that lies on two tapes: all the recordings but the last, as they are heard, and the last, as it
    /// came in.
    #[must_use]
    pub fn kept(looped: Loop, under: &[i32], came: &[i32]) -> Ring {
        let Loop { len, last, source } = looped;
        let mut ring = Ring::of(Phase::Stopped(looped), source);
        let loud = |bars: &mut Bars, place: usize, x: i32| {
            let bar = &mut bars[bar(place as u64, len.get() as u64)];
            *bar = bar.max(float(x).abs());
        };
        for (place, &x) in under.iter().enumerate() {
            loud(&mut ring.under, place, x);
        }
        let onto = match last {
            Last::First => &mut ring.under,
            Last::Layer | Last::Undone => &mut ring.last,
        };
        for (place, &x) in came.iter().enumerate() {
            loud(onto, heard(looped, place), x);
        }
        ring
    }

    pub fn follow(&mut self, pressed: Pressed) {
        let at = pressed.at;
        let before = self.phase.by(at);
        self.phase = self.phase.press(pressed);
        if let Phase::Recording { .. } | Phase::Overdubbing { .. } = before {
            self.stretch.until = at.min(self.stretch.until);
        }
        match self.phase {
            Phase::Recording { from, source } => {
                self.first.clear();
                self.source = source;
                self.stretch = Stretch {
                    onto: Onto::First,
                    since: from,
                    until: Sample(from.0 + TAPE as u64),
                };
                (self.under, self.last) = ([0.0; BARS], [0.0; BARS]);
                self.read = from;
            }
            Phase::Overdubbing {
                from,
                len,
                since,
                source,
            } => {
                let last = self.last(before);
                for (under, last) in self.under.iter_mut().zip(last) {
                    *under = under.max(last);
                }
                self.last = [0.0; BARS];
                self.source = source;
                self.stretch = Stretch {
                    onto: Onto::Layer { from, len },
                    since,
                    until: Sample(u64::MAX),
                };
                self.read = since;
            }
            Phase::Empty(_) | Phase::Stopped(_) | Phase::Playing { .. } => {}
        }
    }

    /// The bars of the last layer as `phase` has it: gone when it is undone, and moved as it is moved.
    fn last(&self, phase: Phase) -> Bars {
        let mut bars = self.last;
        match phase.looped() {
            None => {}
            Some(looped) => match looped.last {
                Last::Undone => bars = [0.0; BARS],
                Last::First | Last::Layer => {
                    let len = looped.len.get() as u64;
                    let earlier = u64::from(looped.source.late().samples()) % len;
                    let later = u64::from(self.source.late().samples()) % len;
                    // The nearest bar, for a step by ear is less than one.
                    let half = len / (2 * BARS as u64);
                    bars.rotate_right(bar((later + len - earlier + half) % len, len));
                }
            },
        }
        bars
    }

    /// Takes how loud what is recorded was when `reading` was made.
    pub fn hear(&mut self, reading: Reading) {
        let late = u64::from(self.source.late().samples());
        let Some(heard) = reading.at.0.checked_sub(late).map(Sample) else {
            return;
        };
        let Stretch { onto, since, until } = self.stretch;
        if heard < since || heard >= until {
            return;
        }
        let after = std::mem::replace(&mut self.read, heard);
        let level = reading.level.of(self.source);
        match onto {
            Onto::First => {
                let place = heard.since(since);
                match self.first.last_mut() {
                    Some((at, before)) if place - *at < APART as u64 => {
                        *before = before.max(level);
                    }
                    Some(_) | None => self.first.push((place, level)),
                }
            }
            Onto::Layer { from, len } => {
                let place = |at| position(from, len, at) as u64;
                let len = len.get() as u64;
                raise(&mut self.last, place(after), place(heard), len, level);
            }
        }
    }

    /// The bars at `now`: all the layers but the last, and the last.
    #[must_use]
    pub fn bars(&self, now: Sample) -> (Bars, Bars) {
        let phase = self.phase.by(now);
        let len = match phase {
            Phase::Empty(_) => return ([0.0; BARS], [0.0; BARS]),
            Phase::Recording { from, .. } => now.since(from),
            Phase::Stopped(looped) | Phase::Playing { looped, .. } => looped.len.get() as u64,
            Phase::Overdubbing { len, .. } => len.get() as u64,
        };
        let mut under = self.under;
        let mut after = 0;
        for &(place, level) in &self.first {
            raise(&mut under, after, place, len, level);
            after = place;
        }
        (under, self.last(phase))
    }

    /// How far round the loop is what sounds at `now`; nothing where nothing sounds. A loop that is being recorded is
    /// always at its end, which is its start.
    #[must_use]
    pub fn hand(&self, now: Sample) -> Option<f64> {
        let phase = self.phase.by(now);
        match phase {
            Phase::Recording { .. } => Some(0.0),
            Phase::Empty(_)
            | Phase::Stopped(_)
            | Phase::Playing { .. }
            | Phase::Overdubbing { .. } => phase
                .sounds()
                .map(|(from, looped)| turned(from, looped.len, now)),
        }
    }

    /// Adds the picture at `now` to `scene`, as [`draw`] does.
    pub fn draw<N, C>(&self, scene: &mut Scene<N, C>, place: Affine, inks: Inks, now: Sample) {
        draw(scene, place, inks, &self.bars(now), self.hand(now));
    }
}

/// A fill that stands out from the middle, `turns` round it.
#[must_use]
pub fn spoke<N, C>(
    place: Affine,
    turns: f32,
    (from, to): (f32, f32),
    wide: f32,
    round: f32,
    rgba: u32,
) -> Item<N, C> {
    Item::Fill {
        to: Affine::turn(turns).then(place),
        rect: Rect {
            x: -wide / 2.0,
            y: -to,
            w: wide,
            h: to - from,
        },
        round,
        rgba,
    }
}

/// Adds a ring to `scene`: the bars of all the layers but the last and of the last, then the hand, if it has one. `place`
/// takes the picture's own measure, whose middle is the origin, to the scene's.
// A bar's number is small, and a hand is where a pixel is.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn draw<N, C>(
    scene: &mut Scene<N, C>,
    place: Affine,
    inks: Inks,
    (under, last): &(Bars, Bars),
    hand: Option<f64>,
) {
    for (n, (&under, &last)) in under.iter().zip(last).enumerate() {
        let turns = (n as f32 + 0.5) / BARS as f32;
        let to = INNER + 4.0 + 30.0 * high(under);
        scene
            .items
            .push(spoke(place, turns, (INNER, to), 2.6, 0.0, inks.bar));
        if last > 0.0 {
            let from = to + 3.0;
            let to = from + 2.0 + 20.0 * high(last);
            scene
                .items
                .push(spoke(place, turns, (from, to), 2.6, 0.0, inks.layer));
        }
    }
    let Some(turns) = hand else {
        return;
    };
    let turns = turns as f32;
    let line = |wide: f32, rgba| {
        let round = wide / 2.0;
        let reach = (INNER - 8.0 - round, HAND + round);
        spoke(place, turns, reach, wide, round, rgba)
    };
    scene.items.extend([
        // A gap around the hand, so that it is seen among the bars.
        line(12.0, inks.ground),
        line(5.0, inks.hand),
        spoke(place, turns, (HAND - 8.0, HAND + 8.0), 16.0, 8.0, inks.hand),
    ]);
}

#[cfg(test)]
mod tests {
    use crate::log::{Both, Press};

    use super::*;

    /// A bar stands where its sound comes round, on a device that is late: the first turn's, also when it is read
    /// after the press that ended it, and a layer's.
    #[test]
    fn a_bar_stands_where_its_sound_comes_round() {
        let late = Late::clamped(2_000);
        let mut ring = Ring::default();
        let press = |at, press| Pressed {
            at: Sample(at),
            press,
            source: Source::Microphone(late),
        };
        let read = |at, level| Reading {
            at: Sample(at),
            level: Both {
                microphone: level,
                strings: 0.0,
            },
            ..Reading::REST
        };
        let (loud, quiet) = (|at| read(at, 0.5), |at| read(at, 0.0));
        let stands = |bars: &Bars| (0..BARS).filter(|&n| bars[n] > 0.0).collect::<Vec<_>>();
        ring.follow(press(1_000, Press::Record));
        ring.hear(loud(2_500));
        ring.hear(loud(3_000));
        ring.hear(quiet(20_000));
        ring.follow(press(19_000, Press::Play));
        ring.hear(loud(20_950));
        ring.hear(loud(21_000));
        let first = [vec![0], (170..BARS).collect()].concat();
        assert_eq!(stands(&ring.bars(Sample(19_000)).0), first);
        ring.follow(press(20_000, Press::Overdub));
        ring.hear(quiet(19_000 + 8_900 + 2_000));
        ring.hear(loud(19_000 + 9_000 + 2_000));
        let (under, last) = ring.bars(Sample(30_000));
        assert_eq!((stands(&under), stands(&last)), (first, vec![89, 90]));
        let close = |hand: Option<f64>, at: f64| hand.is_some_and(|hand| (hand - at).abs() < 1e-9);
        assert!(close(ring.hand(Sample(28_000)), 0.5));
        ring.follow(press(32_000, Press::Play));
        ring.follow(Pressed {
            source: Source::Microphone(Late::clamped(1_000)),
            ..press(33_000, Press::Move)
        });
        assert_eq!(stands(&ring.bars(Sample(33_000)).1), [99, 100]);
        ring.follow(press(34_000, Press::Undo));
        assert!(stands(&ring.bars(Sample(34_000)).1).is_empty());
    }
}
