//! The laws of the looper. The microphone is noise that never repeats, so a sample says when it was heard.

use std::num::NonZeroU32;

use clocked::laws::{self, Counting};
use clocked::wiring::{Inside, Wire};
use clocked::{Circuit, Crosses, Delay, Readout, Wiring};
use mpe::Parser;
use proptest::prelude::*;
use scene::Time;
use strings::Rate as Strung;

use crate::clicks::Found;
use crate::heard::{Frame, Heard, Said};
use crate::keyboard::{Line, Told, What};
use crate::leak::Room;
use crate::log::{
    Back, Both, Instrument, Last, Late, Log, Loop, Opened, Phase, Press, Pressed, Rate, SHORTEST,
    Sample, Session, Source, TAPE, Wall,
};
use crate::looped::Looped;
use crate::sound::{Clicked, Lateness, Lost, Meter, Order, Reading, position};
use crate::stepped::{Driver, Sent, Stepped, play};
use crate::tape::{PAST, RAMP, float, part, pieces, whole};

#[global_allocator]
static COUNTING: Counting = Counting;

const RATE: Rate = Rate(NonZeroU32::new(48_000).unwrap());
const STRUNG: Strung = Strung::new(48_000).unwrap();

/// The microphone's sample `n`: no two near each other are the same.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn mic(n: usize) -> f32 {
    let mixed = (n as u32)
        .wrapping_add(1)
        .wrapping_mul(0x9e37_79b1)
        .rotate_left(15);
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(0xc2b2_ae35);
    let mixed = mixed ^ (mixed >> 16);
    (mixed.wrapping_mul(0x85eb_ca77) >> 9) as f32 / 8_388_608.0 - 0.5
}

fn opened(rate: Rate) -> Opened {
    Opened {
        rate,
        began: Wall(0),
    }
}

/// What is pressed `gap` samples after the press before, by a person who plays this, and how much later it is told of.
#[derive(Clone, Copy, Debug)]
struct Tap {
    gap: usize,
    press: Press,
    plays: Instrument,
    delay: usize,
}

fn taps(delays: impl Strategy<Value = usize>) -> impl Strategy<Value = Vec<Tap>> {
    let press = proptest::sample::select(Press::ALL.to_vec());
    let gap = prop_oneof![1 => 0_usize..3, 4 => 1_usize..12_000];
    let plays = prop_oneof![Just(Instrument::Microphone), Just(Instrument::Strings)];
    let tap = (gap, press, plays, delays).prop_map(|(gap, press, plays, delay)| Tap {
        gap,
        press,
        plays,
        delay,
    });
    proptest::collection::vec(tap, 1..14)
}

/// The decisions a session makes of `taps` on a device that is late by `late`, each arriving after its delay and in
/// order.
fn decided(taps: &[Tap], late: Late) -> Vec<Sent> {
    session(taps, late).1
}

/// And the session.
fn session(taps: &[Tap], late: Late) -> (Session, Vec<Sent>) {
    told(&made(taps), late)
}

/// Each of `taps` with the sample at which it is made.
fn made(taps: &[Tap]) -> Vec<(usize, Tap)> {
    let made = |at: &mut usize, &tap: &Tap| {
        *at += tap.gap;
        Some((*at, tap))
    };
    taps.iter().scan(0, made).collect()
}

/// The same, told of in an order in which some have changed places with their neighbours.
fn disordered(delays: impl Strategy<Value = usize>) -> impl Strategy<Value = Vec<(usize, Tap)>> {
    let swaps = proptest::collection::vec(1_usize..13, 0..4);
    (taps(delays), swaps).prop_map(|(taps, swaps)| {
        let mut taps = made(&taps);
        for n in swaps {
            if n < taps.len() {
                taps.swap(n - 1, n);
            }
        }
        taps
    })
}

