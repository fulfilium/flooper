//! The laws of `docs/circles.md`, on what the page to try plays.

use std::num::NonZeroU32;

use flooper::tape::{RAMP, float};
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, prop_oneof, proptest};

use crate::band::Who;
use crate::length::{Cycle, LONGEST, Length};
use crate::player::Player;
use crate::set::{
    Cell, Circle, Circles, Clock, Deed, Last, Loudness, Nth, Press, Pressed, Set, Take, taken,
};
use crate::start::Start;
use crate::{RATE, Sample};

fn play(start: Start) -> Circles {
    let mut circles = start.circles_then();
    let press = Press::Play;
    circles.press(Pressed { at: 0, press });
    circles
}

/// Samples with odd steps between them, over more than the longest circle that [`Start`] makes.
fn some(from: Sample) -> impl Iterator<Item = Sample> {
    (0..800).map(move |n| from + n * 997)
}

fn cells(circles: &Circles) -> &[Cell] {
    match &circles.set {
        Set::Blank | Set::First { .. } => &[],
        Set::Together { cells, .. } => cells,
    }
}

fn nth(circles: &Circles) -> impl Iterator<Item = Nth> {
    (0..).map(Nth).take(cells(circles).len())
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
    for (cell, length) in cells(&circles)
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
        let mut heard = 0;
        for n in some(2 * all) {
            let sample = circles.alone(nth, n);
            assert_eq!(sample, circles.alone(nth, n + later), "{nth:?} at {n}");
            heard += i32::from(sample != 0);
        }
        assert!(heard > 100, "{nth:?} hardly sounds");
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
    for n in some(0) {
        assert_eq!(circles.sample(n), turned.sample(n));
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
        Just(Press::Keep),
        Just(Press::Stop),
        Just(Press::Play),
        Just(Press::Band(Who::Nobody)),
        Just(Press::Band(Who::Band)),
    ]
}

/// The circle that a press is about, or that the recording that it ends is on.
fn touches(circles: &Circles, press: Press) -> Option<Nth> {
    match press {
        Press::One(nth, _) => Some(nth),
        Press::New | Press::Finish | Press::Keep | Press::Stop => {
            circles.adding().map(|(nth, _)| nth)
        }
        Press::Play | Press::Band(_) => None,
    }
}

/// What a circle is made of, beside its switch and how far it was recorded, which "Stop" ends for all.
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
        let mut circles = play(Start::Five);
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
                let (was, is) = (&cells(&before)[usize::from(nth.0)], &cells(&circles)[usize::from(nth.0)]);
                // A new circle takes the place of a cleared one.
                let Cell::Circle(was) = was else { continue };
                let Cell::Circle(is) = is else { panic!("{press:?} cleared {nth:?}") };
                assert_eq!(made(was), made(is), "{press:?} changed {nth:?}");
                // A circle that is not full records what is played, and that is another thing with another band.
                let records = matches!(press, Press::Band(_)) && was.first.until > at;
                if goes(&before) && goes(&circles) && !records {
                    for n in some(at).take(40) {
                        assert_eq!(before.alone(nth, n), circles.alone(nth, n), "{press:?} changed {nth:?} at {n}");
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
            if let Set::Together { cycle, cells, .. } = &circles.set {
                assert!(taken(cells, *cycle) <= circles.room, "after {press:?} at {at}");
            }
        }
    }

    /// The audio thread is told of a press after its sample has sounded. A moment later it plays what the log says.
    #[test]
    fn a_late_press_is_heard_as_one_in_time(
        presses in vec((0..2 * RATE, 0..RATE / 5, a_press()), 1..12),
    ) {
        let mut player = Player::new(play(Start::Five));
        let mut circles = play(Start::Five);
        let mut out = [0.0; 128];
        let (mut at, mut now) = (0, 0);
        for (later, late, press) in presses {
            at += later;
            let pressed = Pressed { at, press };
            circles.press(pressed);
            now = now.max(at) + late;
            player.press(pressed, now);
            player.block(now, &mut out);
            now += 128;
        }
        now += Sample::from(RAMP);
        circles.by(now);
        player.block(now, &mut out);
        for (n, out) in (now..).zip(out) {
            let sample = float(circles.sample(n)).tanh();
            assert!(sample.to_bits() == out.to_bits(), "{sample} and {out} at {n}");
        }
    }

    /// However close together the presses come, the sound goes on from where it was.
    #[test]
    fn no_press_makes_a_step(presses in vec((0..4_i64, a_press()), 1..12)) {
        let mut player = Player::new(play(Start::Five));
        let (mut with, mut without) = ([0.0; 128], [0.0; 128]);
        let mut at = RATE;
        player.block(at, &mut with);
        for (blocks, press) in presses {
            for _ in 0..blocks {
                at += 128;
                player.block(at, &mut with);
            }
            at += 128;
            let mut other = player.clone();
            other.block(at, &mut without);
            player.press(Pressed { at, press }, at);
            player.press(Pressed { at, press: Press::Stop }, at);
            let mut told = player.clone();
            told.block(at, &mut with);
            assert!(with[0].to_bits() == without[0].to_bits(), "{press:?} at {at}");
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
    let band = circles.band.clone();
    let half = Cycle::nearest(96_010).samples() / 2;
    let heard = some(1_000 + 241_000).take(40);
    for n in heard.filter(|n| *n < 1_000 + 240_000 + half) {
        assert_eq!(circles.alone(Nth(1), n + half), band.sample(n), "at {n}");
    }
}

#[test]
fn the_last_turn_is_kept_when_all_of_it_was_played() {
    let mut circles = play(Start::Two);
    let turn = Cycle::nearest(2 * RATE).samples();
    assert_eq!(circles.kept(turn - 5_000), None, "it is not over");
    assert_eq!(circles.kept(turn - 4_000), Some(turn));
    assert_eq!(circles.kept(turn + turn / 2), Some(turn));
    let press = Press::Keep;
    circles.press(Pressed {
        at: turn + 20_000,
        press,
    });
    assert_eq!(circles.kept(turn + 30_000), None, "it is in a circle");
    assert_eq!(circles.kept(2 * turn), Some(2 * turn));
    // A recording that is finished late ends at its own end.
    let press = Press::New;
    circles.press(Pressed {
        at: 2 * turn,
        press,
    });
    let press = Press::Finish;
    circles.press(Pressed {
        at: 3 * turn + 9_000,
        press,
    });
    assert_eq!(circles.kept(4 * turn), Some(4 * turn));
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

#[test]
fn a_switch_acts_at_the_turn_and_a_second_press_takes_it_back() {
    let mut circles = play(Start::Two);
    let turn = Cycle::nearest(2 * RATE).samples();
    let when = |circles: &Circles, at| match &cells(circles)[0] {
        Cell::Circle(circle) => circle.switch.comes(at).map(|(_, at)| at),
        Cell::Cleared(_) => None,
    };
    let mut switch = |at| {
        let press = Press::One(Nth(0), Deed::Switch);
        circles.press(Pressed { at, press });
        when(&circles, at)
    };
    assert_eq!(switch(turn + 20_000), Some(2 * turn));
    assert_eq!(switch(turn + 30_000), None, "taken back");
    assert_eq!(switch(turn + 40_000), Some(2 * turn));
    // A little after the turn that it means.
    assert_eq!(switch(3 * turn + 4_000), None, "on at once");
    assert_eq!(switch(3 * turn + 5_000), Some(4 * turn));
}
