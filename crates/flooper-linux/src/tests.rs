//! What the window decides reaches the sound card's side, and the panel's scene keeps the framework's laws.

use clocked::Runner;
use clocked::laws::Counting;
use flooper::log::{Press, Sample};
use scene::Time;

use crate::clocks::{Capture, Card, Frame, Typing};
use crate::font::Pixels;
use crate::panel::{Look, PLACES, Sent};
use crate::wire::{Wired, wired};

// The scene's laws count the allocations of a frame.
#[global_allocator]
static COUNTING: Counting = Counting;

const BLOCK: usize = 256;

/// The presses of a session, by the block they land in.
const SCRIPT: [(usize, Press); 7] = [
    (10, Press::Record),
    (390, Press::Stop),
    (400, Press::Play),
    (500, Press::Overdub),
    (900, Press::Play),
    (1_000, Press::Stop),
    (1_010, Press::Record),
];

/// A frame, then a block, a thousand times and more. The panel draws where the audio thread is, the block after each
/// press; and its scene, painted from layers that a typesetter made at any pace, is as if each frame typeset its own.
#[test]
fn the_panel_and_the_audio_thread_say_the_same() {
    let Wired {
        mut sound,
        mut panel,
        mut typesetter,
        mut mic,
    } = wired::<Card>();
    let (mut audio, mut capture) = (Runner::new(Card), Runner::new(Capture));
    let (mut frames, mut typing) = (Runner::new(Frame), Runner::new(Typing));
    let mut scenes = Vec::new();
    for block in 0..1_100 {
        for t in capture.block(BLOCK) {
            assert!(mic.push(t, 0.25).is_ok(), "the microphone's queue has room");
        }
        let key = SCRIPT.iter().find(|(at, _)| *at == block);
        let look = Look {
            now: Time::from_nanos(block as u64 * 5_333_333),
            key: key.map(|&(_, press)| press),
            pointer: None,
        };
        let sent = frames.step(&mut panel, look);
        assert_eq!(matches!(sent, Sent::Queued(_)), key.is_some());
        audio.run(&mut sound, &[(); BLOCK], &mut [0.0; BLOCK]);
        typing.step(&mut typesetter, ());
        let last = Sample((block as u64 + 1) * BLOCK as u64 - 1);
        assert_eq!(panel.phase(last), sound.phase(last));
        scenes.push(panel.scene().clone());
    }

    // The panel's own memo with a typesetter that keeps up; then a small one, with fewer slots than the panel's labels
    // and a queue shorter than a frame's asks, whose typesetter makes a layer every eighth frame.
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