/// The session that is told of `taps` in this order, and its decisions.
fn told(taps: &[(usize, Tap)], late: Late) -> (Session, Vec<Sent>) {
    let mut session = Session::open(Log::default(), opened(RATE), late);
    let (mut arrives, mut sent) = (0, Vec::new());
    for &(at, tap) in taps {
        session.choose(tap.plays);
        if let Some(pressed) = session.press(Sample(at as u64), tap.press) {
            // It stands at the decision before it when it was made sooner.
            let stands = usize::try_from(pressed.at.0).expect("a short run");
            arrives = arrives.max(stands + tap.delay);
            sent.push(Sent { arrives, pressed });
        }
    }
    (session, sent)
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

/// What each decision came too late for, by the meaning of the count. A layer that begins or ends at `at` changes the
/// samples from `at + late + 1` on. The end of the first turn also moves those from `at` on to the start of the loop, up
/// to the end of its fade. Of these, the decision lost those that [`PAST`] no longer had when it arrived, from the first
/// to the last.
fn lost(sent: &[Sent]) -> Vec<std::ops::Range<usize>> {
    let samples = |x: u64| usize::try_from(x).expect("a short run");
    let late = |source: Source| source.late().samples() as usize;
    let since = |phase: &mut Phase, &Sent { arrives, pressed }: &Sent| {
        let before = phase.by(pressed.at);
        *phase = before.press(pressed);
        let at = samples(pressed.at.0);
        let ended = match before {
            Phase::Recording { from, source } if phase.looped().is_some() => {
                let first = at.max(samples(from.0) + late(source) + 1);
                Some(first..at + late(source) + usize::from(RAMP))
            }
            Phase::Overdubbing { source, .. } if phase.looped().is_some() => {
                Some(at + late(source) + 1..usize::MAX)
            }
            _ => None,
        };
        let begun = match *phase {
            Phase::Recording { source, .. } | Phase::Overdubbing { source, .. } => {
                Some(at + late(source) + 1..usize::MAX)
            }
            _ => None,
        };
        let held = arrives.saturating_sub(PAST);
        let gone = [ended, begun].map(|range| range.map(|range| range.start..range.end.min(held)));
        let gone: Vec<_> = gone
            .into_iter()
            .flatten()
            .filter(|gone| !gone.is_empty())
            .collect();
        let first = gone.iter().map(|gone| gone.start).min();
        let last = gone.iter().map(|gone| gone.end).max();
        Some(first.zip(last).map_or(0..0, |(first, last)| first..last))
    };
    sent.iter().scan(Phase::REST, since).collect()
}

/// The first sample at which two outputs differ, but for those between a decision's own and its arrival, and in the fade after it.
fn differs(sent: &[Sent], late: &[f32], ideal: &[f32]) -> Option<usize> {
    let waits = |n: usize| {
        sent.iter()
            .any(|d| d.pressed.at.0 <= n as u64 && n < d.arrives + usize::from(RAMP))
    };
    (0..late.len()).find(|&n| late[n].to_bits() != ideal[n].to_bits() && !waits(n))
}

/// How late a device is.
fn lates() -> impl Strategy<Value = Late> {
    prop_oneof![Just(Late::NONE), (0..=Late::MOST).prop_map(Late::clamped)]
}

/// What a recording is made of, on any device.
fn sources() -> impl Strategy<Value = Source> {
    prop_oneof![Just(Source::Strings), lates().prop_map(Source::Microphone)]
}

/// The output and the driver when nobody plays the strings.
fn plays(mic: &[f32], sent: &[Sent], cuts: &[usize]) -> (Vec<f32>, Driver) {
    play(STRUNG, mic, &[], sent, cuts)
}

/// Two short notes, over and over.
fn tune(len: usize) -> Vec<(usize, Told)> {
    let line = Line::new(0).expect("a line");
    let says = |at, bytes: [u8; 3]| {
        let mut parser = Parser::default();
        let message = bytes.into_iter().find_map(|byte| parser.read(byte));
        (
            at,
            Told {
                line,
                what: What::Says(message.expect("a message")),
            },
        )
    };
    (100..len)
        .step_by(25_000)
        .flat_map(|at| {
            [
                (0, [0x91, 72, 100]),
                (3_001, [0x92, 79, 60]),
                (6_000, [0x81, 72, 64]),
                (9_000, [0x82, 79, 64]),
            ]
            .map(|(after, bytes)| says(at + after, bytes))
        })
        .collect()
}

/// The output and the driver when somebody plays the [`tune`].
fn tuned(mic: &[f32], sent: &[Sent], cuts: &[usize]) -> (Vec<f32>, Driver) {
    play(STRUNG, mic, &tune(mic.len()), sent, cuts)
}

/// The loop that is on the tape at the end, and its samples.
fn kept(driver: &Driver) -> Option<(Loop, Vec<u32>)> {
    let end = Sample(u64::MAX / 2);
    let looped = match driver.sound.phase(end) {
        Phase::Empty(Back::Cleared(looped)) => looped,
        phase => phase.looped()?,
    };
    Some((looped, bits(&driver.sound.samples(looped))))
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|x| x.to_bits()).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// A block may be cut anywhere: the same microphone and the same decisions give the same samples.
    #[test]
    fn the_cut_does_not_reach_the_output(
        taps in taps(0_usize..3_000),
        late in lates(),
        cuts in proptest::collection::vec(1_usize..700, 1..9),
    ) {
        let sent = decided(&taps, late);
        let mic: Vec<f32> = (0..60_000).map(mic).collect();
        let (whole, _) = tuned(&mic, &sent, &[128]);
        let (cut, _) = tuned(&mic, &sent, &cuts);
        prop_assert!(bits(&whole) == bits(&cut));
    }

    /// When a decision arrives does not matter up to [`PAST`]: the tapes are the same, and the outputs differ only
    /// between a decision's sample and its arrival, and in the fade after it. This holds for what the session decided, also when it
    /// was told of two presses in the wrong order.
    #[test]
    fn a_late_decision_leaves_the_same_tape(taps in disordered(0..=PAST), late in lates()) {
        let (session, sent) = told(&taps, late);
        let mic: Vec<f32> = (0..150_000 + PAST).map(mic).collect();
        let (late, mut after) = tuned(&mic, &sent, &[128]);
        let (ideal, told) = tuned(&mic, &at_once(&sent), &[128]);
        prop_assert_eq!(after.reading().lost.forgotten, 0);
        let most = sent.iter().map(|sent| (sent.arrives as u64).saturating_sub(sent.pressed.at.0)).max();
        prop_assert_eq!(after.reading().late.most, most.unwrap_or(0));
        prop_assert!(after.reading().late.most <= after.reading().late.limit);
        prop_assert_eq!(after.sound.phase(Sample(0)), session.phase(Sample(0)));
        prop_assert_eq!(after.sound.phase(Sample(0)), told.sound.phase(Sample(0)));
        prop_assert!(kept(&after) == kept(&told));
        prop_assert_eq!(differs(&sent, &late, &ideal), None);
    }

    /// Further back than [`PAST`], late decisions change nothing but the samples that are counted as lost: where the
    /// microphone was silent in those, the tapes and the outputs are the same again. Each decision is counted for itself,
    /// so a sample that two came too late for is counted twice. The strings are left out, for nobody can silence some
    /// samples of them.
    #[test]
    fn decisions_that_are_too_late_change_only_what_is_counted(
        taps in disordered(prop_oneof![2 => 0..PAST, 1 => PAST - 2..PAST + 3, 1 => PAST..PAST + 6_000, 1 => 0..3 * PAST]),
        late in lates(),
    ) {
        let hears = |&(at, tap): &(usize, Tap)| (at, Tap { plays: Instrument::Microphone, ..tap });
        let (_, sent) = told(&taps.iter().map(hears).collect::<Vec<_>>(), late);
        let end = sent.last().map_or(0, |sent| sent.arrives) + 30_000;
        let gone = lost(&sent);
        let silent = |n: usize| gone.iter().any(|gone| gone.contains(&n));
        let mic: Vec<f32> = (0..end).map(|n| if silent(n) { 0.0 } else { mic(n) }).collect();
        let (late, mut after) = plays(&mic, &sent, &[128]);
        let (ideal, told) = plays(&mic, &at_once(&sent), &[128]);
        let counted: usize = gone.iter().map(ExactSizeIterator::len).sum();
        prop_assert_eq!(after.reading().lost.forgotten, counted as u64);
        prop_assert_eq!(after.sound.phase(Sample(0)), told.sound.phase(Sample(0)));
        prop_assert!(kept(&after) == kept(&told));
        prop_assert_eq!(differs(&sent, &late, &ideal), None);
    }

    /// One decision that is told of too late counts exactly what can differ. A microphone that hears one sample alone
    /// makes another loop than if the decision had been told in time when that sample is the first, the last or a middle
    /// one of the count, and the same loop when it is one beside the count. The decisions are each kind that changes the
    /// tape: a first turn that begins late, or ends late by "Play" or by "Overdub", and a layer that begins or ends late.
    #[test]
    fn a_decision_that_is_too_late_changes_exactly_what_is_counted(
        kind in 0_usize..5, late in lates(), delay in PAST + 1..PAST + 8_000,
    ) {
        use Press::{Overdub, Play, Record, Stop};
        // The presses, and which of them is late. A recording that it leaves going is ended long after.
        let (presses, too_late): (&[(usize, Press)], usize) = [
            (&[(1_000, Record), (100_000, Play)][..], 0),
            (&[(1_000, Record), (13_000, Play)][..], 1),
            (&[(1_000, Record), (13_000, Overdub), (100_000, Play)][..], 1),
            (&[(1_000, Record), (13_000, Play), (30_000, Overdub), (100_000, Play)][..], 2),
            (&[(1_000, Record), (13_000, Play), (30_000, Overdub), (37_000, Stop)][..], 3),
        ][kind];
        let mut arrives = 0;
        let sent: Vec<Sent> = presses.iter().enumerate().map(|(n, &(at, pressed))| {
            arrives = arrives.max(at + if n == too_late { delay } else { 0 });
            let source = Source::Microphone(late);
            Sent { arrives, pressed: Pressed { source, ..press(at, pressed).pressed } }
        }).collect();
        let gone = lost(&sent)[too_late].clone();
        let at = presses[too_late].0;
        // Also a press that lost nothing: its own sample, the last that is not the microphone's yet, and the last gone.
        let asked = if gone.is_empty() {
            vec![at, at + late.samples() as usize, at + delay - PAST - 1]
        } else {
            vec![gone.start - 1, gone.start, gone.start + gone.len() / 2, gone.end - 1, gone.end]
        };
        for heard in asked {
            let mic: Vec<f32> = (0..140_000).map(|n| if n == heard { 0.5 } else { 0.0 }).collect();
            let (_, mut after) = plays(&mic, &sent, &[128]);
            let (_, told) = plays(&mic, &at_once(&sent), &[128]);
            prop_assert_eq!(after.reading().lost.forgotten, gone.len() as u64);
            prop_assert_eq!(kept(&after) != kept(&told), gone.contains(&heard), "sample {} of {:?}", heard, gone.clone());
        }
    }

    /// What is recorded of the strings is what was heard of them: a layer of them is that of a microphone that hears them at once and
    /// nothing else, whatever the room and the device are. And they sound over the loop.
    #[test]
    fn what_was_heard_of_the_strings_is_in_the_loop(taps in taps(0..PAST), late in lates()) {
        let played = |plays, late| {
            let taps: Vec<Tap> = taps.iter().map(|&tap| Tap { plays, ..tap }).collect();
            decided(&taps, late)
        };
        let mic: Vec<f32> = (0..150_000 + PAST).map(mic).collect();
        let (heard, _) = tuned(&mic, &[], &[128]);
        prop_assert!(heard.iter().filter(|x| x.abs() > 0.01).count() > 1_000);
        let (out, strings) = tuned(&mic, &played(Instrument::Strings, late), &[128]);
        let (loops, ideal) = plays(&heard, &played(Instrument::Microphone, Late::NONE), &[128]);
        prop_assert!(kept(&strings).map(|(_, samples)| samples) == kept(&ideal).map(|(_, samples)| samples));
        let sum = loops.iter().zip(&heard).map(|(loops, heard)| loops + heard);
        prop_assert!(sum.eq(out));
    }

    /// The fold of the log is the state of the audio thread, after every block in which every decision has arrived.
    #[test]
    fn the_fold_of_the_log_is_the_state_of_the_audio_thread(taps in taps(0_usize..1)) {
        let mut session = Session::open(Log::default(), opened(RATE), Late::NONE);
        let mut driver = Driver::new(STRUNG, 0);
        let (mut at, mut due) = (0, 0);
        let mut taps = taps.iter().peekable();
        while taps.peek().is_some() {
            while let Some(tap) = taps.next_if(|tap| due + tap.gap <= at) {
                due += tap.gap;
                session.choose(tap.plays);
                session.press(Sample(due as u64), tap.press).into_iter().for_each(|pressed| driver.send(Order::Decided(pressed)).expect("room"));
            }
            driver.block(&[0.25; 128], &mut [0.0; 128]);
            let last = Sample(at as u64 + 127);
            prop_assert_eq!(Phase::of(&session.log().runs()).by(last), driver.sound.phase(last));
            prop_assert_eq!(session.phase(last), driver.sound.phase(last));
            at += 128;
        }
    }

    /// A session that is closed and opened has the loop and the samples that it had, and goes on from them. Its pieces are
    /// taken as soon as the tapes lie still, and nothing that is played after that is in them.
    #[test]
    fn a_session_opens_again_on_the_loop_it_had(mut taps in taps(0_usize..3_000), late in lates()) {
        taps.push(Tap { gap: 5_000, press: Press::Stop, plays: Instrument::Microphone, delay: 0 });
        let (session, sent) = session(&taps, late);
        let end = sent.last().map_or(0, |sent| sent.arrives + 1);
        let (_, mut first) = tuned(&(0..end).map(mic).collect::<Vec<_>>(), &sent, &[128]);
        prop_assert_eq!(first.sound.tape().begun(), session.begun());
        let log = Log::parse(&session.log().prints()).expect("what was printed parses");
        let left = first.sound.phase(Sample(end as u64)).reopened();
        prop_assert_eq!(Phase::of(&log.runs()).reopened(), left);
        let Phase::Stopped(looped) = left else { return Ok(()) };
        let played = |driver: &mut Driver, until: u64| while driver.reading().at.0 < until || !driver.whole() {
            driver.block(&[0.25; 128], &mut [0.0; 128]);
        };
        played(&mut first, 0);
        let mut again = Driver::new(STRUNG, 0);
        for n in pieces(looped.len) {
            again.sound.tape_mut().piece(n).copy_from_slice(first.sound.tape_mut().piece(n));
        }
        again.sound.reopen(looped);
        let source = Source::Microphone(late);
        let layered = Loop { last: Last::Layer, source, ..looped };
        let both = [first, again].map(|mut driver| {
            played(&mut driver, 400_000);
            let was = bits(&driver.sound.samples(looped));
            for (at, press) in [(400_200, Press::Overdub), (410_000, Press::Stop)] {
                let at = Sample(at);
                driver.send(Order::Decided(Pressed { at, press, source })).expect("room");
            }
            played(&mut driver, 420_000);
            (was, bits(&driver.sound.samples(layered)))
        });
        prop_assert!(both[0] == both[1]);
    }

    /// Any press after a recording filled the tape, but one that records anew, says in the log that the loop was made.
    #[test]
    fn a_full_tape_is_a_loop_when_its_clock_is_gone(press in proptest::sample::select(Press::ALL[1..].to_vec()), after in 0_u64..100_000) {
        let mut session = Session::open(Log::default(), opened(RATE), Late::NONE);
        let _ = session.press(Sample(7), Press::Record);
        let _ = session.press(Sample(7 + TAPE as u64 + after), press);
        let looped = session.phase(Sample(u64::MAX / 2)).reopened();
        prop_assert_eq!(Phase::of(&session.log().runs()).reopened(), looped);
    }

    /// Nothing allocates in an audio block, on time or late.
    #[test]
    fn the_audio_thread_allocates_nothing(taps in taps(0..PAST), late in lates()) {
        let sent = decided(&taps, late);
        let mut driver = Driver::new(STRUNG, 0);
        driver.send(Order::Plays(Instrument::Strings)).expect("room");
        let (mut sent, tune) = (sent.iter().peekable(), tune(128_000));
        let mut tune = tune.iter().peekable();
        let mut taken = 0;
        for block in 0..1_000 {
            while let Some(due) = sent.next_if(|sent| sent.arrives <= block * 128) {
                driver.send(Order::Decided(due.pressed)).expect("room");
            }
            while let Some(&(_, told)) = tune.next_if(|(due, _)| *due <= block * 128) {
                driver.hear(told).expect("room");
            }
            taken += laws::allocations(|| driver.block(&[0.25; 128], &mut [0.0; 128])).1;
        }
        prop_assert_eq!(taken, 0);
    }

    /// What crosses a port arrives as it was, and bytes cut short are nothing.
    #[test]
    fn what_crosses_arrives_as_it_was(
        taps in taps(0_usize..1), late in lates(), microphone: f32, strings: f32, counts: [u64; 6], times: u32, heard: bool, leaks: bool,
    ) {
        fn cross<T: Crosses>(value: &T) -> (Option<T>, Option<T>) {
            let mut bytes = vec![0; T::LEN];
            value.depart(&mut bytes);
            (T::arrive(&bytes), T::arrive(&bytes[1..]))
        }
        for Sent { pressed, .. } in decided(&taps, late) {
            let order = Order::Decided(pressed);
            prop_assert_eq!(cross(&order), (Some(order), None));
        }
        for order in [Order::Click, Order::Plays(Instrument::Microphone), Order::Plays(Instrument::Strings)] {
            prop_assert_eq!(cross(&order), (Some(order), None));
        }
        let found = if heard { Found::Heard(late) } else { Found::Unheard };
        let clicked = Clicked { times, found };
        let room = if leaks { Room::Leaks } else { Room::Apart };
        let [at, last, most, limit, silent, forgotten] = counts;
        let level = Both { microphone, strings };
        let lateness = Lateness { last, most, limit };
        let reading = Reading { at: Sample(at), level, late: lateness, lost: Lost { silent, forgotten }, room, clicked };
        prop_assert_eq!(cross(&reading), (Some(reading), None));
    }

    /// A later moment never gets an earlier sample, whatever the driver says in between, a moment asked again gets the
    /// answer it got, and no answer is a sample that is not made yet.
    #[test]
    fn what_is_heard_never_goes_back(
        asks in proptest::collection::vec((0.0..0.9_f64, -0.1..1.9_f64, 0.0..0.9_f64, 0.0..0.06_f64), 1..60),
    ) {
        let mut made = Time::ZERO;
        let mut map = Heard::new(RATE);
        let mut answers: Vec<(Time<Frame>, Sample)> = Vec::new();
        for (moment, heard, said, more) in asks {
            made = made + more;
            let [moment, said] = [moment, said].map(|seconds| Time::ZERO + seconds);
            let sample = map.at(Said { heard: (said, Time::ZERO + heard), made }, moment);
            prop_assert!(sample <= RATE.sample(made));
            for &(other, was) in &answers {
                prop_assert!(if other < moment { was <= sample } else { sample <= was }, "{:?} {:?}", other, moment);
                prop_assert!(other != moment || was == sample);
            }
            answers.push((moment, sample));
        }
    }
}

