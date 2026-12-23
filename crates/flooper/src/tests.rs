//! The laws of the looper. The microphone is noise that never repeats, so a sample says when it was heard.

use std::num::NonZeroU32;

use clocked::Readout;
use clocked::laws::{self, Counting};
use port::Crosses;
use proptest::prelude::*;

use crate::heard::{Heard, Said};
use crate::log::{Log, Opened, Phase, Press, Pressed, Rate, Sample, Session, TAPE, Wall};
use crate::sound::{Lost, Meter, PAST, Reading, position};
use crate::stepped::{Driver, Sent, Stepped, play};

#[global_allocator]
static COUNTING: Counting = Counting;

const RATE: Rate = Rate(NonZeroU32::new(48_000).unwrap());

/// The microphone's sample `n`: no two near each other are the same.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn mic(n: usize) -> f32 {
    let mixed = (n as u32)
        .wrapping_add(1)
        .wrapping_mul(0x9e37_79b1)
        .rotate_left(15);
    (mixed.wrapping_mul(0x85eb_ca77) >> 8) as f32 / 16_777_216.0 - 0.5
}

fn opened(rate: Rate) -> Opened {
    Opened {
        rate,
        began: Wall(0),
    }
}

/// What is pressed `gap` samples after the press before, and how much later it is told of.
#[derive(Clone, Copy, Debug)]
struct Tap {
    gap: usize,
    press: Press,
    delay: usize,
}

fn taps(delays: std::ops::Range<usize>) -> impl Strategy<Value = Vec<Tap>> {
    let press = proptest::sample::select(vec![
        Press::Record,
        Press::Stop,
        Press::Overdub,
        Press::Play,
    ]);
    let gap = prop_oneof![1 => 0_usize..3, 4 => 1_usize..9_000];
    let tap = (gap, press, delays).prop_map(|(gap, press, delay)| Tap { gap, press, delay });
    proptest::collection::vec(tap, 1..14)
}

/// The decisions a session makes of `taps`, each arriving after its delay and in order; and the session.
fn decided(taps: &[Tap]) -> (Vec<Sent>, Session) {
    let mut session = Session::open(Log::default(), opened(RATE));
    let (mut at, mut arrives, mut sent) = (0, 0, Vec::new());
    for tap in taps {
        at += tap.gap;
        arrives = arrives.max(at + tap.delay);
        if let Some(pressed) = session.press(Sample(at as u64), tap.press) {
            sent.push(Sent { arrives, pressed });
        }
    }
    (sent, session)
}

