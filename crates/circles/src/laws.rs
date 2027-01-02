//! The laws of `docs/circles.md`, on what the page to try plays.

use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, prop_oneof, proptest};

use crate::band::Who;
use crate::length::{Cycle, LONGEST};
use crate::set::{Cell, Circles, Loudness, Nth, Press, Pressed, Set};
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

#[test]
fn ten_hours_later_each_circle_is_where_it_was() {
    let circles = play(Start::Thirty);
    // As many turns as all lengths divide.
    let all = 4 * Cycle::nearest(2 * RATE).samples();
    let later = all * (10 * 60 * LONGEST / all);
    let mut heard = 0;
    for nth in nth(&circles) {
        for n in some(all) {
            let sample = circles.alone(nth, n);
            assert_eq!(sample, circles.alone(nth, n + later), "{nth:?} at {n}");
            heard += i32::from(sample != 0);
        }
    }
    assert!(heard > 1_000, "almost nothing sounds");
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
        nth().prop_map(Press::Layer),
        nth().prop_map(Press::Switch),
        (nth(), loudness).prop_map(|(nth, loudness)| Press::Loudness(nth, loudness)),
        nth().prop_map(Press::Undo),
        nth().prop_map(Press::PutBack),
        nth().prop_map(Press::Clear),
        nth().prop_map(Press::Restore),
        Just(Press::Keep),
        Just(Press::Stop),
        Just(Press::Play),
        Just(Press::Band(Who::Nobody)),
        Just(Press::Band(Who::Band)),
    ]
}

/// The circle that a press is about, or that the recording that it ends is on.
fn touches(circles: &Circles, press: Press) -> Option<Nth> {
    let adding = circles.adding().map(|(nth, _)| nth);
    match press {
        Press::Layer(nth)
        | Press::Switch(nth)
        | Press::Loudness(nth, _)
        | Press::Undo(nth)
        | Press::PutBack(nth)
        | Press::Clear(nth)
        | Press::Restore(nth) => Some(nth),
        Press::New | Press::Finish | Press::Keep | Press::Band(_) => adding,
        Press::Stop | Press::Play => None,
    }
}

proptest! {
    /// Adding, switching, undoing or clearing one circle leaves every other as it was, in what it is made of and in what
    /// was heard of it. All stop and play together, and a first circle begins anew.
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
            let all = matches!(press, Press::Stop | Press::Play | Press::New);
            let touched = touches(&before, press);
            for nth in nth(&before).filter(|nth| !all && Some(*nth) != touched) {
                let (was, is) = (&cells(&before)[usize::from(nth.0)], &cells(&circles)[usize::from(nth.0)]);
                // A new circle takes the place of a cleared one.
                if let Cell::Circle(_) = was {
                    assert_eq!(was, is, "{press:?} changed {nth:?}");
                    for n in some(at).take(40) {
                        assert_eq!(before.alone(nth, n), circles.alone(nth, n), "{press:?} changed {nth:?} at {n}");
                    }
                }
            }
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
fn a_switch_acts_at_the_turn_and_a_second_press_takes_it_back() {
    let mut circles = play(Start::Two);
    let turn = Cycle::nearest(2 * RATE).samples();
    let when = |circles: &Circles, at| match &cells(circles)[0] {
        Cell::Circle(circle) => circle.switch.comes(at).map(|(_, at)| at),
        Cell::Cleared(_) => None,
    };
    let mut switch = |at| {
        let press = Press::Switch(Nth(0));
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
