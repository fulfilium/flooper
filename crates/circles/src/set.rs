//! The circles, and what each press does to them. A press is at a sample of the clock and acts there.

use flooper::tape::{RAMP, part};

use crate::Sample;
use crate::length::{Cycle, GRAIN, LONGEST, Length, SHORTEST};
use crate::tape::{PAGE, Played};

/// The number of a circle, from 0. It never changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nth(pub u8);

/// A tenth of the loudness that a circle was recorded with, to one and a half of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loudness(u8);

impl Loudness {
    pub const LOUDEST: Loudness = Loudness(15);
    pub const AS_PLAYED: Loudness = Loudness(10);

    #[must_use]
    pub fn new(tenths: u8) -> Option<Loudness> {
        (1..=Self::LOUDEST.0)
            .contains(&tenths)
            .then_some(Loudness(tenths))
    }

    #[must_use]
    pub fn tenths(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn louder(self) -> Option<Loudness> {
        Self::new(self.0 + 1)
    }

    #[must_use]
    pub fn softer(self) -> Option<Loudness> {
        Self::new(self.0 - 1)
    }

    /// What a sample is multiplied by.
    #[must_use]
    pub fn share(self) -> f32 {
        f32::from(self.0) * f32::from(self.0) / 100.0
    }

    // What an ear takes for half as loud is a quarter of the samples. The product is at most nine quarters of `x`.
    #[allow(clippy::cast_possible_truncation)]
    fn of(self, x: i32) -> i32 {
        let square = i64::from(self.0) * i64::from(self.0);
        (i64::from(x) * square / 100) as i32
    }
}

/// What a person does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Begins a circle. What was stopped stays silent, and is off from then on.
    New,
    /// Ends the circle or the layer that is recorded.
    Finish,
    /// Ends it too, and takes it away: the circle can be restored, and the layer put back.
    Drop,
    One(Nth, Deed),
    Stop,
    Play,
}

/// What is done to one circle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Begins a layer.
    Layer,
    /// On or off.
    Switch,
    Loudness(Loudness),
    /// Takes the last layer away, and `PutBack` brings it again.
    Undo,
    PutBack,
    /// Takes the circle away, and `Restore` brings it again.
    Clear,
    Restore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pressed {
    pub at: Sample,
    pub press: Press,
}

/// An interval of what was played, and the place of its first sample in the circle. The first recording of a circle and each
/// layer are this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Take {
    pub since: Sample,
    pub until: Sample,
    pub place: Sample,
}

impl Take {
    /// How much of what was played at `n` is kept, in [`RAMP`] steps. The ramp that ends a take is the one that begins it
    /// again a turn later, so the seam needs no other rule.
    fn keeps(&self, n: Sample) -> u16 {
        ramp(n - self.since) - ramp(n - self.until)
    }

    /// The samples of tape that it takes, in whole pages.
    fn tape(&self) -> Sample {
        let page = |n: Sample| n.div_euclid(PAGE);
        (page(self.until + Sample::from(RAMP)) - page(self.since) + 1) * PAGE
    }

    /// What it gives at `place` of a circle of `len` samples: all that was played there before `now`.
    fn at(&self, place: Sample, len: Sample, played: &impl Played, now: Sample) -> i32 {
        let first = self.since + (place - self.place).rem_euclid(len);
        let ends = (self.until + Sample::from(RAMP)).min(now);
        let mut sum = 0_i32;
        let mut n = first;
        while n < ends {
            sum = sum.wrapping_add(part(played.at(n), self.keeps(n)));
            n += len;
        }
        sum
    }
}

/// How far a ramp is, so many samples after it began.
// It is between 0 and `RAMP`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn ramp(samples: Sample) -> u16 {
    samples.clamp(0, Sample::from(RAMP)) as u16
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    On,
    Off,
}

impl Heard {
    fn other(self) -> Heard {
        match self {
            Heard::On => Heard::Off,
            Heard::Off => Heard::On,
        }
    }
}

/// The last layer, which alone can be taken away and put back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Last {
    Nothing,
    Layer(Take),
    Undone(Take),
}

impl Last {
    fn undone(self) -> Last {
        match self {
            Last::Layer(take) => Last::Undone(take),
            Last::Nothing | Last::Undone(_) => self,
        }
    }

