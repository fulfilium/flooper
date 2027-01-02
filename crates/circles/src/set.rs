//! The circles, and what each press does to them. A press is at a sample of the clock and acts there.

use flooper::tape::RAMP;

use crate::Sample;
use crate::circle::{Away, Circle, Inner, Last, Level, Loudness, Mute, Part, Steps, Take, nths};
use crate::length::{Cycle, GRAIN, LONGEST, Length, SHORTEST};
use crate::tape::{PAGE, Played};

/// The number of a circle, from 0. It never changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nth(pub u8);

/// What a person does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Begins a circle. What was stopped stays silent, and is off from then on.
    New,
    /// Ends the circle or the layer that is recorded.
    Finish,
    /// Ends it too, and takes it away: the circle can be restored, and the layer put back. Taps that are recorded again
    /// are thrown away.
    Drop,
    One(Nth, Deed),
    /// Silences or plays one of the circles inside a circle, by its place among them.
    Part(Nth, u8),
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
    /// Takes away what was added last, and `PutBack` brings it again.
    Undo,
    PutBack,
    /// Takes the circle away, and `Restore` brings it again.
    Clear,
    Restore,
    /// Records the taps of the circles inside it again, for one turn.
    Tap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pressed {
    pub at: Sample,
    pub press: Press,
}

/// Whether a circle is heard on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    On,
    Off,
    /// Heard until this sample, where a circle that has it begins to sound.
    Until(Sample),
}

impl Switch {
    fn level(self, circle: &Circle) -> Level {
        match self {
            Switch::Off => Level::Silent,
            Switch::On | Switch::Until(_) => Level::At(circle.loudness),
        }
    }

    fn pressed(self) -> Switch {
        match self {
            Switch::On | Switch::Until(_) => Switch::Off,
            Switch::Off => Switch::On,
        }
    }

    /// Not silent later.
    fn spared(self) -> Switch {
        match self {
            Switch::On | Switch::Until(_) => Switch::On,
            Switch::Off => Switch::Off,
        }
    }

    fn silent_from(self, fall: Sample) -> Switch {
        match self {
            Switch::On => Switch::Until(fall),
            Switch::Until(before) => Switch::Until(before.min(fall)),
            Switch::Off => Switch::Off,
        }
    }
}

/// What a number has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Circle(Circle, Switch),
    /// The circle that was cleared at this sample. It can be restored until another one has its number or needs its tape.
    /// With it go the circles in it that were to fall silent and now do not, which fall silent if it is restored.
    Cleared(Circle, Switch, Sample, Vec<Nth>),
    /// No circle, or one that is recorded now.
    Free,
}

impl Cell {
    /// The circle that it has, with one that can be restored.
    fn circle(&self) -> Option<&Circle> {
        match self {
            Cell::Circle(circle, _) | Cell::Cleared(circle, ..) => Some(circle),
            Cell::Free => None,
        }
    }
}

/// A change of how loud something was heard while it was recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    /// The number of a circle, or the place of a part.
    of: u8,
    at: Sample,
    before: Level,
    after: Level,
}

/// What is recorded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hands {
    Free,
    /// A circle: what the hands play, and the circles that are pressed.
    New {
        nth: Nth,
        from: Sample,
        longest: Length,
        pressed: Vec<Nth>,
        changes: Vec<Change>,
    },
    Layer {
        nth: Nth,
        since: Sample,
        /// The most samples that there is room for.
        room: Sample,
    },
    /// The taps of the circles inside this one, for one turn.
    Taps {
        nth: Nth,
        since: Sample,
        /// How loud each part was when it began, and how loud it is.
        began: Vec<Level>,
        now: Vec<Level>,
        changes: Vec<Change>,
    },
}

static FREE: Hands = Hands::Free;

impl Hands {
    /// That a circle was pressed, and how loud that made it.
    fn press(&mut self, nth: Nth, at: Sample, before: Level, after: Level) {
        match self {
            Hands::New { pressed, .. } => {
                if !pressed.contains(&nth) {
                    pressed.push(nth);
                }
            }
            Hands::Free | Hands::Layer { .. } | Hands::Taps { .. } => {}
        }
        self.changed(nth, at, before, after);
    }

