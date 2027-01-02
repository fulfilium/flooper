//! The two ways to the card lay the same tape, and the one through JACK opens, closes and opens again at a real server.

use std::env;
use std::process::{Child, Command};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};

use clocked::laws::allocations;
use clocked::{Runner, latest, queue};
use flooper::log::{Late, Log, Opened, Press, Pressed, Sample, Session, Wall};
use flooper::sound::{Ends, MIC, Order, Reading, Sound};
use flooper::stepped::{Sent, play};
use proptest::prelude::*;

use super::{Device, Microphone, Stands, jack, keep};
use crate::clocks::{Frame, RATE, STRUNG};
use crate::keyboards::Beat;
use crate::sides::Sides;

/// A first take, and a layer, on a card that is late.
fn decided() -> Vec<Pressed> {
    let began = Wall(0);
    let late = Late::clamped(768);
    let mut session = Session::open(Log::default(), Opened { rate: RATE, began }, late);
    [
        (1_000, Press::Record),
        (20_000, Press::Play),
        (41_000, Press::Overdub),
        (66_000, Press::Play),
    ]
    .map(|(at, press)| {
        session
            .press(Sample(at), press)
            .expect("it means something")
    })
    .to_vec()
}

/// The sides of a looper that follows `decided`.
fn sides(decided: &[Pressed]) -> Sides {
    let (mut sent, presses) = queue();
    let (mic_in, mic) = queue();
    let (_, told) = queue::<Frame, _, _, _>();
    let (shown, _) = latest::<_, Frame, _>(Reading::REST);
    let (beat, _) = latest::<_, Frame, _>(Beat::now(Sample(0), 0));
    let mut clock = Runner::new(Frame);
    for &pressed in decided {
        let sent = sent.push(clock.tick(), Order::Decided(pressed));
        assert!(sent.is_ok(), "the presses fit");
    }
    let ends = Ends {
        presses,
        mic,
        told,
        shown,
    };
    Sides::new(Sound::new(STRUNG, ends), mic_in, beat)
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|x| x.to_bits()).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// One log and one microphone give one loudspeaker and one tape: in the two callbacks of ALSA, wherever they cut and
    /// however far the microphone is ahead, in the one call of JACK, whatever its blocks, and in the looper's own
    /// driver. So it is after another driver that left some of the microphone in the queue. The one call allocates nothing.
    #[test]
    fn both_ways_lay_the_same_tape(
        heard in prop::collection::vec(-0.5_f32..0.5, 90_000),
        cuts in prop::collection::vec((1_usize..1_500, 1_usize..1_500), 1..8),
        blocks in prop::collection::vec(1_usize..9_000, 1..8),
        left in prop::collection::vec(-0.5_f32..0.5, 0..1_000),
    ) {
        let decided = decided();
        let sent: Vec<Sent> = decided.iter().map(|&pressed| Sent { arrives: 0, pressed }).collect();
        let (out, driver) = play(STRUNG, &heard, &[], &sent, &[128]);
        let end = Sample(heard.len() as u64);
        let looped = driver.sound.phase(end).looped().expect("there is a loop");
        let ideal = (bits(&out), bits(&driver.sound.samples(looped)));
        let laid = |sides: &Sides, out: &[f32]| {
            (bits(out), sides.sound(|sound| bits(&sound.samples(looped))))
        };

        let alsa = sides(&decided);
        alsa.hear(left.iter().copied());
        alsa.begin();
        let mut out = vec![0.0; heard.len()];
        let (mut ear, mut played) = (0, 0);
        for (hears, plays) in cuts.iter().cycle() {
            let to = (ear + hears).min(played + MIC).min(heard.len());
            alsa.hear(heard[ear..to].iter().copied());
            ear = to;
            let to = (played + plays).min(ear);
            alsa.play(&mut out[played..to]);
            played = to;
            if played == heard.len() {
                break;
            }
        }
        prop_assert!(laid(&alsa, &out) == ideal, "through ALSA");

        let one_call = sides(&decided);
        one_call.hear(left.iter().copied());
        one_call.begin();
        let mut out = vec![0.0; heard.len()];
        let mut from = 0;
        for block in blocks.iter().cycle() {
            let to = (from + block).min(heard.len());
            let ((), allocated) =
                allocations(|| one_call.both(&heard[from..to], &mut out[from..to]));
            prop_assert_eq!(allocated, 0);
            from = to;
            if from == heard.len() {
                break;
            }
        }
        prop_assert!(laid(&one_call, &out) == ideal, "through JACK");
    }
}

/// A server of this test's own, and its end.
struct Server(Child);

impl Server {
    /// Starts the command line that `FLOOPER_JACK_SERVER` has.
    fn start() -> Server {
        let line = env::var("FLOOPER_JACK_SERVER").expect("scripts/jack.sh runs this test");
        let mut words = line.split_whitespace();
        let program = words.next().expect("a command");
        Server(
            Command::new(program)
                .args(words)
                .spawn()
                .expect("the server starts"),
        )
    }

    fn die(mut self) {
        self.0.kill().expect("it runs");
        self.0.wait().expect("it ended");
    }
}

/// The looper plays at a server without a sound card, knows how late it is, outlives the server, and goes on with the next one.
#[test]
#[ignore = "needs a JACK server: scripts/jack.sh"]
fn a_server_goes_and_comes_back() {
    const SOON: Duration = Duration::from_secs(5);
    let sides = Arc::new(sides(&decided()));
    let server = Server::start();
    let begun = Instant::now();
    let device = loop {
        match jack::open(&sides) {
            Ok(ports) => break Device::Jack(ports),
            Err(refused) => assert!(begun.elapsed() < SOON, "{refused}"),
        }
        thread::sleep(Duration::from_millis(50));
    };
    let (tells, told) = channel();
    let (open, closed) = channel();
    let kept = Arc::clone(&sides);
    let keeper = thread::spawn(move || {
        keep(&kept, device, &closed, |stands| {
            tells.send(stands).expect("the test listens");
        });
    });
    let late =
        env::var("FLOOPER_JACK_LATE").expect("scripts/jack.sh says what the server will say");
    let late = Late::clamped(late.parse().expect("a number of samples"));
    let comes = |stands| while told.recv_timeout(SOON).expect("it comes") != stands {};

    comes(Stands::Open(Microphone::There(late)));
    thread::sleep(Duration::from_secs(2));
    let (blocks, missed) = (sides.deadlines.blocks(), sides.deadlines.missed());
    println!(
        "{late:?}; {blocks} blocks, {missed} missed their deadline, the longest took {:?}",
        sides.deadlines.worst()
    );
    assert!(blocks > 0);

    server.die();
    comes(Stands::Gone);
    let stood = sides.deadlines.blocks();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(sides.deadlines.blocks(), stood, "nothing steps the sound");

    let server = Server::start();
    comes(Stands::Open(Microphone::There(late)));
    thread::sleep(Duration::from_millis(300));
    assert!(sides.deadlines.blocks() > stood, "the same sound goes on");

    drop(open);
    keeper.join().expect("it ends with the program");
    server.die();
}
