//! The laws of `docs/circles.md`, on what the page to try plays.

use std::num::NonZeroU32;

use flooper::tape::RAMP;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, prop_oneof, proptest};

use crate::band::Band;
use crate::circle::{Circle, Loudness};
use crate::length::{Cycle, LONGEST, Length};
use crate::player::Player;
use crate::set::{Cell, Circles, Clock, Deed, Hands, Nth, Press, Pressed, Set, Switch, taken};
use crate::start::Start;
use crate::tape::{PAGE, Played};
use crate::{RATE, Sample};

/// The band before the clock began, and then a saw that is at another height at each sample of a second.
#[derive(Default)]
struct Heard(Band);

impl Played for Heard {
    fn at(&self, n: Sample) -> i32 {
        if n < 0 {
            self.0.at(n)
        } else {
            i32::try_from((n * 7_919).rem_euclid(RATE) - RATE / 2).unwrap() * 256
        }
    }
}

fn heard(start: Start) -> Heard {
    Heard(start.made().1)
}

fn play(start: Start) -> Circles {
    let (mut circles, _) = start.made();
    let press = Press::Play;
    circles.press(Pressed { at: 0, press });
    circles
}

/// Samples with odd steps between them, over more than the longest circle that [`Start`] makes.
fn some(from: Sample) -> impl Iterator<Item = Sample> {
    (0..800).map(move |n| from + n * 997)
}

fn nth(circles: &Circles) -> impl Iterator<Item = Nth> {
    (0..).map(Nth).take(circles.cells().len())
}

/// A cycle that neither 3 nor 4 divides as it was pressed, and a circle of each of these lengths, all on.
fn of_each_length() -> (Circles, Cycle) {
    const PRESSED: Sample = 100_003;
    let cycle = Cycle::nearest(PRESSED);
    let mut circles = Circles::new(20 * LONGEST);
    let mut press = |at, press| circles.press(Pressed { at, press });
    press(0, Press::New);
    press(PRESSED, Press::Finish);
    let turns = |turns| Length::Turns(NonZeroU32::new(turns).unwrap());
    let lengths = [
        Length::Quarter,
        Length::Third,
        Length::Half,
        turns(2),
        turns(3),
    ];
    let mut at = 2 * PRESSED;
    for length in lengths {
        press(at, Press::New);
        at += length.samples(cycle);
        press(at, Press::Finish);
        at += 1_000;
    }
    for (cell, length) in circles
        .cells()
        .iter()
        .zip([Length::TURN].into_iter().chain(lengths))
    {
        assert!(matches!(cell, Cell::Circle(circle, _) if circle.made.length == length));
    }
    (circles, cycle)
}

#[test]
fn ten_hours_later_each_circle_is_where_it_was() {
    let (circles, cycle) = of_each_length();
    // As many turns as all lengths divide.
    let all = 6 * cycle.samples();
    let later = all * (10 * 60 * LONGEST / all + 1);
    for nth in nth(&circles) {
        let mut sounds = 0;
        for n in some(2 * all) {
            let sample = circles.alone(nth, n, &Heard::default());
            assert_eq!(
                sample,
                circles.alone(nth, n + later, &Heard::default()),
                "{nth:?} at {n}"
            );
            sounds += i32::from(sample != 0);
        }
        assert!(sounds > 100, "{nth:?} hardly sounds");
    }
}

#[test]
fn the_order_of_the_circles_does_not_matter() {
    let circles = play(Start::Twelve);
    let mut turned = circles.clone();
    if let Set::Together { cells, .. } = &mut turned.set {
        cells.reverse();
        cells.rotate_left(5);
    }
    let heard = heard(Start::Twelve);
    for n in some(0) {
        assert_eq!(circles.sample(n, &heard), turned.sample(n, &heard));
    }
}

