//! The audio path allocates nothing; the fold of the log is the state the audio thread has; the loop the log names is
//! the loop the audio thread plays; the parts keep the framework's laws; and the panel's scene keeps the scene's.

use clocked::laws::{self, Counting, Recorded};
use std::num::NonZeroUsize;

use clocked::{Readout, Runner, Tick};
use scene::Time;

use crate::font::Pixels;
use crate::panel::{Look, PLACES, Sent, head, meter};
use crate::wire::{Wired, wired};
use flooper::clocks::{Capture, Card, Control, Frame, Stepped, Typing};
use flooper::log::{Audio, Decision, Phase, Press, Replica, Sample, State, TAPE};
use flooper::sound::{Meter, Reading, Seen, Trouble, slew};

#[global_allocator]
static COUNTING: Counting = Counting;

type Audio48 = Card<Stepped>;

const BLOCK: usize = 256;

/// The presses a session makes, by the block they land in: record two seconds, play, overdub for a loop and a half,
/// play, a gain, stop, and a recording left to fill the tape.
const SCRIPT: [(usize, Press); 10] = [
    (10, Press::Record),
    (390, Press::Stop),
    (400, Press::Play),
    (500, Press::Overdub),
    (900, Press::Play),
    (950, Press::Gain(0.5)),
    (1_000, Press::Stop),
    (1_010, Press::Record),
    (1_011, Press::Play),
    (1_020, Press::Record),
];

/// The session on the stepping driver, until the recording that fills the tape has: the microphone's tone crosses to
/// the sound card, the presses of the script cross from the window's panel, and the writer drains between blocks.
/// `each` sees the wiring after each block. Answers the allocations the audio and window sides made.
fn play(mut each: impl FnMut(&mut Wired<Audio48>)) -> usize {
    let mut wired = wired::<Audio48>();
    let (mut audio, mut control) = (Runner::new(Card::new()), Runner::new(Control));
    let (mut capture, mut frames, mut typing) = (
        Runner::new(Capture),
        Runner::new(Frame),
        Runner::new(Typing),
    );
    let mut out = [0.0; BLOCK];
    control.step(&mut wired.writer, ());
    let mut taken = 0;
    for block in 0..1_800 {
        for t in capture.block(BLOCK) {
            assert!(
                wired.mic.push(t, tone(t)).is_ok(),
                "the microphone's queue has room"
            );
        }
        let key = SCRIPT
            .iter()
            .find(|(at, _)| *at == block)
            .map(|&(_, press)| press);
        let (drawn, made) = laws::allocations(|| {
            let drawn = frames.step(
                &mut wired.panel,
                Look {
                    now: Time::from_nanos(block as u64 * 5_333_333),
                    key,
                    pointer: None,
                },
            );
            audio.run(&mut wired.sound, &[(); BLOCK], &mut out);
            drawn
        });
        assert_eq!(
            drawn.sent,
            if key.is_some() {
                Sent::Queued
            } else {
                Sent::Nothing
            }
        );
        taken += made;
        typing.step(&mut wired.typesetter, ());
        control.step(&mut wired.writer, ());
        each(&mut wired);
    }
    taken
}

fn tone(t: Tick<Capture>) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let seconds = t.n() as f32 / 48_000.0;
    (seconds * 440.0 * std::f32::consts::TAU).sin()
}

/// Ten seconds of presses, loops sealed and a full tape make no allocation on the audio and window sides.
#[test]
fn the_audio_path_allocates_nothing() {
    assert_eq!(play(|_| {}), 0);
}