/// A decision that arrives at once, on a device that is not late.
fn press(at: usize, press: Press) -> Sent {
    let at = Sample(at as u64);
    let source = Source::Microphone(Late::NONE);
    Sent {
        arrives: 0,
        pressed: Pressed { at, press, source },
    }
}

/// The loop comes round exactly: in the second turn and in the thousandth, each place gives the sample that was heard
/// there. Where the ends of the recording meet, the one fades into the other.
#[test]
fn the_length_of_a_loop_never_drifts() {
    let (from, len, ramp) = (1_000, 4_801, usize::from(RAMP));
    let mic: Vec<f32> = (0..from + 1_001 * len).map(mic).collect();
    let sent = [press(from, Press::Record), press(from + len, Press::Play)];
    let (out, _) = plays(&mic, &sent, &[128]);
    let mut turn = mic[from..from + len].to_vec();
    for (place, heard) in turn.iter_mut().enumerate().take(ramp) {
        let steps = u16::try_from(place).unwrap();
        let after = whole(mic[from + len + place]);
        *heard = float(part(whole(*heard), steps) + after - part(after, steps));
    }
    assert!(out[..from + len].iter().all(|&x| x == 0.0));
    assert!(out[from + len + ramp..from + 2 * len].eq(&turn[ramp..]));
    let turns = out[from + 2 * len..].chunks_exact(len);
    assert!({ turns }.all(|round| round == turn));
}

