//! The circles, and what each press does to them. A press is at a sample of the clock, and what it changes is a function of
//! that sample: nothing here waits for a turn, or is told that one came.

use flooper::tape::{RAMP, part};

use crate::band::{Band, Beat, Who};
use crate::length::{Cycle, LONGEST, Length};
use crate::{RATE, Sample};

/// A press this near to a turn means that turn, where the cycle is not short.
const GRACE: Sample = RATE / 10;

fn grace(cycle: Cycle) -> Sample {
    GRACE.min(cycle.samples() / 4)
}

/// The place of a circle on the shelf, from 0.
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
    /// Begins a circle. What was stopped plays with it.
    New,
    /// Ends the circle or the layer that is recorded.
    Finish,
    One(Nth, Deed),
    /// Makes a circle of the turn that was played last.
    Keep,
    Stop,
    Play,
    Band(Who),
}

/// What is done to one circle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Begins a layer.
    Layer,
    /// On or off, at the turn. A second one before the turn takes it back.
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

/// An interval of what was played, and the place of its first sample in the circle. All recordings are this: the first of a
/// circle, a layer, and one that is kept after it was played.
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

    /// What it gives at `place` of a circle of `len` samples: all that was played there before `now`.
    fn at(&self, place: Sample, len: Sample, band: &Band, now: Sample) -> i32 {
        let first = self.since + (place - self.place).rem_euclid(len);
        let ends = (self.until + Sample::from(RAMP)).min(now);
        let mut sum = 0_i32;
        let mut n = first;
        while n < ends {
            sum = sum.wrapping_add(part(band.sample(n), self.keeps(n)));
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

/// On or off at every sample: `before` until `at`, and `after` from there on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switch {
    pub before: Heard,
    pub at: Sample,
    pub after: Heard,
}

impl Switch {
    fn steady(heard: Heard) -> Switch {
        Switch {
            before: heard,
            at: 0,
            after: heard,
        }
    }

    #[must_use]
    pub fn by(self, n: Sample) -> Heard {
        if n < self.at { self.before } else { self.after }
    }

    /// What it will be and when, where that is another thing than what it is at `n`.
    #[must_use]
    pub fn comes(self, n: Sample) -> Option<(Heard, Sample)> {
        (n < self.at && self.before != self.after).then_some((self.after, self.at))
    }

    fn weight(self, n: Sample) -> u16 {
        let steps = ramp(n - self.at);
        match (self.before, self.after) {
            (Heard::On, Heard::On) => RAMP,
            (Heard::Off, Heard::Off) => 0,
            (Heard::Off, Heard::On) => steps,
            (Heard::On, Heard::Off) => RAMP - steps,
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
    pub switch: Switch,
}

impl Circle {
    fn new(length: Length, first: Take, sounds: Sample) -> Circle {
        Circle {
            length,
            first,
            under: vec![],
            last: Last::Nothing,
            loudness: Loudness::AS_PLAYED,
            switch: Switch {
                before: Heard::Off,
                at: sounds,
                after: Heard::On,
            },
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

    /// The samples of tape that it has: as many again for the last layer, which can be undone.
    fn tape(&self, cycle: Cycle) -> Sample {
        2 * self.length.samples(cycle) - self.layer(cycle)
    }

    /// The samples of tape that it needs for one more layer.
    fn layer(&self, cycle: Cycle) -> Sample {
        match self.last {
            Last::Nothing => self.length.samples(cycle),
            Last::Layer(_) | Last::Undone(_) => 0,
        }
    }

    /// What it gives at `n`, with `more` that is still recorded.
    fn sample(
        &self,
        n: Sample,
        (origin, cycle): (Sample, Cycle),
        band: &Band,
        more: Option<&Take>,
    ) -> i32 {
        let weight = self.switch.weight(n);
        if weight == 0 {
            return 0;
        }
        let len = self.length.samples(cycle);
        let place = (n - origin).rem_euclid(len);
        let (under, last) = self.takes();
        let sum = under.chain(last).chain(more).fold(0_i32, |sum, take| {
            sum.wrapping_add(take.at(place, len, band, n))
        });
        part(self.loudness.of(sum), weight)
    }
}

/// A place of the shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Circle(Circle),
    /// The circle that was cleared, which can be put back.
    Cleared(Circle),
}

/// What is recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands {
    /// Nothing, since this sample. It is later than now while the last recording is not full.
    Free {
        since: Sample,
    },
    New {
        from: Sample,
        longest: Length,
    },
    Layer {
        nth: Nth,
        since: Sample,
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

/// The circles, who plays to them, and the samples of tape that there are for all.
#[derive(Clone, Debug, PartialEq)]
pub struct Circles {
    pub set: Set,
    pub band: Band,
    pub room: Sample,
}

/// The turn that a press at `at` means: the next, or one that has just been.
fn turn(at: Sample, origin: Sample, cycle: Cycle) -> Sample {
    let (grace, cycle) = (grace(cycle), cycle.samples());
    origin + (at - grace - origin + cycle - 1).div_euclid(cycle) * cycle
}

fn circle_at(cells: &mut [Cell], nth: Nth) -> Option<&mut Circle> {
    match cells.get_mut(usize::from(nth.0))? {
        Cell::Circle(circle) => Some(circle),
        Cell::Cleared(_) => None,
    }
}

fn free(cells: &[Cell]) -> usize {
    cells
        .iter()
        .position(|cell| matches!(cell, Cell::Cleared(_)))
        .unwrap_or(cells.len())
}

/// The samples of tape that these have. A cleared circle keeps its own, because it can be put back.
pub(crate) fn taken<'a>(cells: impl IntoIterator<Item = &'a Cell>, cycle: Cycle) -> Sample {
    let tape = |cell: &Cell| match cell {
        Cell::Circle(circle) | Cell::Cleared(circle) => circle.tape(cycle),
    };
    cells.into_iter().map(tape).sum()
}

/// The samples of tape that a new circle can have: it takes the place of the first cleared one.
fn room(cells: &[Cell], cycle: Cycle, room: Sample) -> Sample {
    let given = free(cells);
    let others = cells.iter().enumerate().filter(|(n, _)| *n != given);
    room - taken(others.map(|(_, cell)| cell), cycle)
}

/// Puts a circle in the first place that is free.
fn lay(cells: &mut Vec<Cell>, circle: Circle) {
    let free = free(cells);
    match cells.get_mut(free) {
        Some(cell) => *cell = Cell::Circle(circle),
        None => cells.push(Cell::Circle(circle)),
    }
}

impl Circles {
    #[must_use]
    pub fn new(room: Sample) -> Circles {
        Circles {
            set: Set::Blank,
            band: Band::new(Who::Band),
            room,
        }
    }

    /// The most that fits into a circle that is begun now; nothing where no length does.
    #[must_use]
    pub fn longest(&self) -> Option<Length> {
        match &self.set {
            Set::Blank | Set::First { .. } => Some(Length::TURN),
            Set::Together { cycle, cells, .. } => {
                Length::longest(*cycle, room(cells, *cycle, self.room))
            }
        }
    }

    /// The samples of tape that are left.
    #[must_use]
    pub fn left(&self) -> Sample {
        match &self.set {
            Set::Blank | Set::First { .. } => self.room,
            Set::Together { cycle, cells, .. } => room(cells, *cycle, self.room),
        }
    }

    /// Whether there is room for a layer on this circle.
    #[must_use]
    pub fn layers(&self, circle: &Circle) -> bool {
        match &self.set {
            Set::Together { cycle, cells, .. } => {
                circle.layer(*cycle) <= self.room - taken(cells, *cycle)
            }
            Set::Blank | Set::First { .. } => true,
        }
    }

    /// Where the last turn ended, for "keep what I just played", if all of it was played and is in no circle.
    #[must_use]
    pub fn kept(&self, at: Sample) -> Option<Sample> {
        let Set::Together {
            cycle,
            clock: Clock::Going { origin, hands },
            cells,
        } = &self.set
        else {
            return None;
        };
        let Hands::Free { since } = hands else {
            return None;
        };
        let turn = cycle.samples();
        let ends = origin + (at - origin + grace(*cycle)).div_euclid(turn) * turn;
        let played = ends - turn >= since - grace(*cycle);
        (played && turn <= room(cells, *cycle, self.room)).then_some(ends)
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
                Hands::Layer { nth, since } => {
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
                Hands::Free { .. } | Hands::New { .. } => None,
            },
            Set::Blank | Set::First { .. } | Set::Together { .. } => None,
        }
    }

    /// Ends the recording that is as long as one can be.
    pub fn by(&mut self, at: Sample) {
        let full = match &self.set {
            Set::First { from } => from + LONGEST,
            Set::Together {
                cycle,
                clock:
                    Clock::Going {
                        hands: Hands::New { from, longest },
                        ..
                    },
                ..
            } => from + longest.samples(*cycle),
            Set::Together {
                clock:
                    Clock::Going {
                        hands: Hands::Layer { since, .. },
                        ..
                    },
                ..
            } => since + LONGEST,
            Set::Blank | Set::Together { .. } => return,
        };
        if full <= at {
            self.finish(full);
        }
    }

    fn finish(&mut self, at: Sample) {
        match &mut self.set {
            Set::Blank
            | Set::Together {
                clock: Clock::Stopped,
                ..
            } => {}
            // It was taken back before it began.
            Set::First { from } if at <= *from => {
                self.band.rest(at);
                self.set = Set::Blank;
            }
            Set::First { from } => {
                let from = *from;
                let cycle = Cycle::nearest(at - from);
                let until = from + cycle.samples();
                let take = Take {
                    since: from,
                    until,
                    place: 0,
                };
                let sounds = at.max(until);
                self.band.next(sounds, Beat::of(from, cycle.samples()));
                self.set = Set::Together {
                    cycle,
                    clock: Clock::Going {
                        origin: from,
                        hands: Hands::Free { since: until },
                    },
                    cells: vec![Cell::Circle(Circle::new(Length::TURN, take, sounds))],
                };
            }
            Set::Together {
                cycle,
                clock: Clock::Going { origin, hands },
                cells,
            } => {
                // What is played after `since` is in no circle, and another part plays from `next` on.
                let (since, next) = match *hands {
                    Hands::Free { .. } => return,
                    // It was taken back before it began.
                    Hands::New { from, .. } if at <= from => {
                        *hands = Hands::Free { since: from };
                        return;
                    }
                    Hands::Layer { since, .. } if at <= since => {
                        *hands = Hands::Free { since };
                        return;
                    }
                    Hands::New { from, longest } => {
                        let length = Length::of(*cycle, at - from, longest);
                        let len = length.samples(*cycle);
                        let take = Take {
                            since: from,
                            until: from + len,
                            place: (from - *origin).rem_euclid(len),
                        };
                        let sounds = at.max(take.until);
                        lay(cells, Circle::new(length, take, sounds));
                        (take.until, sounds)
                    }
                    Hands::Layer { nth, since } => {
                        if let Some(circle) = circle_at(cells, nth) {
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
                        }
                        (at, at)
                    }
                };
                *hands = Hands::Free { since };
                self.band.next(next, Beat::of(*origin, cycle.samples()));
            }
        }
    }

    fn stop(&mut self, at: Sample) {
        self.finish(at);
        let Set::Together { clock, cells, .. } = &mut self.set else {
            return;
        };
        *clock = Clock::Stopped;
        for cell in cells {
            match cell {
                Cell::Circle(circle) | Cell::Cleared(circle) => {
                    circle.switch = Switch::steady(circle.switch.after);
                    // What was not full stays as it is, with silence after it.
                    circle.first.until = circle.first.until.min(at);
                }
            }
        }
        self.band.rest(at);
    }

    fn play(&mut self, at: Sample) {
        if let Set::Together { cycle, clock, .. } = &mut self.set
            && let Clock::Stopped = clock
        {
            *clock = Clock::Going {
                origin: at,
                hands: Hands::Free { since: at },
            };
            self.band.play(at, Beat::of(at, cycle.samples()));
        }
    }

    /// Begins a circle. A layer that is recorded ends here, so that one press is enough.
    fn begin(&mut self, at: Sample) {
        self.play(at);
        if self.adding().is_some() {
            self.finish(at);
        }
        let longest = self.longest();
        match &mut self.set {
            Set::First { .. }
            | Set::Together {
                clock: Clock::Stopped,
                ..
            } => {}
            Set::Blank => self.first(at),
            Set::Together { cells, .. }
                if cells.iter().all(|cell| matches!(cell, Cell::Cleared(_))) =>
            {
                self.first(at);
            }
            Set::Together {
                clock: Clock::Going { hands, .. },
                ..
            } => {
                if let (Hands::Free { since }, Some(longest)) = (*hands, longest) {
                    *hands = Hands::New {
                        from: at.max(since),
                        longest,
                    };
                }
            }
        }
    }

    fn first(&mut self, at: Sample) {
        self.band.play(at, Beat::free(at));
        self.set = Set::First { from: at };
    }

    fn keep(&mut self, at: Sample) {
        let Some(until) = self.kept(at) else {
            return;
        };
        if let Set::Together {
            cycle,
            clock: Clock::Going { origin, hands },
            cells,
        } = &mut self.set
        {
            let sounds = at.max(until);
            let take = Take {
                since: until - cycle.samples(),
                until,
                place: 0,
            };
            lay(cells, Circle::new(Length::TURN, take, sounds));
            *hands = Hands::Free { since: until };
            self.band.next(sounds, Beat::of(*origin, cycle.samples()));
        }
    }

    pub fn press(&mut self, Pressed { at, press }: Pressed) {
        self.by(at);
        match press {
            Press::New => self.begin(at),
            Press::Finish => self.finish(at),
            Press::Keep => self.keep(at),
            Press::Stop => self.stop(at),
            Press::Play => self.play(at),
            Press::Band(who) => self.hire(who, at),
            Press::One(nth, deed) => self.one(at, nth, deed),
        }
    }

    fn hire(&mut self, who: Who, at: Sample) {
        self.band.who = who;
        match &self.set {
            Set::First { from } => self.band.play(at, Beat::free(*from)),
            Set::Together {
                cycle,
                clock: Clock::Going { origin, .. },
                ..
            } => self.band.play(at, Beat::of(*origin, cycle.samples())),
            Set::Blank | Set::Together { .. } => {}
        }
    }

    /// What concerns one circle. A deed that the circle or the clock has no place for leaves all as it was.
    fn one(&mut self, at: Sample, nth: Nth, deed: Deed) {
        let room = self.room;
        let Set::Together {
            cycle,
            clock,
            cells,
        } = &mut self.set
        else {
            return;
        };
        let free = room - taken(&*cells, *cycle);
        let adds = match clock {
            Clock::Going {
                hands: Hands::Layer { nth: on, .. },
                ..
            } => *on == nth,
            Clock::Stopped | Clock::Going { .. } => false,
        };
        let Some(cell) = cells.get_mut(usize::from(nth.0)) else {
            return;
        };
        match cell {
            Cell::Cleared(circle) => match (deed, *clock) {
                (
                    Deed::Restore,
                    Clock::Going {
                        origin,
                        hands: Hands::Free { .. },
                    },
                ) => {
                    let switch = match circle.switch.after {
                        Heard::Off => Switch::steady(Heard::Off),
                        // It comes in at the turn, as one that is turned on.
                        Heard::On => Switch {
                            before: Heard::Off,
                            at: turn(at, origin, *cycle),
                            after: Heard::On,
                        },
                    };
                    let circle = circle.clone();
                    *cell = Cell::Circle(Circle { switch, ..circle });
                }
                (Deed::Restore, Clock::Stopped) => *cell = Cell::Circle(circle.clone()),
                (
                    Deed::Restore
                    | Deed::Layer
                    | Deed::Switch
                    | Deed::Loudness(_)
                    | Deed::Undo
                    | Deed::PutBack
                    | Deed::Clear,
                    Clock::Stopped | Clock::Going { .. },
                ) => {}
            },
            Cell::Circle(circle) => match deed {
                Deed::Clear => {
                    if clears(circle, *clock, at).is_ok() {
                        *cell = Cell::Cleared(circle.clone());
                    }
                }
                Deed::Switch => circle.switch = switched(circle, *clock, *cycle, at),
                Deed::Loudness(loudness) => circle.loudness = loudness,
                Deed::Layer => {
                    if let Clock::Going { hands, .. } = clock
                        && let Hands::Free { since } = *hands
                        && circle.layer(*cycle) <= free
                    {
                        let since = at.max(since);
                        *hands = Hands::Layer { nth, since };
                    }
                }
                // While a layer is recorded on it, its last one is heard and can only be finished.
                Deed::Undo | Deed::PutBack if adds => {}
                Deed::Undo => circle.last = circle.last.undone(),
                Deed::PutBack => circle.last = circle.last.put_back(),
                Deed::Restore => {}
            },
        }
    }

    /// What sounds at `n`: what is played now, and the sum of the circles.
    #[must_use]
    pub fn sample(&self, n: Sample) -> i32 {
        match &self.set {
            Set::Blank
            | Set::Together {
                clock: Clock::Stopped,
                ..
            } => 0,
            Set::First { .. } => self.band.sample(n),
            Set::Together {
                cycle,
                clock: Clock::Going { origin, .. },
                cells,
            } => {
                let adding = self.adding();
                cells
                    .iter()
                    .enumerate()
                    .map(|(at, cell)| match cell {
                        Cell::Cleared(_) => 0,
                        Cell::Circle(circle) => {
                            let more = adding
                                .as_ref()
                                .filter(|(nth, _)| usize::from(nth.0) == at)
                                .map(|(_, take)| take);
                            circle.sample(n, (*origin, *cycle), &self.band, more)
                        }
                    })
                    .fold(self.band.sample(n), i32::wrapping_add)
            }
        }
    }

    /// One circle alone at `n`.
    #[must_use]
    pub fn alone(&self, nth: Nth, n: Sample) -> i32 {
        match &self.set {
            Set::Together {
                cycle,
                clock: Clock::Going { origin, .. },
                cells,
            } => match cells.get(usize::from(nth.0)) {
                Some(Cell::Circle(circle)) => circle.sample(n, (*origin, *cycle), &self.band, None),
                Some(Cell::Cleared(_)) | None => 0,
            },
            Set::Blank | Set::First { .. } | Set::Together { .. } => 0,
        }
    }
}

/// The switch of a circle after a press on it.
fn switched(circle: &Circle, clock: Clock, cycle: Cycle, at: Sample) -> Switch {
    let switch = circle.switch;
    match clock {
        Clock::Stopped => Switch::steady(switch.after.other()),
        Clock::Going { .. } if switch.comes(at).is_some() => Switch::steady(switch.before),
        Clock::Going { origin, .. } => {
            let before = switch.by(at);
            Switch {
                before,
                // A circle that is not full yet is not heard before it is.
                at: turn(at, origin, cycle).max(circle.first.until),
                after: before.other(),
            }
        }
    }
}

/// Why a circle cannot be cleared now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stays {
    /// It is heard, or will be at the turn.
    Sounds,
    /// Something is recorded, onto it or beside it.
    Records,
}

/// Whether a circle can be cleared.
///
/// # Errors
///
/// Why not, where it has to stay.
pub fn clears(circle: &Circle, clock: Clock, at: Sample) -> Result<(), Stays> {
    match clock {
        Clock::Stopped => Ok(()),
        Clock::Going {
            hands: Hands::New { .. } | Hands::Layer { .. },
            ..
        } => Err(Stays::Records),
        Clock::Going { .. } if circle.first.until > at => Err(Stays::Records),
        Clock::Going { .. } => match (circle.switch.by(at), circle.switch.comes(at)) {
            (Heard::Off, None) => Ok(()),
            (Heard::On, _) | (Heard::Off, Some(_)) => Err(Stays::Sounds),
        },
    }
}