fn a_press() -> impl Strategy<Value = Press> {
    let nth = || (0..6_u8).prop_map(Nth);
    let loudness = (1..=15_u8).prop_map(|tenths| Loudness::new(tenths).unwrap());
    prop_oneof![
        Just(Press::New),
        Just(Press::Finish),
        nth().prop_map(|nth| Press::One(nth, Deed::Layer)),
        nth().prop_map(|nth| Press::One(nth, Deed::Switch)),
        (nth(), loudness).prop_map(|(nth, loudness)| Press::One(nth, Deed::Loudness(loudness))),
        nth().prop_map(|nth| Press::One(nth, Deed::Undo)),
        nth().prop_map(|nth| Press::One(nth, Deed::PutBack)),
        nth().prop_map(|nth| Press::One(nth, Deed::Clear)),
        nth().prop_map(|nth| Press::One(nth, Deed::Restore)),
        nth().prop_map(|nth| Press::One(nth, Deed::Tap)),
        (nth(), 0..3_u8).prop_map(|(nth, part)| Press::Part(nth, part)),
        Just(Press::Drop),
        Just(Press::Stop),
        Just(Press::Play),
    ]
}

/// The circles that a press is about: the one that it names or that the recording that it ends is on, those inside it,
/// and those that were pressed while it was recorded.
fn touches(circles: &Circles, press: Press) -> Vec<Nth> {
    let mut touched = match (press, circles.hands()) {
        (Press::One(nth, _) | Press::Part(nth, _), _) => vec![nth],
        (Press::New | Press::Finish | Press::Drop | Press::Stop, hands) => match hands {
            Hands::Free => vec![],
            Hands::New { nth, pressed, .. } => pressed.iter().copied().chain([*nth]).collect(),
            Hands::Layer { nth, .. } | Hands::Taps { nth, .. } => vec![*nth],
        },
        (Press::Play, _) => vec![],
    };
    for nth in touched.clone() {
        let cell = circles.cells().get(usize::from(nth.0));
        if let Some(Cell::Circle(circle, _) | Cell::Cleared(circle, ..)) = cell
            && let Some((_, inner)) = circle.made.inner()
        {
            touched.extend(inner.iter().map(|inner| inner.nth));
        }
    }
    touched
}

/// What is done to a circle and uses nothing that the circles share. A layer uses the hands and the room.
fn a_deed() -> impl Strategy<Value = Deed> {
    let loudness = (1..=15_u8).prop_map(|tenths| Loudness::new(tenths).unwrap());
    prop_oneof![
        Just(Deed::Switch),
        loudness.prop_map(Deed::Loudness),
        Just(Deed::Undo),
        Just(Deed::PutBack),
        Just(Deed::Clear),
        Just(Deed::Restore),
    ]
}