/// Two intervals that touch weigh as much as their union: a steady sound is steady over the seam of its loop, over a
/// layer that goes once round, and over two layers that meet, however late the device is.
#[test]
fn a_steady_sound_has_no_seam() {
    let steady = vec![0.5; 200_000];
    for late in [0, 1, 3_000, Late::MOST].map(Late::clamped) {
        let on_a_device = |sent: Sent| Sent {
            pressed: Pressed {
                source: Source::Microphone(late),
                ..sent.pressed
            },
            ..sent
        };
        let recorded = [press(500, Press::Record), press(10_500, Press::Play)];
        let once = [press(43_000, Press::Overdub), press(53_000, Press::Play)];
        let twice = [
            press(43_000, Press::Overdub),
            press(48_000, Press::Play),
            press(48_000, Press::Overdub),
            press(53_000, Press::Play),
        ];
        for (layers, level) in [(&[][..], 0.5_f32), (&once, 1.0), (&twice, 1.0)] {
            let sent: Vec<Sent> = recorded
                .iter()
                .chain(layers)
                .copied()
                .map(on_a_device)
                .collect();
            let (out, driver) = plays(&steady, &sent, &[128]);
            let (looped, samples) = kept(&driver).expect("a loop");
            assert_eq!(looped.len.get(), 10_000);
            assert!(samples.iter().all(|&x| x == level.to_bits()));
            assert!(
                out[150_000..]
                    .iter()
                    .all(|x| x.to_bits() == level.to_bits())
            );
        }
    }
}