/// The same decisions, all known before the first sample.
fn at_once(sent: &[Sent]) -> Vec<Sent> {
    sent.iter()
        .map(|sent| Sent {
            arrives: 0,
            ..*sent
        })
        .collect()
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|x| x.to_bits()).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// A block may be cut anywhere: the same microphone and the same decisions give the same samples.
    #[test]
    fn the_cut_does_not_reach_the_output(
        taps in taps(0..3_000),
        cuts in proptest::collection::vec(1_usize..700, 1..9),
    ) {
        let (sent, _) = decided(&taps);
        let mic: Vec<f32> = (0..60_000).map(mic).collect();
        let (whole, _) = play(&mic, &sent, &[128]);
        let (cut, _) = play(&mic, &sent, &cuts);
        prop_assert_eq!(bits(&whole), bits(&cut));
    }

    /// When a decision arrives does not matter below [`PAST`]: the tapes are the same, and the outputs differ only
    /// between a decision's sample and its arrival.
    #[test]
    fn a_late_decision_leaves_the_same_tape(taps in taps(0..PAST)) {
        let (sent, _) = decided(&taps);
        let mic: Vec<f32> = (0..150_000 + PAST).map(mic).collect();
        let (late, after) = play(&mic, &sent, &[128]);
        let (ideal, told) = play(&mic, &at_once(&sent), &[128]);
        prop_assert_eq!(after.sound.phase(Sample(0)), told.sound.phase(Sample(0)));
        prop_assert_eq!(bits(after.sound.tape()), bits(told.sound.tape()));
        let waits = |n: usize| sent.iter().any(|d| d.pressed.at.0 <= n as u64 && n < d.arrives);
        for n in (0..mic.len()).filter(|&n| !waits(n)) {
            prop_assert_eq!(late[n].to_bits(), ideal[n].to_bits(), "sample {}", n);
        }
    }

    /// The fold of the log is the state of the audio thread, after every block in which every decision has arrived.
    #[test]
    fn the_fold_of_the_log_is_the_state_of_the_audio_thread(taps in taps(0..1)) {
        let mut session = Session::open(Log::default(), opened(RATE));
        let mut driver = Driver::new(|presses| presses);
        let (mut at, mut due) = (0, 0);
        let mut taps = taps.iter().peekable();
        while taps.peek().is_some() {
            while let Some(tap) = taps.next_if(|tap| due + tap.gap <= at) {
                due += tap.gap;
                session.press(Sample(due as u64), tap.press).into_iter().for_each(|pressed| driver.send(pressed));
            }
            driver.block(&[0.25; 128], &mut [0.0; 128]);
            let last = Sample(at as u64 + 127);
            prop_assert_eq!(Phase::of(&session.log().runs()).by(last), driver.sound.phase(last));
            prop_assert_eq!(session.phase(last), driver.sound.phase(last));
            at += 128;
        }
    }

    /// Nothing allocates in an audio block, on time or late.
    #[test]
    fn the_audio_thread_allocates_nothing(taps in taps(0..PAST)) {
        let (sent, _) = decided(&taps);
        let mut driver = Driver::new(|presses| presses);
        let mut sent = sent.iter().peekable();
        let mut taken = 0;
        for block in 0..1_000 {
            while let Some(due) = sent.next_if(|sent| sent.arrives <= block * 128) {
                driver.send(due.pressed);
            }
            taken += laws::allocations(|| driver.block(&[0.25; 128], &mut [0.0; 128])).1;
        }
        prop_assert_eq!(taken, 0);
    }

    /// What crosses a port arrives as it was, and bytes cut short are nothing.
    #[test]
    fn what_crosses_arrives_as_it_was(taps in taps(0..1), level: f32, counts: [u64; 4]) {
        fn cross<T: Crosses>(value: &T) -> (Option<T>, Option<T>) {
            let mut bytes = vec![0; T::LEN];
            value.depart(&mut bytes);
            (T::arrive(&bytes), T::arrive(&bytes[1..]))
        }
        for Sent { pressed, .. } in decided(&taps).0 {
            prop_assert_eq!(cross(&pressed), (Some(pressed), None));
        }
        let [at, late, silent, forgotten] = counts;
        let reading = Reading { at: Sample(at), level, late, lost: Lost { silent, forgotten } };
        prop_assert_eq!(cross(&reading), (Some(reading), None));
    }

    /// A later moment never gets an earlier sample, whatever the driver says in between, a moment asked again gets the
    /// answer it got, and no answer is a sample that is not made yet.
    #[test]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn what_is_heard_never_goes_back(
        asks in proptest::collection::vec((0.0..900.0_f64, 0.0..90_000.0_f64, 0.0..900.0_f64, 0.0..3_000.0_f64), 1..60),
    ) {
        let mut made = 0.0;
        let mut map = Heard::new(RATE);
        let mut answers: Vec<(f64, Sample)> = Vec::new();
        for (moment, heard, said, more) in asks {
            made += more;
            let sample = map.at(Said { heard, moment: said, made }, moment);
            prop_assert!(sample <= Sample(made as u64));
            for &(other, was) in &answers {
                prop_assert!(if other < moment { was <= sample } else { sample <= was }, "{} {}", other, moment);
                prop_assert!(other.total_cmp(&moment).is_ne() || was == sample);
            }
            answers.push((moment, sample));
        }
    }
}