proptest! {
    /// What is done to several circles gives the same in whatever order it is done.
    #[test]
    fn deeds_on_different_circles_commute(
        deeds in vec(vec(a_deed(), 1..5), 5),
        order in Just((0..5_u8).collect::<Vec<_>>()).prop_shuffle(),
        at in 0..20 * RATE,
    ) {
        let done = |order: &[u8]| {
            let mut circles = play(Start::Five);
            for nth in order {
                for deed in &deeds[usize::from(*nth)] {
                    circles.press(Pressed { at, press: Press::One(Nth(*nth), *deed) });
                }
            }
            circles
        };
        assert_eq!(done(&order), done(&[0, 1, 2, 3, 4]));
    }

    /// Adding, switching, undoing or clearing one circle leaves every other as it was, in what it is made of and in what
    /// was heard of it. All stop and play together, so there the sound is not compared, and a first circle begins anew.
    #[test]
    fn a_press_leaves_the_other_circles_as_they_were(
        presses in vec((0..3 * RATE, a_press()), 1..30),
    ) {
        let (mut circles, heard) = (play(Start::Five), heard(Start::Five));
        let mut at = 0;
        for (later, press) in presses {
            at += later;
            circles.by(at);
            let before = circles.clone();
            circles.press(Pressed { at, press });
            if let Set::Blank | Set::First { .. } = circles.set {
                continue;
            }
            let goes = |circles: &Circles| matches!(circles.set, Set::Together { clock: Clock::Going { .. }, .. });
            let touched = touches(&before, press);
            for nth in nth(&before).filter(|nth| !touched.contains(nth)) {
                let (was, is) = (&before.cells()[usize::from(nth.0)], &circles.cells()[usize::from(nth.0)]);
                // A new circle takes the place of a cleared one.
                let Cell::Circle(was, _) = was else { continue };
                let Cell::Circle(is, _) = is else { panic!("{press:?} cleared {nth:?}") };
                assert_eq!(was, is, "{press:?} changed {nth:?}");
                if goes(&before) && goes(&circles) {
                    for n in some(at).take(40) {
                        assert_eq!(before.alone(nth, n, &heard), circles.alone(nth, n, &heard), "{press:?} changed {nth:?} at {n}");
                    }
                }
            }
        }
    }

    /// No order of presses takes more tape than there is.
    #[test]
    fn there_is_room_for_all_that_is_kept(presses in vec((0..3 * RATE, a_press()), 1..40)) {
        let mut circles = play(Start::AlmostFull);
        let mut at = 0;
        for (later, press) in presses {
            at += later;
            circles.press(Pressed { at, press });
            assert!(taken(circles.cells()) <= circles.room, "after {press:?} at {at}");
        }
    }

    /// The audio thread is told of a press after its sample has sounded. A moment later it plays what the log says.
    #[test]
    fn a_late_press_is_heard_as_one_in_time(
        presses in vec((0..2 * RATE, 0..RATE / 5, a_press()), 1..12),
    ) {
        let mut player = Player::new(play(Start::Five));
        let (mut circles, heard) = (play(Start::Five), heard(Start::Five));
        let mut out = [0; 128];
        let (mut at, mut now) = (0, 0);
        for (later, late, press) in presses {
            at += later;
            let pressed = Pressed { at, press };
            circles.press(pressed);
            now = now.max(at) + late;
            player.press(pressed, now);
            player.block(now, &heard, &mut out);
            now += 128;
        }
        now += Sample::from(RAMP);
        player.block(now, &heard, &mut out);
        for (n, out) in (now..).zip(out) {
            circles.by(n);
            assert_eq!(circles.sample(n, &heard), out, "at {n}");
        }
    }

    /// However close together the presses come, the sound goes on from where it was.
    #[test]
    fn no_press_makes_a_step(presses in vec((0..4_i64, a_press()), 1..12)) {
        let mut player = Player::new(play(Start::Five));
        let heard = heard(Start::Five);
        let (mut with, mut without) = ([0; 128], [0; 128]);
        let mut at = RATE;
        player.block(at, &heard, &mut with);
        for (blocks, press) in presses {
            for _ in 0..blocks {
                at += 128;
                player.block(at, &heard, &mut with);
            }
            at += 128;
            let mut other = player.clone();
            other.block(at, &heard, &mut without);
            player.press(Pressed { at, press }, at);
            player.press(Pressed { at, press: Press::Stop }, at);
            let mut told = player.clone();
            told.block(at, &heard, &mut with);
            assert_eq!(with[0], without[0], "{press:?} at {at}");
            player = told;
        }
    }

    /// A press acts where it is, whenever it arrives: who was told the time at every block has what the log alone says.
    #[test]
    fn two_hosts_with_one_log_are_the_same(presses in vec((0..5 * RATE, a_press()), 1..30)) {
        let (mut often, mut once) = (play(Start::Five), play(Start::Five));
        let mut at = 0;
        for (later, press) in presses {
            for n in 0..10 {
                often.by(at + later * n / 10);
            }
            at += later;
            often.press(Pressed { at, press });
            once.press(Pressed { at, press });
            assert_eq!(often, once);
        }
    }
}

/// What was recorded last comes again where it was played.
#[test]
fn a_recording_comes_round_where_it_was_played() {
    let mut circles = Circles::new(20 * LONGEST);
    let mut press = |at, press| circles.press(Pressed { at, press });
    press(1_000, Press::New);
    press(1_000 + 96_010, Press::Finish);
    // In the middle of the third turn, for half a turn and a little less.
    press(1_000 + 240_000, Press::New);
    press(1_000 + 240_000 + 45_000, Press::Finish);
    let half = Cycle::nearest(96_010).samples() / 2;
    let tape = Heard::default();
    for n in (1_000 + 241_000..1_000 + 240_000 + half).step_by(997) {
        assert_eq!(circles.alone(Nth(1), n + half, &tape), tape.at(n), "at {n}");
    }
}