/// What a person plays to the loop is kept at the place that they heard, on a device that is late.
#[test]
fn a_layer_lies_where_it_was_heard() {
    let late = 1_777;
    let mut out_of_the_speaker = vec![0.0; 80_000];
    out_of_the_speaker[1_000] = 1.0;
    // A click that is recorded, and one that the person plays when the loop's click is heard in its third turn.
    let mut mic = out_of_the_speaker;
    mic[1_000 + 2 * 20_000 + late] = 1.0;
    mic[1_000 + late] = mic[1_000];
    mic[1_000] = 0.0;
    let sent = [
        press(0, Press::Record),
        press(20_000, Press::Play),
        press(40_000, Press::Overdub),
    ]
    .map(|sent| Sent {
        pressed: Pressed {
            source: Source::Microphone(Late::clamped(1_777)),
            ..sent.pressed
        },
        ..sent
    });
    let (_, driver) = plays(&mic, &sent, &[128]);
    let (_, samples) = kept(&driver).expect("a loop");
    let sounds: Vec<_> = (0..).zip(&samples).filter(|&(_, &x)| x != 0).collect();
    assert_eq!(sounds, [(1_000, &2.0_f32.to_bits())]);
}

/// `phase` after `press` at `at`, on a device that is not late.
fn pressed(phase: Phase, at: Sample, press: Press) -> Phase {
    let source = Source::Microphone(Late::NONE);
    phase.press(Pressed { at, press, source })
}

/// The end of a recording or a layer that comes too soon is a slip: what was begun goes on.
#[test]
fn what_was_begun_is_not_ended_by_a_bounce() {
    let (soon, later) = (Sample(100 + SHORTEST - 1), Sample(100 + SHORTEST));
    let recording = pressed(Phase::REST, Sample(100), Press::Record);
    let playing = Phase::Playing {
        from: Sample(3),
        looped: Loop {
            len: Phase::FULL,
            last: Last::First,
            source: Source::Microphone(Late::NONE),
        },
    };
    for begun in [recording, pressed(playing, Sample(100), Press::Overdub)] {
        for end in [Press::Play, Press::Stop] {
            assert_eq!(pressed(begun, soon, end), begun);
            assert_ne!(pressed(begun, later, end), begun);
        }
    }
}