    fn changed(&mut self, nth: Nth, at: Sample, before: Level, after: Level) {
        match self {
            Hands::New { changes, .. } if before != after => changes.push(Change {
                of: nth.0,
                at,
                before,
                after,
            }),
            Hands::Free | Hands::New { .. } | Hands::Layer { .. } | Hands::Taps { .. } => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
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

/// The most samples that a recording can have where so many are left: its pages can begin and end within it.
fn fits(left: Sample) -> Sample {
    left - 2 * PAGE - Sample::from(RAMP)
}

/// Gives this to a number, which is one of these or the next.
fn put(cells: &mut Vec<Cell>, nth: Nth, new: Cell) {
    match cells.get_mut(usize::from(nth.0)) {
        Some(cell) => *cell = new,
        None => cells.push(new),
    }
}

fn circle_at(cells: &mut [Cell], nth: Nth) -> Option<(&mut Circle, &mut Switch)> {
    match cells.get_mut(usize::from(nth.0))? {
        Cell::Circle(circle, switch) => Some((circle, switch)),
        Cell::Cleared(..) | Cell::Free => None,
    }
}

/// The samples of tape that these have. A cleared circle keeps its own, because it can be restored. A take that several
/// circles hold is on the tape once.
pub(crate) fn taken<'a>(cells: impl IntoIterator<Item = &'a Cell>) -> Sample {
    let mut takes: Vec<Take> = vec![];
    for circle in cells.into_iter().filter_map(Cell::circle) {
        circle.made.takes(&mut |take| takes.push(take));
    }
    takes.sort_unstable_by_key(|take| (take.since, take.until));
    takes.dedup_by_key(|take| (take.since, take.until));
    takes.iter().map(Take::tape).sum()
}

/// The circle that was cleared last, of those with a number that `may` be meant.
fn cleared_last(cells: &[Cell], may: impl Fn(Nth) -> bool) -> Option<Nth> {
    let cells = (0..).map(Nth).zip(cells).filter(|(nth, _)| may(*nth));
    let cleared = cells.filter_map(|(nth, cell)| match cell {
        Cell::Cleared(_, _, at, _) => Some((*at, nth)),
        Cell::Circle(..) | Cell::Free => None,
    });
    cleared.max_by_key(|(at, _)| *at).map(|(_, nth)| nth)
}

/// The circle that was cleared last, of those that can come back.
#[must_use]
pub fn cleared(cells: &[Cell]) -> Option<Nth> {
    cleared_last(cells, |_| true)
}

/// The number that a new circle gets: that of the one that was cleared last, or the first that no circle has. A number
/// that is held inside a circle is not given again.
fn free(cells: &[Cell]) -> Nth {
    let mut held = vec![];
    for circle in cells.iter().filter_map(Cell::circle) {
        circle.made.held(&mut |nth| held.push(nth));
    }
    // A hundredth circle is not made by hand.
    #[allow(clippy::cast_possible_truncation)]
    let circles = cells.len() as u8;
    let mut numbers = (0..).map(Nth).zip(cells);
    cleared_last(cells, |nth| !held.contains(&nth))
        .or_else(|| {
            numbers.find_map(|(nth, cell)| {
                (matches!(cell, Cell::Free) && !held.contains(&nth)).then_some(nth)
            })
        })
        .unwrap_or(Nth(circles))
}

/// The most samples that a recording can have: what is cleared gives its tape to it.
fn left(cells: &[Cell], room: Sample) -> Sample {
    let circles = cells.iter().filter(|cell| matches!(cell, Cell::Circle(..)));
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
            Cell::Circle(..) | Cell::Free => {}
        }
    }
}

/// Changes the switches of these circles, where they are on the page.
fn switch_all(cells: &mut [Cell], of: &[Nth], to: impl Fn(Switch) -> Switch) {
    for nth in of {
        if let Some((_, switch)) = circle_at(cells, *nth) {
            *switch = to(*switch);
        }
    }
}