/// A recording that is ended early plays at once, in the length that it is snapped to, and is silent from where it was ended.
#[test]
fn a_recording_that_ends_early_plays_at_once() {
    let mut circles = play(Start::Two);
    let turn = Cycle::nearest(2 * RATE).samples();
    for (at, press) in [(turn, Press::New), (turn + 60_000, Press::Finish)] {
        circles.press(Pressed { at, press });
    }
    let (new, tape) = (Nth(2), Heard::default());
    let Cell::Circle(Circle { made, .. }, _) = &circles.cells()[2] else {
        panic!("no circle");
    };
    assert_eq!(made.length, Length::TURN);
    assert_eq!(circles.alone(new, turn + 70_000, &tape), 0);
    for n in (1_000..59_000).step_by(997) {
        assert_eq!(circles.alone(new, 2 * turn + n, &tape), tape.at(turn + n));
    }
}

/// A recording that ends by itself ends at its sample and without a step, whatever blocks the sound is made in.
#[test]
fn a_full_recording_ends_in_the_middle_of_a_block() {
    let mut circles = play(Start::AlmostFull);
    circles.press(Pressed {
        at: RATE,
        press: Press::New,
    });
    let heard = heard(Start::AlmostFull);
    let (_, full) = circles.recorded().unwrap();
    let from = full - 70;
    let made = |block: usize| {
        let mut player = Player::new(circles.clone());
        let mut out = vec![0; 1_152];
        for (at, out) in (from..).step_by(block).zip(out.chunks_mut(block)) {
            player.block(at, &heard, out);
        }
        out
    };
    let out = made(128);
    assert_eq!(out, made(1));
    assert_eq!(out[70], circles.sample(full, &heard));
    circles.by(full);
    assert_eq!(out[1_151], circles.sample(from + 1_151, &heard));
}

/// A cleared circle can come back until its tape is needed, and then all that were cleared give theirs.
#[test]
fn what_is_cleared_makes_room() {
    let mut circles = play(Start::AlmostFull);
    let mut at = 0;
    let mut press = |circles: &mut Circles, press| {
        at += RATE;
        circles.press(Pressed { at, press });
    };
    while circles.longest().is_some() {
        press(&mut circles, Press::New);
        circles.by(circles.recorded().unwrap().1);
        press(&mut circles, Press::Stop);
        press(&mut circles, Press::Play);
    }
    let clear = |nth| Press::One(Nth(nth), Deed::Clear);
    press(&mut circles, clear(1));
    let one = circles.longest();
    assert!(one.is_some());
    assert_eq!(circles.empty(), Nth(1));
    press(&mut circles, clear(0));
    assert_eq!(circles.empty(), Nth(0));
    assert!(circles.longest() > one);
    press(&mut circles, Press::New);
    assert!(matches!(circles.cells()[..2], [Cell::Free, Cell::Free]));
}

/// What is thrown away can be brought back.
#[test]
fn what_is_dropped_comes_back() {
    let mut done = play(Start::Two);
    let mut dropped = done.clone();
    let both = [
        (Press::New, Nth(2), Deed::Restore),
        (Press::One(Nth(0), Deed::Layer), Nth(0), Deed::PutBack),
    ];
    for (n, (begin, nth, back)) in (1..).zip(both) {
        let at = n * 5 * RATE;
        for (circles, end) in [(&mut done, Press::Finish), (&mut dropped, Press::Drop)] {
            circles.press(Pressed { at, press: begin });
            circles.press(Pressed {
                at: at + RATE,
                press: end,
            });
        }
        assert_ne!(done, dropped);
        let press = Press::One(nth, back);
        dropped.press(Pressed {
            at: at + 2 * RATE,
            press,
        });
        assert_eq!(done, dropped);
    }
}

#[test]
fn what_is_taken_away_comes_back_as_it_was() {
    let mut circles = Circles::new(20 * LONGEST);
    let first = Press::One(Nth(0), Deed::Layer);
    let presses = [Press::New, Press::Finish, first, Press::Finish, Press::Stop];
    for (press, at) in presses.into_iter().zip((0..).step_by(100_000)) {
        circles.press(Pressed { at, press });
    }
    for (away, back) in [(Deed::Undo, Deed::PutBack), (Deed::Clear, Deed::Restore)] {
        let was = circles.clone();
        for (deed, same) in [(away, false), (back, true)] {
            let press = Press::One(Nth(0), deed);
            circles.press(Pressed { at: 600_000, press });
            assert_eq!(circles == was, same, "{deed:?}");
        }
    }
}