    fn put_back(self) -> Last {
        match self {
            Last::Undone(take) => Last::Layer(take),
            Last::Nothing | Last::Layer(_) => self,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Circle {
    pub length: Length,
    /// The first recording, and after it all layers but the last.
    pub first: Take,
    pub under: Vec<Take>,
    pub last: Last,
    pub loudness: Loudness,
    pub heard: Heard,
}

/// The most samples that a recording can have where so many are left: its pages can begin and end within it.
fn fits(left: Sample) -> Sample {
    left - 2 * PAGE - Sample::from(RAMP)
}

impl Circle {
    fn new(length: Length, first: Take) -> Circle {
        Circle {
            length,
            first,
            under: vec![],
            last: Last::Nothing,
            loudness: Loudness::AS_PLAYED,
            heard: Heard::On,
        }
    }

    /// All the takes but the last layer, and that one where it is not taken away.
    pub fn takes(&self) -> (impl Iterator<Item = &Take>, Option<&Take>) {
        let last = match &self.last {
            Last::Layer(take) => Some(take),
            Last::Nothing | Last::Undone(_) => None,
        };
        (std::iter::once(&self.first).chain(&self.under), last)
    }

    /// All that it keeps, with the layer that can be put back.
    pub fn kept(&self) -> impl Iterator<Item = &Take> {
        let last = match &self.last {
            Last::Layer(take) | Last::Undone(take) => Some(take),
            Last::Nothing => None,
        };
        std::iter::once(&self.first).chain(&self.under).chain(last)
    }

    /// What it gives at `n`, with `more` that is still recorded.
    fn sample(
        &self,
        n: Sample,
        (origin, cycle): (Sample, Cycle),
        played: &impl Played,
        more: Option<&Take>,
    ) -> i32 {
        match self.heard {
            Heard::Off => return 0,
            Heard::On => {}
        }
        let len = self.length.samples(cycle);
        let place = (n - origin).rem_euclid(len);
        let (under, last) = self.takes();
        let sum = under.chain(last).chain(more).fold(0_i32, |sum, take| {
            sum.wrapping_add(take.at(place, len, played, n))
        });
        self.loudness.of(sum)
    }
}

/// What a number has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Circle(Circle),
    /// The circle that was cleared at this sample. It can be restored until another one has its number or needs its tape.
    Cleared(Circle, Sample),
    /// No circle, or one that is recorded now.
    Free,
}

impl Cell {
    fn circle(&self) -> Option<&Circle> {
        match self {
            Cell::Circle(circle) | Cell::Cleared(circle, _) => Some(circle),
            Cell::Free => None,
        }
    }
}

/// What is recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands {
    Free,
    New {
        nth: Nth,
        from: Sample,
        longest: Length,
    },
    Layer {
        nth: Nth,
        since: Sample,
        /// The most samples that there is room for.
        room: Sample,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    Stopped,
    /// All began at `origin`.
    Going {
        origin: Sample,
        hands: Hands,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Set {
    Blank,
    First {
        from: Sample,
    },
    Together {
        cycle: Cycle,
        clock: Clock,
        cells: Vec<Cell>,
    },
}

/// What a recording became.
enum Ended {
    Nothing,
    Circle(Nth),
    Layer(Nth),
}

/// The circles, and the samples of tape that there are for all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Circles {
    pub set: Set,
    pub room: Sample,
}

/// Gives this to a number, which is one of these or the next.
fn put(cells: &mut Vec<Cell>, nth: Nth, new: Cell) {
    match cells.get_mut(usize::from(nth.0)) {
        Some(cell) => *cell = new,
        None => cells.push(new),
    }
}

fn circle_at(cells: &mut [Cell], nth: Nth) -> Option<&mut Circle> {
    match cells.get_mut(usize::from(nth.0))? {
        Cell::Circle(circle) => Some(circle),
        Cell::Cleared(..) | Cell::Free => None,
    }
}

/// The samples of tape that these have. A cleared circle keeps its own, because it can be restored.
pub(crate) fn taken<'a>(cells: impl IntoIterator<Item = &'a Cell>) -> Sample {
    let circles = cells.into_iter().filter_map(Cell::circle);
    let takes = circles.flat_map(Circle::kept);
    takes.map(Take::tape).sum()
}

/// The circle that was cleared last, of those that can come back.
#[must_use]
pub fn cleared(cells: &[Cell]) -> Option<Nth> {
    let cells = (0..).map(Nth).zip(cells);
    let cleared = cells.filter_map(|(nth, cell)| match cell {
        Cell::Cleared(_, at) => Some((*at, nth)),
        Cell::Circle(_) | Cell::Free => None,
    });
    cleared.max_by_key(|(at, _)| *at).map(|(_, nth)| nth)
}

/// The number that a new circle gets: that of the one that was cleared last, or the first that no circle has.
fn free(cells: &[Cell]) -> Nth {
    // A hundredth circle is not made by hand.
    #[allow(clippy::cast_possible_truncation)]
    let circles = cells.len() as u8;
    let mut numbers = (0..).map(Nth).zip(cells);
    cleared(cells)
        .or_else(|| numbers.find_map(|(nth, cell)| matches!(cell, Cell::Free).then_some(nth)))
        .unwrap_or(Nth(circles))
}

/// The most samples that a recording can have: what is cleared gives its tape to it.
fn left(cells: &[Cell], room: Sample) -> Sample {
    let circles = cells.iter().filter(|cell| matches!(cell, Cell::Circle(_)));
    fits(room - taken(circles))
}

/// Gives a recording its tape, where that is at most what is [`left`]. What is cleared goes only where there is too little.
fn give(cells: &mut [Cell], room: Sample, samples: Sample) {
    if fits(room - taken(&*cells)) >= samples {
        return;
    }
    for cell in cells {
        match cell {
            Cell::Cleared(..) => *cell = Cell::Free,
            Cell::Circle(_) | Cell::Free => {}
        }
    }
}

impl Circles {
    #[must_use]
    pub fn new(room: Sample) -> Circles {
        Circles {
            set: Set::Blank,
            room,
        }
    }

    #[must_use]
    pub fn cells(&self) -> &[Cell] {
        match &self.set {
            Set::Blank | Set::First { .. } => &[],
            Set::Together { cells, .. } => cells,
        }
    }

    /// Whether no circle is left, so that the next one is a first one.
    #[must_use]
    pub fn none(&self) -> bool {
        self.cells()
            .iter()
            .all(|cell| matches!(cell, Cell::Cleared(..) | Cell::Free))
    }

    /// The empty circle, which the next recording makes one of: the one on which it is made already, where it is.
    #[must_use]
    pub fn empty(&self) -> Nth {
        match self.hands() {
            Hands::New { nth, .. } => nth,
            Hands::Free | Hands::Layer { .. } => free(self.cells()),
        }
    }

    /// The most samples that the first circle can have, in whole grains. It takes the tape of all that were cleared.
    fn first(&self) -> Sample {
        fits(self.room).min(LONGEST) / GRAIN * GRAIN
    }

    /// The most that fits into a circle that is begun now; nothing where no length does.
    #[must_use]
    pub fn longest(&self) -> Option<Length> {
        match &self.set {
            Set::Together { cycle, cells, .. } if !self.none() => {
                Length::longest(*cycle, left(cells, self.room))
            }
            Set::Blank | Set::First { .. } | Set::Together { .. } => {
                (self.first() >= SHORTEST).then_some(Length::TURN)
            }
        }
    }

    /// The most samples that a layer can have; nothing where there is hardly any room.
    #[must_use]
    pub fn layer(&self) -> Option<Sample> {
        let room = left(self.cells(), self.room).min(LONGEST);
        (room >= SHORTEST).then_some(room)
    }

    #[must_use]
    pub fn hands(&self) -> Hands {
        match &self.set {
            Set::Together {
                clock: Clock::Going { hands, .. },
                ..
            } => *hands,
            Set::Blank | Set::First { .. } | Set::Together { .. } => Hands::Free,
        }
    }

    /// What is still recorded onto a circle.
    #[must_use]
    pub fn adding(&self) -> Option<(Nth, Take)> {
        match &self.set {
            Set::Together {
                cycle,
                clock: Clock::Going { origin, hands },
                cells,
            } => match *hands {
                Hands::Layer { nth, since, .. } => {
                    let Some(Cell::Circle(circle)) = cells.get(usize::from(nth.0)) else {
                        return None;
                    };
                    let len = circle.length.samples(*cycle);
                    Some((
                        nth,
                        Take {
                            since,
                            until: Sample::MAX / 2,
                            place: (since - origin).rem_euclid(len),
                        },
                    ))
                }
                Hands::Free | Hands::New { .. } => None,
            },
            Set::Blank | Set::First { .. } | Set::Together { .. } => None,
        }
    }

    /// Where what is recorded began, and where it ends by itself.
    #[must_use]
    pub fn recorded(&self) -> Option<(Sample, Sample)> {
        match &self.set {
            Set::First { from } => Some((*from, from + self.first())),
            Set::Together {
                cycle,
                clock: Clock::Going { hands, .. },
                ..
            } => match hands {
                Hands::Free => None,
                Hands::New { from, longest, .. } => Some((*from, from + longest.samples(*cycle))),
                Hands::Layer { since, room, .. } => Some((*since, since + room)),
            },
            Set::Blank | Set::Together { .. } => None,
        }
    }

    /// Calls `keep` with each interval of what was played that is in a circle, or can still be.
    pub fn needs(&self, mut keep: impl FnMut(Sample, Sample)) {
        let circles = self.cells().iter().filter_map(Cell::circle);
        let takes = circles.flat_map(Circle::kept);
        let takes = takes.map(|take| (take.since, take.until));
        for (since, until) in takes.chain(self.recorded()) {
            keep(since, until + Sample::from(RAMP));
        }
    }

    /// Ends the recording that is as long as one can be.
    pub fn by(&mut self, at: Sample) {
        if let Some((_, full)) = self.recorded()
            && full <= at
        {
            self.finish(full);
        }
    }

    /// Ends what is recorded. The circle has the length that the recording is snapped to, and plays from here on. What was
    /// not played is silence in it.
    fn finish(&mut self, at: Sample) -> Ended {
        match &mut self.set {
            Set::Blank
            | Set::Together {
                clock: Clock::Stopped,
                ..
            } => Ended::Nothing,
            // It ended where it began: before there was sound.
            Set::First { from } if at <= *from => {
                self.set = Set::Blank;
                Ended::Nothing
            }
            Set::First { from } => {
                let from = *from;
                let cycle = Cycle::nearest(at - from);
                let take = Take {
                    since: from,
                    until: from + cycle.samples(),
                    place: 0,
                };
                self.set = Set::Together {
                    cycle,
                    clock: Clock::Going {
                        origin: from,
                        hands: Hands::Free,
                    },
                    cells: vec![Cell::Circle(Circle::new(Length::TURN, take))],
                };
                Ended::Circle(Nth(0))
            }
            Set::Together {
                cycle,
                clock: Clock::Going { origin, hands },
                cells,
            } => match std::mem::replace(hands, Hands::Free) {
                Hands::Free => Ended::Nothing,
                Hands::New { from: since, .. } | Hands::Layer { since, .. } if at <= since => {
                    Ended::Nothing
                }
                Hands::New { nth, from, longest } => {
                    let length = Length::of(*cycle, at - from, longest);
                    let len = length.samples(*cycle);
                    let take = Take {
                        since: from,
                        until: from + length.played(*cycle, at - from),
                        place: (from - *origin).rem_euclid(len),
                    };
                    put(cells, nth, Cell::Circle(Circle::new(length, take)));
                    Ended::Circle(nth)
                }
                Hands::Layer { nth, since, .. } => {
                    let Some(circle) = circle_at(cells, nth) else {
                        return Ended::Nothing;
                    };
                    let len = circle.length.samples(*cycle);
                    let take = Take {
                        since,
                        until: at,
                        place: (since - *origin).rem_euclid(len),
                    };
                    match std::mem::replace(&mut circle.last, Last::Layer(take)) {
                        Last::Layer(before) => circle.under.push(before),
                        Last::Nothing | Last::Undone(_) => {}
                    }
                    Ended::Layer(nth)
                }
            },
        }
    }

    fn stop(&mut self, at: Sample) {
        self.finish(at);
        if let Set::Together { clock, .. } = &mut self.set {
            *clock = Clock::Stopped;
        }
    }

    fn play(&mut self, at: Sample) {
        if let Set::Together { clock, .. } = &mut self.set
            && let Clock::Stopped = clock
        {
            *clock = Clock::Going {
                origin: at,
                hands: Hands::Free,
            };
        }
    }

    /// While the clock stands, every circle is silent. What is pressed then begins it, and the others stay silent.
    fn alone_from(&mut self, at: Sample) {
        if let Set::Together {
            clock: clock @ Clock::Stopped,
            cells,
            ..
        } = &mut self.set
        {
            for cell in cells {
                match cell {
                    Cell::Circle(circle) => circle.heard = Heard::Off,
                    Cell::Cleared(..) | Cell::Free => {}
                }
            }
            *clock = Clock::Going {
                origin: at,
                hands: Hands::Free,
            };
        }
    }

    fn begin(&mut self, at: Sample) {
        let (none, room) = (self.none(), self.room);
        let Some(longest) = self.longest() else {
            return;
        };
        self.alone_from(at);
        match &mut self.set {
            Set::Blank => self.set = Set::First { from: at },
            Set::Together { .. } if none => self.set = Set::First { from: at },
            Set::First { .. }
            | Set::Together {
                clock: Clock::Stopped,
                ..
            } => {}
            Set::Together {
                cycle,
                clock: Clock::Going { hands, .. },
                cells,
            } => match hands {
                Hands::Free => {
                    let nth = free(cells);
                    put(cells, nth, Cell::Free);
                    give(cells, room, longest.samples(*cycle));
                    *hands = Hands::New {
                        nth,
                        from: at,
                        longest,
                    };
                }
                Hands::New { .. } | Hands::Layer { .. } => {}
            },
        }
    }

    pub fn press(&mut self, Pressed { at, press }: Pressed) {
        self.by(at);
        match press {
            Press::New => self.begin(at),
            Press::Finish => {
                self.finish(at);
            }
            Press::Drop => match self.finish(at) {
                Ended::Nothing => {}
                Ended::Circle(nth) => self.one(at, nth, Deed::Clear),
                Ended::Layer(nth) => self.one(at, nth, Deed::Undo),
            },
            Press::Stop => self.stop(at),
            Press::Play => self.play(at),
            Press::One(nth, deed) => self.one(at, nth, deed),
        }
    }

    /// What concerns one circle. A deed that the circle or the clock has no place for leaves all as it was.
    fn one(&mut self, at: Sample, nth: Nth, deed: Deed) {
        if let (Deed::Switch, Some(Cell::Circle(_))) = (deed, self.cells().get(usize::from(nth.0)))
        {
            self.alone_from(at);
        }
        let (layer, room) = (self.layer(), self.room);
        // While a layer is recorded on it, its last one is heard and can only be finished.
        let waits = self.adding().is_some_and(|(on, _)| on == nth);
        let Set::Together { clock, cells, .. } = &mut self.set else {
            return;
        };
        let Some(cell) = cells.get_mut(usize::from(nth.0)) else {
            return;
        };
        match (cell, deed) {
            (Cell::Circle(circle), Deed::Switch) => circle.heard = circle.heard.other(),
            (Cell::Circle(circle), Deed::Loudness(loudness)) => circle.loudness = loudness,
            (Cell::Circle(_), Deed::Layer) => match (clock, layer) {
                (
                    Clock::Going {
                        hands: hands @ Hands::Free,
                        ..
                    },
                    Some(samples),
                ) => {
                    give(cells, room, samples);
                    *hands = Hands::Layer {
                        nth,
                        since: at,
                        room: samples,
                    };
                }
                (Clock::Going { .. } | Clock::Stopped, _) => {}
            },
            (Cell::Circle(circle), Deed::Undo) if !waits => circle.last = circle.last.undone(),
            (Cell::Circle(circle), Deed::PutBack) if !waits => {
                circle.last = circle.last.put_back();
            }
            (cell @ Cell::Circle(_), Deed::Clear) if !waits => {
                if let Cell::Circle(circle) = std::mem::replace(cell, Cell::Free) {
                    *cell = Cell::Cleared(circle, at);
                }
            }
            (cell @ Cell::Cleared(..), Deed::Restore) => {
                if let Cell::Cleared(circle, _) = std::mem::replace(cell, Cell::Free) {
                    *cell = Cell::Circle(circle);
                }
            }
            (Cell::Circle(_), Deed::Undo | Deed::PutBack | Deed::Clear | Deed::Restore)
            | (
                Cell::Cleared(..),
                Deed::Layer
                | Deed::Switch
                | Deed::Loudness(_)
                | Deed::Undo
                | Deed::PutBack
                | Deed::Clear,
            )
            | (
                Cell::Free,
                Deed::Layer
                | Deed::Switch
                | Deed::Loudness(_)
                | Deed::Undo
                | Deed::PutBack
                | Deed::Clear
                | Deed::Restore,
            ) => {}
        }
    }

    /// The sum of the circles at `n`.
    #[must_use]
    pub fn sample(&self, n: Sample, played: &impl Played) -> i32 {
        (0..)
            .map(Nth)
            .take(self.cells().len())
            .map(|nth| self.alone(nth, n, played))
            .fold(0, i32::wrapping_add)
    }

    /// One circle alone at `n`.
    #[must_use]
    pub fn alone(&self, nth: Nth, n: Sample, played: &impl Played) -> i32 {
        match &self.set {
            Set::Together {
                cycle,
                clock: Clock::Going { origin, .. },
                cells,
            } => match cells.get(usize::from(nth.0)) {
                Some(Cell::Circle(circle)) => {
                    let more = self.adding().filter(|(on, _)| *on == nth);
                    let more = more.as_ref().map(|(_, take)| take);
                    circle.sample(n, (*origin, *cycle), played, more)
                }
                Some(Cell::Cleared(..) | Cell::Free) | None => 0,
            },
            Set::Blank | Set::First { .. } | Set::Together { .. } => 0,
        }
    }
}
