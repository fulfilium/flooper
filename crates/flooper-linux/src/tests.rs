//! What the window decides reaches the sound card's side, its frame allocates nothing, its scene keeps the framework's laws,
//! and its pictures, which need no display.

use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::Instant;
use std::{env, fs};

use alsa::seq::Addr;
use clocked::laws::{Counting, allocations};
use clocked::{Queue, Runner, Write};
use components::look::{PLAIN, tokens_css};
use flooper::face::Spot;
use flooper::keyboard::{Keyboards, Plugged};
use flooper::log::{Instrument, Late, Sample};
use flooper::sound::{MIC, Sound};
use scene::{Item, Point, Scene, Time, Typeset};

use crate::canvas::Screen;
use crate::clocks::{Capture, Card, Frame, Hands, Typing};
use crate::device::{Microphone, Stands};
use crate::keyboards::{Ends, Midi};
use crate::panel::{Given, PLACES, Panel, SLOTS, Sent, Target, Touch};
use crate::paper::{Colours, Light, Paper, SIZE};
use crate::still::{ASKS, Part, Still, Typesetter, Typst};
use crate::wire::{Wired, wired};

// The laws count the allocations of a frame.
#[global_allocator]
static COUNTING: Counting = Counting;

const BLOCK: usize = 256;

/// Strokes, five to a second and some louder than others, each falling to nothing.
#[allow(clippy::cast_precision_loss)]
fn struck(n: u64) -> f32 {
    let (stroke, since) = (n / 9_600, (n % 9_600) as f32 / 9_600.0);
    let loud = [0.8, 0.2, 0.45, 0.12, 0.6][(stroke % 5) as usize];
    let side = if n.is_multiple_of(2) { 0.5 } else { -0.5 };
    side * (loud * (1.0 - since).powi(3) + 0.01)
}

/// The program without a sound card and a display: a frame, then a block, and a typesetter that keeps up.
struct Played {
    sound: Sound<Card>,
    panel: Panel,
    typesetter: Typesetter,
    mic: Write<Capture, Queue<f32, MIC>>,
    hands: Ends,
    keyboards: Keyboards<Addr>,
    stands: Stands,
    midi: Midi,
    playing: Runner<Hands>,
    audio: Runner<Card>,
    capture: Runner<Capture>,
    frames: Runner<Frame>,
    typing: Runner<Typing>,
    blocks: u64,
    paper: Paper,
    missed: u32,
    pixels: Vec<u32>,
}

impl Played {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn new(paper: Paper) -> Played {
        let typst = Typst::of_desktop().expect("the desktop has a font");
        let Wired {
            sound,
            panel,
            typesetter,
            mic,
            hands,
            beat: _,
        } = wired(typst);
        let high = (SIZE.1 * paper.per_point()).round() as usize;
        Played {
            sound,
            panel,
            typesetter,
            mic,
            hands,
            keyboards: Keyboards::default(),
            stands: Stands::Open(Microphone::There(Late::NONE)),
            midi: Midi::of(&[]),
            playing: Runner::new(Hands),
            audio: Runner::new(Card),
            capture: Runner::new(Capture),
            frames: Runner::new(Frame),
            typing: Runner::new(Typing),
            blocks: 0,
            paper,
            missed: 0,
            pixels: vec![0; paper.wide as usize * high],
        }
    }

    /// A frame, painted. Answers what it did with the touch, and how often it allocated.
    fn frame(&mut self, touch: Option<Touch>) -> (Sent, usize) {
        let given = Given {
            now: Time::from_nanos(self.blocks * 5_333_333),
            touch,
            paper: self.paper,
            sound: self.stands,
            keyboards: self.midi,
            missed: self.missed,
        };
        let answer = allocations(|| {
            let sent = self.frames.step(&mut self.panel, given);
            let wide = self.paper.wide as usize;
            self.panel
                .paint(&mut Screen::new(&mut self.pixels, wide, self.paper));
            sent
        });
        for _ in 0..ASKS {
            self.typing.step(&mut self.typesetter, ());
        }
        answer
    }