#[test]
fn what_is_taken_back_before_it_began_was_not_recorded() {
    let mut circles = Circles::new(20 * LONGEST);
    for press in [Press::New, Press::Finish] {
        circles.press(Pressed { at: 0, press });
    }
    assert_eq!(circles.set, Set::Blank);
}

/// The samples of a turn of what the page starts with.
const TURN: Sample = 2 * RATE;

/// What the page plays from `from` to `to`, with each press at its sample.
fn sounds(
    player: &mut Player,
    presses: &[Pressed],
    from: Sample,
    to: Sample,
    heard: &Heard,
) -> Vec<i32> {
    let mut out = vec![0; usize::try_from(to - from).unwrap()];
    let mut at = from;
    let within = presses
        .iter()
        .filter(|pressed| (from..to).contains(&pressed.at));
    for (press, until) in within.map(|p| (Some(*p), p.at)).chain([(None, to)]) {
        let some = usize::try_from(at - from).unwrap()..usize::try_from(until - from).unwrap();
        for (at, block) in (at..).step_by(128).zip(out[some].chunks_mut(128)) {
            player.block(at, heard, block);
        }
        at = until;
        if let Some(pressed) = press {
            player.press(pressed, pressed.at);
        }
    }
    out
}

/// Presses on the two circles, each so many samples after a recording of two turns began.
fn some_switches() -> impl Strategy<Value = Vec<(Sample, Nth, Deed)>> {
    let deed = prop_oneof![
        Just(Deed::Switch),
        (1..=15_u8).prop_map(|tenths| Deed::Loudness(Loudness::new(tenths).unwrap())),
    ];
    vec((a_moment(), (0..2_u8).prop_map(Nth), deed), 0..8).prop_map(close)
}

/// A sample of a recording of two turns, and how soon after the press before it, where it is to be close to that one.
fn a_moment() -> impl Strategy<Value = (Sample, Option<Sample>)> {
    let soon = prop_oneof![
        Just(None),
        Just(Some(0)),
        (1..Sample::from(RAMP)).prop_map(Some),
    ];
    (1..2 * TURN, soon)
}

/// The presses, of which some come within the ramp of the one before.
fn close<P, D>(presses: Vec<((Sample, Option<Sample>), P, D)>) -> Vec<(Sample, P, D)> {
    let mut before = 0;
    presses
        .into_iter()
        .map(|((at, soon), of, does)| {
            before = soon.map_or(at, |soon| (before + soon).clamp(1, 2 * TURN - 1));
            (before, of, does)
        })
        .collect()
}

/// Both circles of [`Start::Two`] are recorded into a third one over two turns, with these presses, at `s`.
fn recorded(s: Sample, switches: &[(Sample, Nth, Deed)]) -> Vec<Pressed> {
    let mut presses = vec![(0, Press::New)];
    // Both are pressed, and so both go in.
    for nth in [0, 1] {
        let loudness = Loudness::AS_PLAYED.louder().unwrap();
        presses.push((0, Press::One(Nth(nth), Deed::Loudness(loudness))));
    }
    let mut switches = switches.to_vec();
    switches.sort_by_key(|(at, ..)| *at);
    presses.extend(
        switches
            .iter()
            .map(|&(at, nth, deed)| (at, Press::One(nth, deed))),
    );
    presses.push((2 * TURN, Press::Finish));
    presses
        .into_iter()
        .map(|(at, press)| Pressed { at: s + at, press })
        .collect()
}

fn after(presses: &[Pressed], start: Start) -> Circles {
    let mut circles = play(start);
    for pressed in presses {
        circles.press(*pressed);
    }
    circles
}

proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(24))]

    /// The circle that circles were pressed into is what was heard of them and of the hands, at each place of it, but for
    /// the samples of the seam.
    #[test]
    fn the_big_circle_is_what_was_heard(switches in some_switches()) {
        let (s, len) = (TURN, 2 * TURN);
        let heard = heard(Start::Two);
        let mut player = Player::new(play(Start::Two));
        let out = sounds(&mut player, &recorded(s, &switches), s, s + 3 * len, &heard);
        let len = usize::try_from(len).unwrap();
        for p in usize::from(RAMP)..len {
            let was = out[p].wrapping_add(heard.at(s + Sample::try_from(p).unwrap()));
            assert_eq!(out[len + p], was, "at {p}");
            assert_eq!(out[2 * len + p], was, "a turn later at {p}");
        }
    }

    /// What is done to a small circle afterwards does not reach into the big one.
    #[test]
    fn a_press_on_a_small_circle_leaves_the_big_one(
        switches in some_switches(),
        presses in vec(((0..2_u8).prop_map(Nth), a_deed()), 1..8),
    ) {
        let mut circles = after(&recorded(TURN, &switches), Start::Two);
        let (big, heard, at) = (Nth(2), heard(Start::Two), 10 * TURN);
        circles.by(at);
        let was: Vec<i32> = some(at).map(|n| circles.alone(big, n, &heard)).collect();
        for (nth, deed) in presses {
            circles.press(Pressed { at, press: Press::One(nth, deed) });
        }
        let is: Vec<i32> = some(at).map(|n| circles.alone(big, n, &heard)).collect();
        assert_eq!(was, is);
    }

    /// "Take out" gives the page its circles back as they were when they fell silent, and "Put in" the big one.
    #[test]
    fn taking_out_gives_the_circles_back(switches in some_switches()) {
        let mut circles = after(&recorded(TURN, &switches), Start::Two);
        let were: Vec<Cell> = circles.cells()[..2]
            .iter()
            .map(|cell| match cell {
                Cell::Circle(circle, Switch::On | Switch::Until(_)) => {
                    Cell::Circle(circle.clone(), Switch::On)
                }
                Cell::Circle(circle, Switch::Off) => Cell::Circle(circle.clone(), Switch::Off),
                Cell::Cleared(..) | Cell::Free => cell.clone(),
            })
            .collect();
        circles.by(10 * TURN);
        let has = circles.clone();
        let press = |circles: &mut Circles, deed| {
            circles.press(Pressed { at: 10 * TURN, press: Press::One(Nth(2), deed) });
        };
        press(&mut circles, Deed::Undo);
        assert_eq!(circles.cells()[..2], were[..]);
        press(&mut circles, Deed::PutBack);
        assert_eq!(circles, has);
    }

    /// Taps that are recorded again are what was heard while they were.
    #[test]
    fn taps_are_what_was_heard(
        taps in vec((a_moment(), 0..2_u8, Just(())), 0..8).prop_map(close),
    ) {
        let (len, big) = (2 * TURN, Nth(2));
        let heard = heard(Start::Two);
        let mut circles = after(&recorded(TURN, &[]), Start::Two);
        let s = 10 * TURN + 777;
        circles.by(s);
        let mut taps = taps;
        taps.sort_unstable();
        let tap = Pressed { at: s, press: Press::One(big, Deed::Tap) };
        let presses: Vec<Pressed> = std::iter::once(tap)
            .chain(taps.iter().map(|&(at, part, ())| Pressed { at: s + at, press: Press::Part(big, part) }))
            .collect();
        let mut player = Player::new(circles);
        let out = sounds(&mut player, &presses, s, s + 3 * len, &heard);
        let len = usize::try_from(len).unwrap();
        for p in 0..len {
            // The seam of the circle is where its place is 0, and what changes there is not compared.
            let place = (s + Sample::try_from(p).unwrap() - TURN).rem_euclid(2 * TURN);
            if place >= Sample::from(RAMP) && p >= usize::from(RAMP) {
                // The page changes the sum of the circle and the steps change each part of it. Each rounds what is still
                // on its way: at most one step for each change under way and each part.
                let under_way = taps.iter().filter(|&&(at, ..)| {
                    (0..Sample::from(RAMP)).contains(&(Sample::try_from(p).unwrap() - at))
                });
                let within = i32::try_from(2 * under_way.count()).unwrap();
                assert!((out[len + p] - out[p]).abs() <= within, "at {p}");
                assert_eq!(out[2 * len + p], out[len + p], "a turn later at {p}");
            }
        }
    }
}