/// After every block, the fold of the log is the state the audio thread has, and a loop at rest is the blob the log
/// names for it. The writer lags the audio thread by what is still in its queue, so the check follows its drain.
#[test]
fn the_fold_of_the_log_is_the_state_the_audio_thread_has() {
    let mut full = false;
    play(|wired| {
        let replica = Replica::fold(wired.writer.log());
        assert_eq!(replica.state, wired.sound.state());
        match (replica.state.phase, replica.audio) {
            (
                Phase::Stopped { len } | Phase::Playing { len, .. },
                Audio::Named { len: named, audio },
            ) => {
                assert_eq!(named, len);
                let blob = wired
                    .writer
                    .blobs()
                    .get(audio)
                    .expect("the log names a kept blob");
                assert_eq!(blob, &wired.sound.tape()[..len.get()]);
            }
            (Phase::Stopped { .. } | Phase::Playing { .. }, Audio::Unnamed) => {
                panic!("a loop at rest has a name")
            }
            (Phase::Empty | Phase::Recording { .. } | Phase::Overdubbing { .. }, _) => {}
        }
        full |= wired.writer.log().entries().iter().any(
            |entry| matches!(entry.decision, Decision::Length { len, .. } if len.get() == TAPE),
        );
    });
    assert!(full, "the tape filled and its loop was sealed");
}

/// The parts of the looper keep the laws the kit states for machines: composition, the delay, a pure reading, a reset.
#[test]
fn the_parts_keep_the_laws_of_composition() {
    type M = Meter<Audio48>;
    let mics: Vec<f32> = (0..20_000_u16)
        .map(|n| (f32::from(n) * 0.07).sin())
        .collect();
    laws::pipe_associates(M::new, M::new, M::new, &mics);
    let ramp = |x: f32, now: f32| (x * slew(now, 0.5), slew(now, 0.5));
    laws::delay_slides(ramp, |now| 0.5 * now, 1.0, &mics);
    laws::reading_is_pure(M::new, 3, &mics);
    let (before, after) = mics.split_at(12_000);
    laws::reset_is_fresh(M::new, M::reading, before, after);
    let (mut live, mut mint) = (M::new(), Runner::new(Audio48::new()));
    let tape: Vec<_> = mics
        .iter()
        .map(|&input| Recorded {
            input,
            output: mint.step(&mut live, input),
            observed: live.reading(),
        })
        .collect();
    laws::replay_is_exact(M::new, M::reading, &tape);
}

/// The panel's meter and play head sample the same at any increasing ticks of the audio clock, at 60 Hz, at 120 Hz, at
/// every tick and at uneven gaps; and its layers, typeset a frame behind, paint as a fresh typesetting would.
#[test]
fn the_panel_keeps_the_laws_of_its_scene() {
    let seens = |phase, level| Seen {
        at: Time::from_nanos(250_000_000),
        reading: Reading {
            state: State { phase, gain: 1.0 },
            level,
            at: Sample(12_000),
            trouble: Trouble::default(),
        },
    };
    let len = |n| NonZeroUsize::new(n).expect("a length");
    let seens = [
        seens(
            Phase::Playing {
                from: Sample(3_000),
                len: len(9_000),
            },
            0.8,
        ),
        seens(
            Phase::Recording {
                from: Sample(11_000),
            },
            1.3,
        ),
        seens(
            Phase::Overdubbing {
                from: Sample(0),
                len: len(48_000),
            },
            0.0,
        ),
        seens(Phase::Stopped { len: len(9_000) }, 0.5),
    ];
    let gaps = [
        vec![1; 30_000],
        vec![800; 120],
        vec![400; 240],
        (0..400).map(|n| 1 + n * 7_919 % 1_200).collect(),
    ];
    for seen in seens {
        for gaps in &gaps {
            scene::laws::sampling_commutes(
                || Runner::new(Audio48::new()),
                || meter(seen),
                || head(seen),
                |level, head| (level * 2.0, head),
                gaps,
            );
        }
    }

    // The panel's own memo with a typesetter that keeps up; then a small one, with fewer slots than the panel's labels
    // and a queue shorter than a frame's asks, whose typesetter makes a layer every eighth frame.
    let mut scenes = Vec::new();
    play(|wired| scenes.push(wired.panel.scene().clone()));
    let runners = || (Runner::new(Typing), Runner::new(Frame));
    let (typing, frames) = runners();
    scene::laws::painting_is_fresh::<_, _, _, _, 8, 16, PLACES>(
        typing,
        frames,
        || Pixels,
        &scenes,
        |_| 1,
    );
    let (typing, frames) = runners();
    let slow = |n| usize::from(n % 8 == 7);
    scene::laws::painting_is_fresh::<_, _, _, _, 2, 7, PLACES>(
        typing,
        frames,
        || Pixels,
        &scenes,
        slow,
    );
}