    fn block(&mut self) {
        let from = self.blocks * BLOCK as u64;
        for (n, t) in (from..).zip(self.capture.block(BLOCK)) {
            assert!(
                self.mic.push(t, struck(n)).is_ok(),
                "the microphone's queue has room"
            );
        }
        self.audio
            .run(&mut self.sound, &[(); BLOCK], &mut [0.0; BLOCK]);
        self.blocks += 1;
    }

    /// Presses what stands at `target` with the pointer, and goes on for a number of blocks.
    fn press(&mut self, target: Target, blocks: usize) {
        let (x, y) = match target {
            DISC => (195.0, 215.0),
            CORNER => (50.0, 30.0),
            LAYER => (100.0, 440.0),
            STOP => (290.0, 440.0),
            Target::Choose(Instrument::Microphone) => (100.0, 500.0),
            Target::Choose(Instrument::Strings) => (290.0, 500.0),
        };
        let (sent, _) = self.frame(Some(Touch::Pointer(Point { x, y })));
        assert!(matches!(sent, Sent::Queued(_)), "{target:?} is pressed");
        self.pass(blocks);
    }

    /// Plugs a keyboard in that the system calls `name`.
    fn plug(&mut self, client: i32, name: &str) {
        let port = Addr { client, port: 0 };
        assert_eq!(self.keyboards.plug(port, name), Plugged::Plays);
        self.midi = Midi::of(&self.keyboards.names());
    }

    /// The keyboard `client` says `bytes`, and goes on for a number of blocks.
    fn say(&mut self, client: i32, bytes: &[u8], blocks: usize) {
        for told in self.keyboards.read(&Addr { client, port: 0 }, bytes) {
            self.hands.send(&mut self.playing, Instant::now(), told);
        }
        self.pass(blocks);
    }

    fn pass(&mut self, blocks: usize) {
        for _ in 0..blocks {
            self.block();
            self.frame(None);
        }
    }

    /// Writes what the last frame painted.
    fn picture(&self, path: &Path) {
        let file = fs::File::create(path).expect("the picture's directory is there");
        let wide = self.paper.wide;
        let high = u32::try_from(self.pixels.len()).expect("a small picture") / wide;
        let mut png = png::Encoder::new(BufWriter::new(file), wide, high);
        png.set_color(png::ColorType::Rgb);
        let bytes: Vec<u8> = self
            .pixels
            .iter()
            .flat_map(|pixel| pixel.to_be_bytes().into_iter().skip(1))
            .collect();
        png.write_header()
            .and_then(|mut png| png.write_image_data(&bytes))
            .expect("the picture is written");
    }
}

const DAY: Paper = Paper {
    light: Light::Day,
    wide: 390,
};

const DISC: Target = Target::Act(Spot::Disc);
const CORNER: Target = Target::Act(Spot::Corner);
const LAYER: Target = Target::Act(Spot::Layer);
const STOP: Target = Target::Act(Spot::Stop);
const MICROPHONE: Target = Target::Choose(Instrument::Microphone);
const STRINGS: Target = Target::Choose(Instrument::Strings);

/// What is pressed in a session, by the block it is pressed at.
const SCRIPT: [(usize, Target); 10] = [
    (10, DISC),
    (390, STOP),
    (395, STRINGS),
    (400, DISC),
    (500, DISC),
    (900, DISC),
    (950, MICROPHONE),
    (1_000, STOP),
    (1_010, CORNER),
    (1_020, DISC),
];

/// A layer that is what it was typeset from.
struct Plain;

impl Typeset for Plain {
    type Content = Still;
    type Layer = Still;
    fn typeset(&mut self, still: Still) -> Still {
        still
    }
}