/// A circle inside a circle inside a circle is where it was, however long it goes round.
#[test]
fn circles_inside_circles_stay_in_their_places() {
    let (mut circles, cycle) = of_each_length();
    let mut at = 100 * cycle.samples();
    let mut inner = Nth(1);
    for length in [
        3 * cycle.samples(),
        cycle.samples() / 2,
        2 * cycle.samples(),
    ] {
        let new = circles.empty();
        circles.press(Pressed {
            at,
            press: Press::New,
        });
        let loudness = Loudness::AS_PLAYED.softer().unwrap();
        circles.press(Pressed {
            at: at + 100,
            press: Press::One(inner, Deed::Loudness(loudness)),
        });
        circles.press(Pressed {
            at: at + length,
            press: Press::Finish,
        });
        inner = new;
        at += 10 * cycle.samples() + 12_345;
    }
    circles.by(at);
    let Cell::Circle(top, _) = &circles.cells()[usize::from(inner.0)] else {
        panic!("no circle");
    };
    let mut deep = 0;
    let mut made = Some(&top.made);
    while let Some((_, within)) = made.and_then(|made| made.inner()) {
        deep += 1;
        made = within.first().map(|inner| &inner.made);
    }
    assert_eq!(deep, 3);
    // As many turns as all lengths divide.
    let all = 6 * cycle.samples();
    let later = all * (10 * 60 * LONGEST / all + 1);
    let mut sounds = 0;
    for n in some(at) {
        let sample = circles.alone(inner, n, &Heard::default());
        assert_eq!(
            sample,
            circles.alone(inner, n + later, &Heard::default()),
            "at {n}"
        );
        sounds += i32::from(sample != 0);
    }
    assert!(sounds > 100, "it hardly sounds");
}

/// A circle that was pressed into another is not heard beside it: not after all was stopped before its fall, and not
/// because a third circle, which also has it, is cleared. What was done to it since is not lost by "Take out".
#[test]
fn a_small_circle_is_neither_heard_twice_nor_lost() {
    let mut circles = play(Start::Two);
    let mut press = |at, press| circles.press(Pressed { at, press });
    let record = |press: &mut dyn FnMut(Sample, Press), from: Sample| {
        press(from, Press::New);
        let louder = Loudness::AS_PLAYED.louder().unwrap();
        press(from, Press::One(Nth(0), Deed::Loudness(louder)));
        // Ended early, so that it begins to sound later.
        press(from + 3 * TURN / 2, Press::Finish);
    };
    record(&mut press, TURN);
    let stopped = 5 * TURN / 2 + 10;
    press(stopped, Press::Stop);
    press(stopped + 10, Press::Play);
    assert_eq!(circles.cells()[0], {
        let Cell::Circle(circle, _) = circles.cells()[0].clone() else {
            panic!("circle 1 is on the page");
        };
        Cell::Circle(circle, Switch::Off)
    });

    let mut press = |at, press| circles.press(Pressed { at, press });
    press(10 * TURN, Press::One(Nth(0), Deed::Switch));
    record(&mut press, 10 * TURN);
    let before_the_fall = 23 * TURN / 2 + 10;
    press(before_the_fall, Press::One(Nth(2), Deed::Clear));
    assert!(matches!(
        circles.cells()[0],
        Cell::Circle(_, Switch::Until(_))
    ));

    let mut press = |at, press| circles.press(Pressed { at, press });
    press(20 * TURN, Press::One(Nth(0), Deed::Clear));
    press(20 * TURN, Press::One(Nth(3), Deed::Undo));
    assert!(matches!(circles.cells()[0], Cell::Circle(..)));
}

/// What two circles hold is on the tape once, and nobody gets the number of a circle that is held.
#[test]
fn what_is_held_twice_takes_room_once() {
    let mut circles = play(Start::Two);
    let before = taken(circles.cells());
    for pressed in recorded(TURN, &[]) {
        circles.press(pressed);
    }
    let big = taken(circles.cells()) - before;
    assert!(big > 0 && big < before + 2 * TURN + 3 * PAGE);
    circles.by(10 * TURN);
    let mut press = |at, press| circles.press(Pressed { at, press });
    press(10 * TURN, Press::One(Nth(0), Deed::Clear));
    press(10 * TURN, Press::New);
    press(11 * TURN, Press::Finish);
    assert!(matches!(circles.cells()[0], Cell::Cleared(..)));
    assert_eq!(circles.cells().len(), 4);
}
