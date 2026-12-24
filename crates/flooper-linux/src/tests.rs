//! What the window decides reaches the sound card's side, its frame allocates nothing, its scene keeps the framework's laws,
//! and its pictures, which need no display.

use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::{env, fs};

use clocked::laws::{Counting, allocations};
use clocked::{Queue, Runner, Write};
use components::look::{PLAIN, tokens_css};
use flooper::face::Spot;
use flooper::log::Sample;
use flooper::sound::{MIC, Sound};
use scene::{Item, Point, Scene, Time, Typeset};

use crate::canvas::Screen;
use crate::clocks::{Capture, Card, Frame, Typing};
use crate::panel::{Given, PLACES, Panel, SLOTS, Sent, Touch};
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
        } = wired(typst);
        let high = (SIZE.1 * paper.per_point()).round() as usize;
        Played {
            sound,
            panel,
            typesetter,
            mic,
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

    /// Presses what stands at `spot` with the pointer, and goes on for a number of blocks.
    fn press(&mut self, spot: Spot, blocks: usize) {
        let (x, y) = match spot {
            Spot::Disc => (195.0, 235.0),
            Spot::Corner => (50.0, 30.0),
            Spot::Layer => (100.0, 460.0),
            Spot::Stop => (290.0, 460.0),
        };
        let (sent, _) = self.frame(Some(Touch::Pointer(Point { x, y })));
        assert!(matches!(sent, Sent::Queued(_)), "{spot:?} is pressed");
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

/// The places that are pressed in a session, by the block they are pressed at.
const SCRIPT: [(usize, Spot); 8] = [
    (10, Spot::Disc),
    (390, Spot::Stop),
    (400, Spot::Disc),
    (500, Spot::Disc),
    (900, Spot::Disc),
    (1_000, Spot::Stop),
    (1_010, Spot::Corner),
    (1_020, Spot::Disc),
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
    let mut scenes: Vec<Scene<Spot, Still>> = Vec::new();
    for block in 0..1_100 {
        let spot = SCRIPT.iter().find(|(at, _)| *at == block);
        let (sent, allocated) = played.frame(spot.map(|&(_, spot)| Touch::Key(spot)));
        assert_eq!(matches!(sent, Sent::Queued(_)), spot.is_some());
        assert!(
            allocated == 0 || spot.is_some(),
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
            keep,
            on_keep,
            add,
            on_add,
        } = light.colours();
        let ours = [ground, ink, note, edge, keep, on_keep, add, on_add];
        let looks = ["ground", "ink", "note", "edge"].map(|name| of(&look, name));
        let owns = ["keep", "on-keep", "add", "on-add"].map(|name| of(own, name));
        assert_eq!(ours[..4], looks, "{light:?}");
        assert_eq!(ours[4..], owns, "{light:?}");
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
    let beside = Point { x: 90.0, y: 135.0 };
    assert_eq!(
        played.panel.scene().hit(beside),
        None,
        "a press beside the round disc"
    );
    played.press(Spot::Disc, 281);
    picture("recording", &played);
    played.press(Spot::Disc, 500);
    picture("playing", &played);
    played.press(Spot::Disc, 131);
    picture("adding", &played);
    played.press(Spot::Disc, 300);
    picture("playing-with-a-layer", &played);
    played.press(Spot::Layer, 20);
    picture("layer-undone", &played);
    played.press(Spot::Layer, 20);
    played.press(Spot::Stop, 20);
    picture("stopped", &played);
    played.press(Spot::Corner, 20);
    picture("cleared", &played);
    played.press(Spot::Corner, 20);
    played.press(Spot::Disc, 100);
    played.missed = 1;
    played.pass(4);
    picture("missed", &played);
    // The audio thread takes nothing, and there is room for 64 presses.
    for spot in [Spot::Stop, Spot::Disc].into_iter().cycle().take(65) {
        played.frame(Some(Touch::Key(spot)));
    }
    played.frame(None);
    played.frame(None);
    picture("held-up", &played);
}