/// A cleared loop comes back as it was, until the next recording.
#[test]
fn a_cleared_loop_is_put_back() {
    let sent = [
        press(0, Press::Record),
        press(9_000, Press::Stop),
        press(12_000, Press::Clear),
        press(13_000, Press::PutBack),
    ];
    let mic: Vec<f32> = (0..20_000).map(mic).collect();
    let (_, before) = plays(&mic, &sent[..2], &[128]);
    let (_, after) = plays(&mic, &sent, &[128]);
    let end = Sample(20_000);
    assert_eq!(before.sound.phase(end), after.sound.phase(end));
    assert_eq!(kept(&before), kept(&after));
    let cleared = pressed(before.sound.phase(end), end, Press::Clear);
    let recording = pressed(cleared, end, Press::Record);
    assert_eq!(pressed(recording, end, Press::PutBack), recording);
    assert!(matches!(cleared, Phase::Empty(Back::Cleared(_))));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// A layer that is undone leaves the loop as if it had never been played, and put back it is as if it had never been
    /// undone; also when it is told of late, while its end still comes in, and to the layer that comes next.
    #[test]
    fn a_layer_that_is_undone_was_never_played(
        sources in [sources(), sources()],
        gaps in [0_usize..9_000, 4_800..30_000, 0..30_000, 0..3_000],
        delay in 0..PAST,
        next: bool,
    ) {
        let [begins, ends, undone, back] = gaps;
        let begins = 12_000 + begins;
        let ends = begins + ends;
        let undone = ends + undone;
        let back = undone + back;
        let first = |press| (press, sources[0]);
        let recorded = [(0, first(Press::Record)), (12_000, first(Press::Play))];
        let layer = [(begins, first(Press::Overdub)), (ends, first(Press::Play))];
        let undo = [(undone, first(Press::Undo))];
        let put_back = [(back, first(Press::PutBack))];
        let more = [(back, (Press::Overdub, sources[1])), (back + 7_000, (Press::Play, sources[1]))];
        let more = if next { &more[..] } else { &[] };
        let mic: Vec<f32> = (0..200_000).map(mic).collect();
        let undone = |presses: &[&[(usize, (Press, Source))]]| {
            let sent: Vec<Sent> = presses.concat().into_iter().map(|(at, (press, source))| Sent {
                arrives: at + delay,
                pressed: Pressed { at: Sample(at as u64), press, source },
            }).collect();
            let (out, driver) = tuned(&mic, &sent, &[128]);
            (bits(&out[150_000..]), kept(&driver).expect("a loop").1)
        };
        prop_assert!(undone(&[&recorded, &layer, &undo, more]) == undone(&[&recorded, more]));
        prop_assert!(undone(&[&recorded, &layer, &undo, &put_back, more]) == undone(&[&recorded, &layer, more]));
    }

    /// A layer that is moved lies as many samples further as the lateness is less, and the loop under it stays.
    #[test]
    fn a_layer_moves_by_what_the_lateness_changes(was in lates(), is in lates(), more: bool) {
        let len = 12_000;
        let on = |late, at, press| Sent { arrives: at, pressed: Pressed { at: Sample(at as u64), press, source: Source::Microphone(late) } };
        let mut sent = vec![on(was, 0, Press::Record), on(was, len, Press::Play)];
        let mic: Vec<f32> = (0..200_000).map(mic).collect();
        let samples = |sent: &[Sent]| kept(&plays(&mic, sent, &[128]).1).expect("a loop").1;
        let difference = |all: Vec<u32>, under: &[u32]| all.iter().zip(under)
            .map(|(&all, &under)| whole(f32::from_bits(all)) - whole(f32::from_bits(under))).collect::<Vec<_>>();
        let under = samples(&sent);
        sent.extend([on(was, 20_000, Press::Overdub), on(was, 29_000, Press::Play)]);
        let mut stood = difference(samples(&sent), &under);
        sent.push(on(is, 100_000, Press::Move));
        if more {
            // A layer that is undone again: the moved one is in the loop now.
            sent.extend([(110_000, Press::Overdub), (117_000, Press::Play), (120_000, Press::Undo)]
                .map(|(at, press)| on(was, at, press)));
        }
        let moved = difference(samples(&sent), &under);
        stood.rotate_right((len * 2 + was.samples() as usize - is.samples() as usize) % len);
        prop_assert!(moved == stood);
    }
}

/// A layer of the microphone moves also when the person plays the strings by now, and a layer of the strings stays.
#[test]
fn a_move_is_about_the_microphone() {
    let late = Late::clamped(500);
    for (plays, moves) in [(Instrument::Microphone, true), (Instrument::Strings, false)] {
        let mut session = Session::open(Log::default(), opened(RATE), Late::NONE);
        let presses = [
            (0, Press::Record),
            (9_000, Press::Overdub),
            (18_000, Press::Play),
        ];
        session.choose(plays);
        for (at, press) in presses {
            session.press(Sample(at), press).expect("a decision");
        }
        session.choose(Instrument::Strings);
        session.set_late(late);
        assert_eq!(session.press(Sample(20_000), Press::Move).is_some(), moves);
        let looped = session.phase(Sample(20_000)).looped().expect("a loop");
        let source = if moves {
            Source::Microphone(late)
        } else {
            Source::Strings
        };
        assert_eq!(looped.source, source);
    }
}