/// The numbers of the circles that are heard inside a circle.
fn inside(cells: &[Cell], nth: Nth) -> Vec<Nth> {
    let circle = cells.get(usize::from(nth.0)).and_then(Cell::circle);
    let inner = circle.and_then(|circle| circle.made.inner());
    inner.map_or_else(Vec::new, |(_, inner)| nths(inner))
}

/// Whether a circle on the page has this one in it.
fn held_on_page(cells: &[Cell], nth: Nth) -> bool {
    (0..).map(Nth).zip(cells).any(|(by, cell)| match cell {
        Cell::Circle(..) => inside(cells, by).contains(&nth),
        Cell::Cleared(..) | Cell::Free => false,
    })
}

/// Lets those of these circles go on that were to fall silent, where no other circle on the page is to be heard in
/// their place, and says which they are.
fn spare(cells: &mut [Cell], of: &[Nth]) -> Vec<Nth> {
    let mut spared = vec![];
    for &nth in of {
        let held = held_on_page(cells, nth);
        if let Some((_, switch @ Switch::Until(_))) = circle_at(cells, nth)
            && !held
        {
            *switch = Switch::On;
            spared.push(nth);
        }
    }
    spared
}

/// Gives the page its circles back, heard if they were heard when a circle took them. What was done to one since stays,
/// and one that was cleared since is restored.
fn take_out(cells: &mut Vec<Cell>, inner: &[Inner]) {
    for inner in inner {
        let (loudness, switch) = match inner.was {
            Level::Silent => (Loudness::AS_PLAYED, Switch::Off),
            Level::At(loudness) => (loudness, Switch::On),
        };
        let held = held_on_page(cells, inner.nth);
        match cells.get_mut(usize::from(inner.nth.0)) {
            Some(Cell::Circle(_, now)) => match (*now, switch) {
                // Another circle is to be heard in its place.
                (Switch::Until(_), Switch::On) if held => {}
                (_, Switch::On) => *now = Switch::On,
                (_, Switch::Off | Switch::Until(_)) => {}
            },
            Some(cell @ Cell::Cleared(..)) => {
                if let Cell::Cleared(circle, ..) = std::mem::replace(cell, Cell::Free) {
                    *cell = Cell::Circle(circle, switch);
                }
            }
            Some(Cell::Free) | None => {
                let made = inner.made.clone();
                put(
                    cells,
                    inner.nth,
                    Cell::Circle(Circle { made, loudness }, switch),
                );
            }
        }
    }
}

fn undo(cells: &mut Vec<Cell>, nth: Nth) {
    let Some((circle, _)) = circle_at(cells, nth) else {
        return;
    };
    let mut out = None;
    circle.made.last = match std::mem::replace(&mut circle.made.last, Last::Nothing) {
        Last::Kept(part) => {
            match &part {
                Part::Played(_) => {}
                Part::Circles(_, inner) => out = Some(inner.clone()),
            }
            Last::Undone(part)
        }
        Last::Tapped(Away::Old, heard, other) => Last::Tapped(Away::New, other, heard),
        last @ (Last::Nothing | Last::Undone(_) | Last::Tapped(Away::New, ..)) => last,
    };
    if let Some(inner) = out {
        take_out(cells, &inner);
    }
}

fn put_back(cells: &mut [Cell], nth: Nth) {
    let Some((circle, _)) = circle_at(cells, nth) else {
        return;
    };
    let mut silence = vec![];
    circle.made.last = match std::mem::replace(&mut circle.made.last, Last::Nothing) {
        Last::Undone(part) => {
            match &part {
                Part::Played(_) => {}
                Part::Circles(_, inner) => silence = nths(inner),
            }
            Last::Kept(part)
        }
        Last::Tapped(Away::New, heard, other) => Last::Tapped(Away::Old, other, heard),
        last @ (Last::Nothing | Last::Kept(_) | Last::Tapped(Away::Old, ..)) => last,
    };
    switch_all(cells, &silence, |_| Switch::Off);
}