/// The loop comes round exactly: in the first turn and in the thousandth, each place gives the sample that was heard
/// there.
#[test]
fn the_length_of_a_loop_never_drifts() {
    let (from, len) = (1_000, 4_801);
    let press = |at: usize, press| Sent {
        arrives: 0,
        pressed: Pressed {
            at: Sample(at as u64),
            press,
        },
    };
    let mic: Vec<f32> = (0..from + 1_001 * len).map(mic).collect();
    let sent = [press(from, Press::Record), press(from + len, Press::Play)];
    let (out, _) = play(&mic, &sent, &[128]);
    let turn = &mic[from..from + len];
    assert!(out[..from + len].iter().all(|&x| x == 0.0));
    assert!(
        out[from + len..]
            .chunks_exact(len)
            .all(|round| round == turn)
    );
}

/// A recording that fills the tape loops by itself, with no decision, on both sides.
#[test]
fn a_full_tape_plays() {
    let mut session = Session::open(Log::default(), opened(RATE));
    let pressed = session.press(Sample(5), Press::Record).expect("a decision");
    let mic: Vec<f32> = (0..TAPE + 5_000).map(mic).collect();
    let sent = [Sent {
        arrives: 300,
        pressed,
    }];
    let (out, driver) = play(&mic, &sent, &[128]);
    let end = Sample(TAPE as u64 + 5);
    assert!(matches!(
        session.phase(Sample(end.0 - 1)),
        Phase::Recording { .. }
    ));
    assert_eq!(session.phase(end), driver.sound.phase(end));
    assert_eq!(out[TAPE + 5..], mic[5..5_000]);
}

/// More than [`PAST`] late, the start of a recording is silence, never what was on the tape before, and it is counted.
#[test]
fn what_is_too_late_is_silent_and_counted() {
    let sent = |at: usize, press, delay: usize| Sent {
        arrives: at + delay,
        pressed: Pressed {
            at: Sample(at as u64),
            press,
        },
    };
    let decisions = [
        sent(0, Press::Record, 0),
        sent(20_000, Press::Play, 0),
        sent(30_000, Press::Record, PAST + 500),
        sent(90_000, Press::Play, 0),
    ];
    let mic: Vec<f32> = (0..200_000).map(mic).collect();
    let (_, mut driver) = play(&mic, &decisions, &[128]);
    let tape = driver.sound.tape();
    assert!(tape[..500].iter().all(|&x| x == 0.0));
    assert_eq!(tape[500..60_000], mic[30_500..90_000]);
    assert_eq!(driver.reading().lost.forgotten, 500);
}

/// A sample stands in its run: another clock starts at 0 again, at another rate, and opens on the loop that was left,
/// stopped.
#[test]
fn a_run_opens_on_the_loop_that_was_left() {
    let mut first = Session::open(Log::default(), opened(RATE));
    first
        .press(Sample(100_000), Press::Record)
        .expect("a decision");
    first
        .press(Sample(140_000), Press::Play)
        .expect("a decision");
    let slower = Rate(NonZeroU32::new(44_100).unwrap());
    let Phase::Playing { len, .. } = first.phase(Sample(150_000)) else {
        panic!("the loop plays");
    };
    let mut second = Session::open(first.into_log(), opened(slower));
    assert_eq!(second.phase(Sample(0)), Phase::Stopped { len });
    let played = second.press(Sample(7), Press::Play).expect("a decision");
    assert_eq!(
        second.phase(Sample(9)),
        Phase::Playing {
            from: Sample(7),
            len
        }
    );
    let runs = second.log().runs();
    assert_eq!(
        runs.iter().map(|run| run.opened.rate).collect::<Vec<_>>(),
        [RATE, slower]
    );
    assert_eq!(runs[1].presses, [played]);
    assert_eq!(position(Sample(7), len, Sample(7)), 0);
}

/// The meter keeps the laws that the kit states for machines.
#[test]
fn the_meter_keeps_the_laws_of_machines() {
    type M = Meter<Stepped>;
    let mics: Vec<f32> = (0..20_000).map(mic).collect();
    laws::pipe_associates(M::new, M::new, M::new, &mics);
    laws::reading_is_pure(M::new, 3, &mics);
    let (before, after) = mics.split_at(12_000);
    laws::reset_is_fresh(M::new, M::reading, before, after);
}