/// A frame, then a block, a thousand times and more. The panel draws where the audio thread is, the block after each
/// press; no frame allocates but one that writes a press in the log; and its scene, painted from layers that a typesetter
/// made at any pace, is as if each frame typeset its own.
#[test]
fn the_panel_and_the_audio_thread_say_the_same() {
    let mut played = Played::new(DAY);
    let mut scenes: Vec<Scene<Target, Still>> = Vec::new();
    for block in 0..1_100 {
        let target = SCRIPT.iter().find(|(at, _)| *at == block);
        let (sent, allocated) = played.frame(target.map(|&(_, target)| Touch::Key(target)));
        assert_eq!(matches!(sent, Sent::Queued(_)), target.is_some());
        assert!(
            allocated == 0 || target.is_some(),
            "frame {block} allocates {allocated} times"
        );
        played.block();
        let last = Sample((block as u64 + 1) * BLOCK as u64 - 1);
        assert_eq!(played.panel.phase(last), played.sound.phase(last));
        scenes.push(played.panel.scene().clone());
    }

    // The panel's own memo with a typesetter that keeps up; then a small one, with fewer slots than the parts of a session
    // and a queue shorter than a frame's asks, whose typesetter makes a layer every eighth frame.
    let runners = || (Runner::new(Typing), Runner::new(Frame));
    let (typing, frames) = runners();
    scene::laws::painting_is_fresh::<_, _, _, _, ASKS, SLOTS, PLACES>(
        typing,
        frames,
        || Plain,
        &scenes,
        |_| 1,
    );
    let (typing, frames) = runners();
    let slow = |n| usize::from(n % 8 == 7);
    scene::laws::painting_is_fresh::<_, _, _, _, 2, 9, PLACES>(
        typing,
        frames,
        || Plain,
        &scenes,
        slow,
    );
}

/// Each state that a person meets, by day and by night, drawn as the window draws it. `FLOOPER_SHOTS` names a directory for
/// the pictures, and `FLOOPER_WIDE` how many pixels they are wide.
#[test]
fn each_state_has_its_picture() {
    let shots = env::var_os("FLOOPER_SHOTS").map(PathBuf::from);
    let wide = env::var("FLOOPER_WIDE").map_or(390, |wide| wide.parse().expect("a number"));
    std::thread::scope(|threads| {
        for (light, dir) in [(Light::Day, "day"), (Light::Night, "night")] {
            let dir = shots.as_ref().map(|shots| shots.join(dir));
            threads.spawn(move || states(Paper { light, wide }, dir.as_deref()));
        }
    });
}

/// The colours of the window are those that the page's style sheets have, by day and by night.
#[test]
fn the_colours_are_the_page_s() {
    let look = tokens_css(&PLAIN);
    let own = include_str!("../../../web/page/flooper.css");
    for (light, night) in [(Light::Day, 0), (Light::Night, 1)] {
        // The rules by day stand first in both sheets.
        let of = |sheet: &str, name: &str| {
            let rule = format!("--{name}: #");
            let written = sheet.split(&rule).nth(1 + night).expect("a rule");
            let hex: String = written
                .chars()
                .take_while(char::is_ascii_hexdigit)
                .collect();
            let hex = match hex.len() {
                3 => hex.chars().flat_map(|digit| [digit, digit]).collect(),
                _ => hex,
            };
            u32::from_str_radix(&hex, 16).expect("a colour") << 8 | 0xff
        };
        let Colours {
            ground,
            ink,
            note,
            edge,
            fill,
            chosen,
            keep,
            on_keep,
            add,
            on_add,
        } = light.colours();
        let ours = [
            ground, ink, note, edge, fill, chosen, keep, on_keep, add, on_add,
        ];
        let looks = ["ground", "ink", "note", "edge", "fill", "chosen"].map(|name| of(&look, name));
        let owns = ["keep", "on-keep", "add", "on-add"].map(|name| of(own, name));
        assert_eq!(ours[..6], looks, "{light:?}");
        assert_eq!(ours[6..], owns, "{light:?}");
    }
}