/// A recording of a circle that is over.
struct Recorded {
    nth: Nth,
    from: Sample,
    longest: Length,
    pressed: Vec<Nth>,
    changes: Vec<Change>,
}

impl Recorded {
    /// Makes the circle of it, of what the hands played and of the circles that were pressed.
    fn end(self, at: Sample, cycle: Cycle, origin: Sample, cells: &mut Vec<Cell>) {
        let Recorded {
            nth,
            from,
            longest,
            pressed,
            changes,
        } = self;
        let length = Length::of(cycle, at - from, longest);
        let len = length.samples(cycle);
        let take = Take {
            since: from,
            until: from + length.played(cycle, at - from),
            place: (from - origin).rem_euclid(len),
        };
        let inner: Vec<Inner> = pressed
            .iter()
            .filter_map(|&of| {
                let (circle, switch) = circle_at(cells, of)?;
                let was = switch.level(circle);
                let mine = || changes.iter().filter(|change| change.of == of.0);
                let mut then = mine()
                    .map(|change| (change.at - from, change.after))
                    .collect();
                one_a_sample(&mut then);
                let first = mine().next().map_or(was, |change| change.before);
                let steps = Steps { first, then };
                let period = circle.made.length.samples(cycle);
                Some(Inner {
                    nth: of,
                    made: circle.made.heard_only(),
                    phase: (from - origin).rem_euclid(period),
                    steps,
                    mute: Mute::AsTapped,
                    was,
                })
            })
            .collect();
        // They are heard until the new one has its first turn behind it, and can be heard in their place.
        let fall = at.max(from + len);
        switch_all(cells, &nths(&inner), |switch| switch.silent_from(fall));
        let last = if inner.is_empty() {
            Last::Nothing
        } else {
            Last::Kept(Part::Circles(take, inner))
        };
        let circle = Circle::new(length, take, last);
        put(cells, nth, Cell::Circle(circle, Switch::On));
    }
}

/// Puts the taps that were recorded from `since` on in place of the ones that the circle had, and keeps those.
fn tapped(
    circle: &mut Circle,
    cycle: Cycle,
    origin: Sample,
    since: Sample,
    began: &[Level],
    changes: &[Change],
) {
    let len = circle.made.length.samples(cycle);
    let last = std::mem::replace(&mut circle.made.last, Last::Nothing);
    // The circles are the last part, or one of those under it. What else was last goes under.
    let (mut heard, other) = match last {
        Last::Kept(part @ Part::Circles(..)) | Last::Tapped(_, part @ Part::Circles(..), _) => {
            (Some(part), None)
        }
        Last::Kept(part) | Last::Tapped(_, part, _) => (None, Some(part)),
        Last::Nothing | Last::Undone(_) => (None, None),
    };
    let under = &mut circle.made.under;
    under.extend(other);
    if heard.is_none() {
        let circles = under
            .iter()
            .position(|part| matches!(part, Part::Circles(..)));
        heard = circles.map(|at| under.remove(at));
    }
    let Some(Part::Circles(take, inner)) = heard else {
        return;
    };
    let place = |at: Sample| (at - origin - take.place).rem_euclid(len);
    let new = inner
        .iter()
        .zip(0_u8..)
        .zip(began)
        .map(|((inner, of), began)| {
            let mut taps = vec![(place(since), *began)];
            let changes = changes.iter().filter(|change| change.of == of);
            taps.extend(changes.map(|change| (place(change.at), change.after)));
            let mut steps = over_a_turn(taps);
            let mut mute = Mute::AsTapped;
            // A part that was silent all the way round is one that a press can still play.
            if steps.first == Level::Silent && steps.then.is_empty() {
                steps.first = Level::At(inner.loudness());
                mute = Mute::Silent;
            }
            Inner {
                steps,
                mute,
                ..inner.clone()
            }
        })
        .collect();
    let turn = Take {
        until: take.since + len,
        ..take
    };
    circle.made.last = Last::Tapped(
        Away::Old,
        Part::Circles(turn, new),
        Part::Circles(take, inner),
    );
}

