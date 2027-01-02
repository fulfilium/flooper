//! The laws of `docs/circles.md`, on what the page to try plays.

use std::num::NonZeroU32;

use flooper::tape::RAMP;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, prop_oneof, proptest};

use crate::band::Band;
use crate::length::{Cycle, LONGEST, Length};
use crate::player::Player;
use crate::set::{
    Cell, Circle, Circles, Clock, Deed, Hands, Last, Loudness, Nth, Press, Pressed, Set, Take,
    taken,
};
use crate::start::Start;
use crate::tape::Played;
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
        assert!(matches!(cell, Cell::Circle(circle) if circle.length == length));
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
        Just(Press::Drop),
        Just(Press::Stop),
        Just(Press::Play),
    ]
}

/// The circle that a press is about, or that the recording that it ends is on.
fn touches(circles: &Circles, press: Press) -> Option<Nth> {
    match press {
        Press::One(nth, _) => Some(nth),
        Press::New | Press::Finish | Press::Drop | Press::Stop => match circles.hands() {
            Hands::Free => None,
            Hands::New { nth, .. } | Hands::Layer { nth, .. } => Some(nth),
        },
        Press::Play => None,
    }
}

/// What a circle is made of, beside its switch.
fn made(circle: &Circle) -> (Length, Sample, &[Take], Last, Loudness) {
    (
        circle.length,
        circle.first.since,
        &circle.under,
        circle.last,
        circle.loudness,
    )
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
            for nth in nth(&before).filter(|nth| Some(*nth) != touched) {
                let (was, is) = (&before.cells()[usize::from(nth.0)], &circles.cells()[usize::from(nth.0)]);
                // A new circle takes the place of a cleared one.
                let Cell::Circle(was) = was else { continue };
                let Cell::Circle(is) = is else { panic!("{press:?} cleared {nth:?}") };
                assert_eq!(made(was), made(is), "{press:?} changed {nth:?}");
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
        circles.by(now);
        player.block(now, &heard, &mut out);
        for (n, out) in (now..).zip(out) {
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
    let Cell::Circle(Circle { length, .. }) = &circles.cells()[2] else {
        panic!("no circle");
    };
    assert_eq!(*length, Length::TURN);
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