/// What the microphone of a device gives, when it is late, quiet and in a noisy room.
fn room(late: usize, loud: f32, noise: f32, orders: &[(usize, Order)], len: usize) -> Reading {
    let mut driver = Driver::new(STRUNG, 0);
    let mut out = vec![0.0; len];
    let mut orders = orders.iter().peekable();
    for at in (0..len).step_by(128) {
        while let Some((_, order)) = orders.next_if(|(due, _)| *due <= at) {
            driver.send(*order).expect("room");
        }
        let heard = |n: usize| {
            let own = n.checked_sub(late).map_or(0.0, |n| out[n]);
            loud * own + noise * mic(n)
        };
        let mics: Vec<f32> = (at..at + 128).map(heard).collect();
        driver.block(&mics, &mut out[at..at + 128]);
    }
    driver.reading()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    /// With a microphone that hears what goes out, late by any number, the clicks find the number.
    #[test]
    fn the_clicks_find_how_late_a_device_is(late in 128_usize..24_000, loud in 0.02_f32..1.0) {
        let reading = room(late, loud, 0.02, &[(0, Order::Click)], 128 * 1_200);
        let found = Found::Heard(Late::clamped(u32::try_from(late).unwrap()));
        prop_assert_eq!(reading.clicked, Clicked { times: 1, found });
    }
}

/// In a room without them, the clicks are not heard.
#[test]
fn clicks_that_are_not_heard_find_nothing() {
    let reading = room(3_000, 0.0, 0.3, &[(0, Order::Click)], 128 * 1_200);
    let found = Found::Unheard;
    assert_eq!(reading.clicked, Clicked { times: 1, found });
}

/// A microphone that hears the loop leaks, and one that hears a person who plays beside it does not.
#[test]
fn a_loop_that_comes_back_in_is_noticed() {
    let orders = [(0, Press::Record), (24_000, Press::Play)]
        .map(|(at, pressed)| (at, Order::Decided(press(at, pressed).pressed)));
    // Half a coarse sample beside one, which is the hardest shift.
    let hears = |loud, noise| room(2_408, loud, noise, &orders, 128 * 1_900).room;
    assert_eq!(hears(0.9, 0.2), Room::Leaks);
    assert_eq!(hears(0.0, 0.2), Room::Apart);
}

/// A recording that was ended just before it filled the tape is that loop, also when the end is told of after the tape was full.
#[test]
fn an_end_that_is_told_of_after_the_tape_filled_is_in_time() {
    let sent = [
        press(5, Press::Record),
        Sent {
            arrives: TAPE + 20_000,
            ..press(TAPE - 10_000, Press::Play)
        },
    ];
    let mic: Vec<f32> = (0..TAPE + 40_000).map(mic).collect();
    let (_, mut late) = plays(&mic, &sent, &[128]);
    let (_, ideal) = plays(&mic, &at_once(&sent), &[128]);
    assert_eq!(late.reading().lost.forgotten, 0);
    assert_eq!(kept(&late), kept(&ideal));
}

/// A recording that fills the tape loops by itself, with no decision, on both sides.
#[test]
fn a_full_tape_plays() {
    let mut session = Session::open(Log::default(), opened(RATE), Late::NONE);
    let pressed = session.press(Sample(5), Press::Record).expect("a decision");
    let mic: Vec<f32> = (0..TAPE + 5_000).map(mic).collect();
    let sent = [Sent {
        arrives: 300,
        pressed,
    }];
    let (out, driver) = plays(&mic, &sent, &[128]);
    let end = Sample(TAPE as u64 + 5);
    assert!(matches!(
        session.phase(Sample(end.0 - 1)),
        Phase::Recording { .. }
    ));
    assert_eq!(session.phase(end), driver.sound.phase(end));
    let ramp = usize::from(RAMP);
    assert!(out[TAPE + 5 + ramp..].eq(&mic[5 + ramp..5_000]));
}

/// More than [`PAST`] late, the start of a recording is silence, never what was on the tape before, and it is counted.
#[test]
fn what_is_too_late_is_silent_and_counted() {
    let sent = |at: usize, pressed, delay: usize| Sent {
        arrives: at + delay,
        ..press(at, pressed)
    };
    let decisions = [
        sent(0, Press::Record, 0),
        sent(20_000, Press::Play, 0),
        sent(30_000, Press::Record, PAST + 500),
        sent(90_000, Press::Play, 0),
    ];
    let mic: Vec<f32> = (0..200_000).map(mic).collect();
    let (_, mut driver) = plays(&mic, &decisions, &[128]);
    let looped = driver
        .sound
        .phase(Sample(200_000))
        .looped()
        .expect("a loop");
    let tape = driver.sound.samples(looped);
    // What comes after its end fades into its first samples.
    assert!(tape[usize::from(RAMP)..500].iter().all(|&x| x == 0.0));
    assert!(tape[500..60_000].eq(&mic[30_500..90_000]));
    // The first sample of the fade has no weight, so nothing of it is missing.
    assert_eq!(driver.reading().lost.forgotten, 499);
}

/// A sample stands in its run: another clock starts at 0 again, at another rate, and opens on the loop that was left,
/// stopped.
#[test]
fn a_run_opens_on_the_loop_that_was_left() {
    let mut first = Session::open(Log::default(), opened(RATE), Late::NONE);
    first
        .press(Sample(100_000), Press::Record)
        .expect("a decision");
    first
        .press(Sample(140_000), Press::Play)
        .expect("a decision");
    let slower = Rate(NonZeroU32::new(44_100).unwrap());
    let Phase::Playing { looped, .. } = first.phase(Sample(150_000)) else {
        panic!("the loop plays");
    };
    let mut second = Session::open(first.into_log(), opened(slower), Late::NONE);
    assert_eq!(second.phase(Sample(0)), Phase::Stopped(looped));
    let played = second.press(Sample(7), Press::Play).expect("a decision");
    assert_eq!(
        second.phase(Sample(9)),
        Phase::Playing {
            from: Sample(7),
            looped
        }
    );
    let runs = second.log().runs();
    assert_eq!(
        runs.iter().map(|run| run.opened.rate).collect::<Vec<_>>(),
        [RATE, slower]
    );
    assert_eq!(runs[1].presses, [played]);
    assert_eq!(position(Sample(7), looped.len, Sample(7)), 0);
}