fn states(paper: Paper, dir: Option<&Path>) {
    if let Some(dir) = dir {
        fs::create_dir_all(dir).expect("the directory of the pictures");
    }
    let mut played = Played::new(paper);
    let mut typst = Typst::of_desktop().expect("the desktop has a font");
    let mut picture = |name: &str, played: &Played| {
        for item in &played.panel.scene().items {
            if let Item::Layer { content, .. } = *item {
                let pages = typst.typeset(content).len();
                assert_eq!(
                    pages == 0,
                    content.part == Part::Nothing,
                    "{:?}",
                    content.part
                );
            }
        }
        if let Some(dir) = dir {
            played.picture(&dir.join(format!("{name}.png")));
        }
    };
    played.pass(4);
    picture("first-open", &played);
    let beside = Point { x: 90.0, y: 115.0 };
    assert_eq!(
        played.panel.scene().hit(beside),
        None,
        "a press beside the round disc"
    );
    played.press(DISC, 281);
    picture("recording", &played);
    played.press(DISC, 500);
    picture("playing", &played);
    played.press(DISC, 131);
    picture("adding", &played);
    played.press(DISC, 300);
    picture("playing-with-a-layer", &played);
    played.press(LAYER, 20);
    picture("layer-undone", &played);
    played.press(LAYER, 20);
    played.press(STOP, 20);
    picture("stopped", &played);
    played.press(CORNER, 20);
    picture("cleared", &played);
    played.press(CORNER, 20);
    played.press(DISC, 100);
    played.missed = 1;
    played.pass(4);
    picture("missed", &played);
    // The audio thread takes nothing, and there is room for 64 presses.
    for target in [STOP, DISC].into_iter().cycle().take(65) {
        played.frame(Some(Touch::Key(target)));
    }
    played.frame(None);
    played.frame(None);
    picture("held-up", &played);
    drop(played);

    let mut played = Played::new(paper);
    played.pass(4);
    played.press(STRINGS, 4);
    picture("strings-no-keyboard", &played);
    played.plug(20, "Osmose MIDI 1");
    // A chord, and one of its fingers bends and bows.
    let chord = [
        0x91, 48, 100, 0x92, 55, 90, 0x93, 64, 80, 0xE3, 0, 70, 0xD3, 90,
    ];
    played.say(20, &chord, 20);
    picture("strings-with-a-keyboard", &played);
    played.press(DISC, 60);
    played.say(20, &[0x81, 48, 64, 0x91, 60, 110], 80);
    picture("strings-recording", &played);
    played.press(DISC, 100);
    played.press(DISC, 10);
    played.say(20, &[0x92, 67, 120], 60);
    picture("strings-adding", &played);
    played.press(DISC, 100);
    picture("strings-with-a-layer", &played);
    played.press(LAYER, 20);
    picture("strings-undone", &played);
    played.plug(24, "KeyStep 37 MIDI 1");
    played.plug(28, "Launchkey MK3 49 LKMK3 MIDI In");
    played.plug(32, "Seaboard RISE 2 MIDI 1");
    played.pass(4);
    picture("strings-as-many-as-can", &played);
    played.press(MICROPHONE, 100);
    picture("strings-microphone-again", &played);
    played.press(STRINGS, 4);
    played.midi = Midi::Missing;
    played.pass(4);
    picture("strings-no-way", &played);
    played.stands = Stands::Open(Microphone::Missing);
    played.press(MICROPHONE, 4);
    picture("no-microphone", &played);
    played.press(STRINGS, 4);
    played.press(DISC, 100);
    played.press(DISC, 60);
    played.stands = Stands::Gone;
    played.frame(None);
    played.frame(None);
    picture("no-sound", &played);
}