/// Of the presses at one sample the last is what was heard: the page never had the others.
fn one_a_sample(changes: &mut Vec<(Sample, Level)>) {
    changes.dedup_by(|later, kept| {
        let same = later.0 == kept.0;
        if same {
            kept.1 = later.1;
        }
        same
    });
}

/// The steps over a turn of what was tapped, each at its place in it.
fn over_a_turn(mut taps: Vec<(Sample, Level)>) -> Steps {
    taps.sort_by_key(|(place, _)| *place);
    one_a_sample(&mut taps);
    // What is heard at the end of a turn is what it begins with.
    let first = taps.last().map_or(Level::Silent, |(_, level)| *level);
    let mut before = first;
    taps.retain(|(_, level)| std::mem::replace(&mut before, *level) != *level);
    Steps { first, then: taps }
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
            Hands::New { nth, .. } => *nth,
            Hands::Free | Hands::Layer { .. } | Hands::Taps { .. } => free(self.cells()),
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
    pub fn hands(&self) -> &Hands {
        match &self.set {
            Set::Together {
                clock: Clock::Going { hands, .. },
                ..
            } => hands,
            Set::Blank | Set::First { .. } | Set::Together { .. } => &FREE,
        }
    }

    /// While the taps are recorded, whether this part of the circle is tapped to be heard.
    #[must_use]
    pub fn tapped(&self, part: u8) -> Option<Level> {
        match self.hands() {
            Hands::Taps { now, .. } => now.get(usize::from(part)).copied(),
            Hands::Free | Hands::New { .. } | Hands::Layer { .. } => None,
        }
    }

    /// What is still recorded onto a circle.
    #[must_use]
    pub fn adding(&self) -> Option<(Nth, Take)> {
        let Set::Together {
            cycle,
            clock: Clock::Going { origin, hands },
            cells,
        } = &self.set
        else {
            return None;
        };
        match *hands {
            Hands::Layer { nth, since, .. } => {
                let Some(Cell::Circle(circle, _)) = cells.get(usize::from(nth.0)) else {
                    return None;
                };
                let len = circle.made.length.samples(*cycle);
                let take = Take {
                    since,
                    until: Sample::MAX / 2,
                    place: (since - origin).rem_euclid(len),
                };
                Some((nth, take))
            }
            Hands::Free | Hands::New { .. } | Hands::Taps { .. } => None,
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
                cells,
            } => match hands {
                Hands::Free => None,
                Hands::New { from, longest, .. } => Some((*from, from + longest.samples(*cycle))),
                Hands::Layer { since, room, .. } => Some((*since, since + room)),
                Hands::Taps { nth, since, .. } => {
                    let circle = cells.get(usize::from(nth.0)).and_then(Cell::circle)?;
                    Some((*since, since + circle.made.length.samples(*cycle)))
                }
            },
            Set::Blank | Set::Together { .. } => None,
        }
    }

    /// Calls `keep` with each interval of what was played that is in a circle, or can still be.
    pub fn needs(&self, mut keep: impl FnMut(Sample, Sample)) {
        let mut each = |since, until| keep(since, until + Sample::from(RAMP));
        for circle in self.cells().iter().filter_map(Cell::circle) {
            circle.made.takes(&mut |take| each(take.since, take.until));
        }
        // Taps that are recorded take no tape.
        let played = match self.hands() {
            Hands::Taps { .. } => None,
            Hands::Free | Hands::New { .. } | Hands::Layer { .. } => self.recorded(),
        };
        if let Some((since, until)) = played {
            each(since, until);
        }
    }

    /// The next sample at which something happens without a press: a recording is as long as it can be, or a circle
    /// falls silent because one that has it begins to sound.
    #[must_use]
    pub fn next(&self) -> Option<Sample> {
        let falls = self.cells().iter().filter_map(|cell| match cell {
            Cell::Circle(_, Switch::Until(fall)) => Some(*fall),
            Cell::Circle(_, Switch::On | Switch::Off) | Cell::Cleared(..) | Cell::Free => None,
        });
        let full = self.recorded().map(|(_, full)| full);
        falls.chain(full).min()
    }

    /// Does all that happens without a press up to `at`.
    pub fn by(&mut self, at: Sample) {
        while let Some(next) = self.next().filter(|next| *next <= at) {
            if !self.fall(next) {
                self.finish(next);
            }
        }
    }

    /// Silences what falls silent by `at`, and says whether anything did.
    fn fall(&mut self, at: Sample) -> bool {
        let Set::Together { clock, cells, .. } = &mut self.set else {
            return false;
        };
        let mut fell = false;
        for (nth, cell) in (0..).map(Nth).zip(cells) {
            let Cell::Circle(circle, switch) = cell else {
                continue;
            };
            let Switch::Until(falls) = *switch else {
                continue;
            };
            if falls <= at {
                let before = switch.level(circle);
                *switch = Switch::Off;
                fell = true;
                match clock {
                    Clock::Going { hands, .. } => hands.changed(nth, falls, before, Level::Silent),
                    Clock::Stopped => {}
                }
            }
        }
        fell
    }

    /// Ends what is recorded. The circle has the length that the recording is snapped to, and plays from here on. What was
    /// not played is silence in it. Taps that have not gone round yet are left as they are.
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
                let circle = Circle::new(Length::TURN, take, Last::Nothing);
                self.set = Set::Together {
                    cycle,
                    clock: Clock::Going {
                        origin: from,
                        hands: Hands::Free,
                    },
                    cells: vec![Cell::Circle(circle, Switch::On)],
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
                Hands::New {
                    nth,
                    from,
                    longest,
                    pressed,
                    changes,
                } => {
                    let recorded = Recorded {
                        nth,
                        from,
                        longest,
                        pressed,
                        changes,
                    };
                    recorded.end(at, *cycle, *origin, cells);
                    Ended::Circle(nth)
                }
                Hands::Layer { nth, since, .. } => {
                    let Some((circle, _)) = circle_at(cells, nth) else {
                        return Ended::Nothing;
                    };
                    let len = circle.made.length.samples(*cycle);
                    let take = Take {
                        since,
                        until: at,
                        place: (since - *origin).rem_euclid(len),
                    };
                    let layer = Last::Kept(Part::Played(take));
                    match std::mem::replace(&mut circle.made.last, layer) {
                        Last::Kept(before) | Last::Tapped(_, before, _) => {
                            circle.made.under.push(before);
                        }
                        Last::Nothing | Last::Undone(_) => {}
                    }
                    Ended::Layer(nth)
                }
                Hands::Taps {
                    nth,
                    since,
                    began,
                    now,
                    changes,
                } => {
                    let Some((circle, _)) = circle_at(cells, nth) else {
                        return Ended::Nothing;
                    };
                    if at < since + circle.made.length.samples(*cycle) {
                        *hands = Hands::Taps {
                            nth,
                            since,
                            began,
                            now,
                            changes,
                        };
                    } else {
                        tapped(circle, *cycle, *origin, since, &began, &changes);
                    }
                    Ended::Nothing
                }
            },
        }
    }

    fn throw_taps(&mut self) {
        if let Set::Together {
            clock: Clock::Going { hands, .. },
            ..
        } = &mut self.set
            && let Hands::Taps { .. } = hands
        {
            *hands = Hands::Free;
        }
    }

    fn stop(&mut self, at: Sample) {
        self.throw_taps();
        self.finish(at);
        if let Set::Together { clock, cells, .. } = &mut self.set {
            *clock = Clock::Stopped;
            for cell in cells {
                match cell {
                    Cell::Circle(_, switch @ Switch::Until(_)) => *switch = Switch::Off,
                    Cell::Circle(_, Switch::On | Switch::Off) | Cell::Cleared(..) | Cell::Free => {}
                }
            }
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
                    Cell::Circle(_, switch) => *switch = Switch::Off,
                    Cell::Cleared(..) | Cell::Free => {}
                }
            }
            *clock = Clock::Going {
                origin: at,
                hands: Hands::Free,
            };
        }
    }

    /// The same for a press inside a circle, which is then the one that is on.
    fn start_on(&mut self, at: Sample, nth: Nth) {
        let stood = matches!(
            self.set,
            Set::Together {
                clock: Clock::Stopped,
                ..
            }
        );
        self.alone_from(at);
        if stood && let Set::Together { cells, .. } = &mut self.set {
            switch_all(cells, &[nth], |_| Switch::On);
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
                        pressed: vec![],
                        changes: vec![],
                    };
                }
                Hands::New { .. } | Hands::Layer { .. } | Hands::Taps { .. } => {}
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
            Press::Drop => {
                self.throw_taps();
                match self.finish(at) {
                    Ended::Nothing => {}
                    Ended::Circle(nth) => self.one(at, nth, Deed::Clear),
                    Ended::Layer(nth) => self.one(at, nth, Deed::Undo),
                }
            }
            Press::Stop => self.stop(at),
            Press::Play => self.play(at),
            Press::One(nth, deed) => self.one(at, nth, deed),
            Press::Part(nth, part) => self.part(at, nth, part),
        }
    }

    /// Silences or plays a circle inside a circle.
    fn part(&mut self, at: Sample, nth: Nth, part: u8) {
        let on_page = matches!(self.cells().get(usize::from(nth.0)), Some(Cell::Circle(..)));
        // How loud the circle that has it is heard goes into the steps of a recording, and this would not.
        let recorded = matches!(self.hands(), Hands::New { .. });
        let of = part;
        let part = usize::from(part);
        if !on_page || recorded || part >= inside(self.cells(), nth).len() {
            return;
        }
        self.start_on(at, nth);
        let Set::Together { clock, cells, .. } = &mut self.set else {
            return;
        };
        let Some((circle, switch)) = circle_at(cells, nth) else {
            return;
        };
        // A press on a part of a silent circle would be heard by nobody.
        *switch = switch.spared();
        match clock {
            Clock::Going {
                hands:
                    Hands::Taps {
                        nth: on,
                        now,
                        changes,
                        ..
                    },
                ..
            } if *on == nth => {
                let inner = circle.made.inner().and_then(|(_, inner)| inner.get(part));
                let (Some(level), Some(inner)) = (now.get_mut(part), inner) else {
                    return;
                };
                let after = match level {
                    Level::Silent => Level::At(inner.loudness()),
                    Level::At(_) => Level::Silent,
                };
                let before = std::mem::replace(level, after);
                changes.push(Change {
                    of,
                    at,
                    before,
                    after,
                });
            }
            Clock::Going { .. } | Clock::Stopped => {
                if let Some(inner) = circle
                    .made
                    .inner_mut()
                    .and_then(|inner| inner.get_mut(part))
                {
                    inner.mute = inner.mute.other();
                }
            }
        }
    }

    /// Begins to record the taps of the circles inside a circle again.
    fn tap(&mut self, at: Sample, nth: Nth) {
        let on_page = matches!(self.cells().get(usize::from(nth.0)), Some(Cell::Circle(..)));
        if !on_page || inside(self.cells(), nth).is_empty() || *self.hands() != Hands::Free {
            return;
        }
        self.start_on(at, nth);
        let Set::Together {
            cycle,
            clock: Clock::Going { origin, hands },
            cells,
        } = &mut self.set
        else {
            return;
        };
        let Some((circle, switch)) = circle_at(cells, nth) else {
            return;
        };
        let len = circle.made.length.samples(*cycle);
        let Some((take, inner)) = circle.made.inner() else {
            return;
        };
        let place = (at - *origin - take.place).rem_euclid(len);
        let began: Vec<Level> = inner
            .iter()
            .map(|inner| match inner.mute {
                Mute::Silent => Level::Silent,
                Mute::AsTapped => inner.steps.at(place),
            })
            .collect();
        *switch = Switch::On;
        *hands = Hands::Taps {
            nth,
            since: at,
            now: began.clone(),
            began,
            changes: vec![],
        };
    }

    /// What concerns one circle. A deed that the circle or the clock has no place for leaves all as it was.
    fn one(&mut self, at: Sample, nth: Nth, deed: Deed) {
        if let (Deed::Switch, Some(Cell::Circle(..))) = (deed, self.cells().get(usize::from(nth.0)))
        {
            self.alone_from(at);
        }
        let (layer, room) = (self.layer(), self.room);
        // What makes a circle another one waits until the recording of a circle is done, and until what is recorded on
        // this one is.
        let waits = self.adding().is_some_and(|(on, _)| on == nth)
            || match self.hands() {
                Hands::New { .. } => true,
                Hands::Taps { nth: on, .. } => *on == nth,
                Hands::Free | Hands::Layer { .. } => false,
            };
        if deed == Deed::Tap {
            self.tap(at, nth);
            return;
        }
        let Set::Together { clock, cells, .. } = &mut self.set else {
            return;
        };
        let holds = inside(cells, nth);
        let Some(cell) = cells.get_mut(usize::from(nth.0)) else {
            return;
        };
        match (cell, deed) {
            (Cell::Circle(circle, switch), Deed::Switch | Deed::Loudness(_)) => {
                let before = switch.level(circle);
                if let Deed::Loudness(loudness) = deed {
                    circle.loudness = loudness;
                } else {
                    *switch = switch.pressed();
                }
                let after = switch.level(circle);
                match clock {
                    Clock::Going { hands, .. } => hands.press(nth, at, before, after),
                    Clock::Stopped => {}
                }
            }
            (Cell::Circle(..), Deed::Layer) => match (clock, layer) {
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
            (Cell::Circle(..), Deed::Undo) if !waits => undo(cells, nth),
            (Cell::Circle(..), Deed::PutBack) if !waits => put_back(cells, nth),
            (cell @ Cell::Circle(..), Deed::Clear) if !waits => {
                if let Cell::Circle(circle, switch) = std::mem::replace(cell, Cell::Free) {
                    // What was to fall silent for it stays.
                    let spared = spare(cells, &holds);
                    put(cells, nth, Cell::Cleared(circle, switch, at, spared));
                }
            }
            (cell @ Cell::Cleared(..), Deed::Restore) if !waits => {
                if let Cell::Cleared(circle, switch, _, spared) =
                    std::mem::replace(cell, Cell::Free)
                {
                    *cell = Cell::Circle(circle, switch.spared());
                    switch_all(cells, &spared, |_| Switch::Off);
                }
            }
            (
                Cell::Circle(..) | Cell::Cleared(..) | Cell::Free,
                Deed::Undo | Deed::PutBack | Deed::Clear | Deed::Restore | Deed::Tap,
            )
            | (Cell::Cleared(..) | Cell::Free, Deed::Layer | Deed::Switch | Deed::Loudness(_)) => {}
        }
    }

    /// The sum of the circles at `n`, where all that happens without a press up to `n` is done.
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
        let Set::Together {
            cycle,
            clock: Clock::Going { origin, hands },
            cells,
        } = &self.set
        else {
            return 0;
        };
        let Some(Cell::Circle(circle, switch)) = cells.get(usize::from(nth.0)) else {
            return 0;
        };
        let level = switch.level(circle);
        if level == Level::Silent {
            return 0;
        }
        let made = &circle.made;
        let len = made.length.samples(*cycle);
        let place = (n - origin).rem_euclid(len);
        let sum = match hands {
            Hands::Taps { nth: on, now, .. } if *on == nth => {
                made.sum_tapped(now, place, *cycle, n, played)
            }
            Hands::Free | Hands::New { .. } | Hands::Layer { .. } | Hands::Taps { .. } => {
                made.sum(place, *cycle, n, played)
            }
        };
        let adding = self.adding().filter(|(on, _)| *on == nth);
        let sum = adding.map_or(sum, |(_, take)| {
            sum.wrapping_add(take.at(place, len, n, |m| played.at(m)))
        });
        level.of(sum)
    }
}