/// The meter keeps the laws that the kit states for circuits.
#[test]
fn the_meter_keeps_the_laws_of_machines() {
    type M = Meter<Stepped>;
    let mics: Vec<f32> = (0..20_000).map(mic).collect();
    laws::pipe_associates(M::new, M::new, M::new, &mics);
    laws::reading_is_pure(M::new, 3, &mics);
    let (before, after) = mics.split_at(12_000);
    laws::reset_is_fresh(M::new, M::reading, before, after);
}

/// How long after the last decision nothing of a recording's ends is still coming in.
const SETTLED: usize = Late::MOST as usize + RAMP as usize;

/// Taps of which every second list ends with a layer that goes on, so that what comes in is recorded.
fn taps_and_a_layer() -> impl Strategy<Value = Vec<Tap>> {
    let plays = prop_oneof![Just(Instrument::Microphone), Just(Instrument::Strings)];
    let layer = plays.prop_map(|plays| {
        [Press::Record, Press::Overdub].map(|press| Tap {
            gap: 9_000,
            press,
            plays,
            delay: 0,
        })
    });
    (taps(0_usize..3_000), proptest::option::of(layer)).prop_map(|(taps, layer)| {
        taps.into_iter()
            .chain(layer.into_iter().flatten())
            .collect()
    })
}

/// The parts of the sound, inside the piece that gives them the orders.
fn parts(driver: &Driver) -> Wiring {
    let Inside::Parts { parts, .. } = driver.sound.wiring().inside else {
        panic!("the root is made of parts");
    };
    let circuit = parts.into_iter().find(|part| part.name == "circuit");
    circuit.expect("the parts").wiring
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// The description of the root says the delay that is measured, wherever the loop is: for one sample of the microphone, for an
    /// order, and for the first sample that the strings give.
    #[test]
    fn the_wiring_of_the_sound_says_how_late_each_wire_is_heard(taps in taps_and_a_layer(), late in lates()) {
        let sent = decided(&taps, late);
        let at = sent.last().map_or(0, |sent| sent.arrives) + SETTLED;
        let mics: Vec<f32> = (0..at).map(mic).collect();
        let settled = || plays(&mics, &sent, &[128]).1;
        let (whole, wiring) = { let driver = settled(); (driver.sound.wiring(), parts(&driver)) };
        let delay = |name| wiring.delay(wiring.wire(name).expect("a part"));

        let described = delay("microphone");
        let len = match described {
            Delay::After(ticks) => usize::try_from(ticks).expect("a short time") + 1,
            Delay::Never => 200_000,
        };
        let after = |first: f32| {
            let mut driver = settled();
            let mics: Vec<f32> = [first].into_iter().chain((at + 1..at + len).map(mic)).collect();
            let mut out = vec![0.0; len];
            for (mics, out) in mics.chunks(1_000).zip(out.chunks_mut(1_000)) {
                driver.block(mics, out);
            }
            out
        };
        let (was, is) = (after(mic(at)), after(mic(at) + 0.5));
        let differs = (0..len).find(|&n| was[n].to_bits() != is[n].to_bits());
        let measured = differs.map_or(Delay::Never, |n| Delay::After(n as u64));
        prop_assert_eq!(measured, described);

        // An order is heard at the sample at which it is due.
        let next = |order: Option<Order>| {
            let mut driver = settled();
            if let Some(order) = order {
                driver.send(order).expect("room");
            }
            let mut out = [0.0];
            driver.block(&[0.0], &mut out);
            bits(&out)
        };
        prop_assert_eq!(whole.delay(whole.wire("queue").expect("a part")), Delay::After(0));
        prop_assert!(next(None) != next(Some(Order::Click)));

        // The meter of the strings hears the wire.
        let mut both = [settled(), settled()];
        let (_, struck) = tune(200)[0];
        both[1].hear(struck).expect("room");
        let heard = (0..1_000).find_map(|_| {
            let [was, is] = both.each_mut().map(|driver| {
                let mut out = [0.0];
                driver.block(&[0.0], &mut out);
                (bits(&out), driver.reading().level.strings.to_bits())
            });
            (was.1 != is.1).then_some(was.0 != is.0)
        });
        prop_assert_eq!(delay("strings"), Delay::After(0));
        prop_assert_eq!(heard, Some(true));
    }

    /// And that of the loop for each thing that it hears.
    #[test]
    fn the_loop_says_how_late_it_gives_what_it_hears(taps in taps_and_a_layer(), late in lates(), strings: bool) {
        let sent = decided(&taps, late);
        let at = sent.last().map_or(0, |sent| sent.arrives) + SETTLED;
        let orders: Vec<Order> = sent.iter().map(|sent| Order::Decided(sent.pressed)).collect();
        // All that are due act at one sample. One that comes early waits for its own.
        let acts = |sent: &Sent| sent.arrives.max(usize::try_from(sent.pressed.at.0).expect("a short run"));
        let mut input: Vec<(&[Order], f32, f32)> = (0..at + 200_000).map(|n| (&[][..], mic(n), mic(n + 7))).collect();
        let mut first = 0;
        for now in sent.chunk_by(|a, b| acts(a) == acts(b)) {
            input[acts(&now[0])].0 = &orders[first..first + now.len()];
            first += now.len();
        }
        let (none, microphone, string) = input[at];
        let (from, changed) = if strings { (2, (none, microphone, string + 0.5)) } else { (1, (none, microphone + 0.5, string)) };
        laws::delay_is_as_described(Looped::<Stepped>::default, &input, at, Wire::InputAt(from), changed);
    }
}
