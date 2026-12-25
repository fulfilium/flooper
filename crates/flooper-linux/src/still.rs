//! What stands still in the window, typeset with Typst on a thread beside the frame: the disc with its words, the buttons and
//! the lines. The measures are those of the page's style, `web/page/flooper.css`; [`U`] is its `--u`.

use std::path::PathBuf;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::{fs, io, thread};

use clocked::Runner;
use flooper::face::{Look, Sign};
use flooper::log::Instrument;
use fontconfig::{FC_FAMILY, FC_FILE, FC_WEIGHT, FC_WEIGHT_BOLD, FC_WEIGHT_DEMIBOLD};
use fontconfig::{FC_WEIGHT_REGULAR, Fontconfig, Pattern};
use typeset::{Library, Pixels, lines};

use crate::clocks::Typing;
use crate::paper::{Colours, Paper};

/// A four-hundredth of the disc and its ring, in points.
pub const U: f32 = 358.0 / 400.0;

/// The diameter of the disc, and that of the dotted line around it before there is a loop.
pub const DISC: f32 = 248.0 * U;
pub const DOTS: f32 = 276.0 * U;

/// The size of a button under the disc, and the height of the one in the corner.
pub const BUTTON: (f32, f32) = (168.0, 60.0);
pub const CORNER: f32 = 48.0;

/// How wide the lines are.
pub const LINES: f32 = 352.0;

/// The size of the choice, and the rim of its track around what is chosen.
pub const CHOICE: (f32, f32) = (LINES, 50.0);
const RIM: f32 = 3.0;

/// The height of a line, as a multiple of its size.
const LINE: f32 = 1.5;

/// The size of the foot's words, and the height of its line.
const NOTE: f32 = 13.333;
pub const FOOT: f32 = NOTE * 1.6;

/// One part of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// A place in which nothing stands.
    Nothing,
    /// Where the ring will be.
    Dots,
    Disc {
        look: Look,
        sign: Sign,
        word: &'static str,
        words: &'static str,
    },
    /// The button in the corner, as wide as its words.
    Corner(&'static str),
    Button(&'static str),
    /// What the person plays, among all that they can.
    Choice(Instrument),
    Say(&'static str),
    /// Who plays the strings, in four lines at most.
    Plays(&'static str),
    /// What is wrong, and one thing to do.
    Notice([&'static str; 2]),
    Foot(&'static str),
}

/// A part, and what it is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Still {
    pub part: Part,
    pub paper: Paper,
}

/// The sign as the inside of an SVG of 48 by 48.
fn shape(sign: Sign) -> &'static str {
    match sign {
        Sign::Dot => r#"<circle cx="24" cy="24" r="24"/>"#,
        Sign::Triangle => r#"<path d="M7.7 0L48 24 7.7 48z"/>"#,
        Sign::Plus => r#"<path d="M18.7 0h10.6v18.7H48v10.6H29.3V48H18.7V29.3H0V18.7h18.7z"/>"#,
        Sign::Tick => r#"<path d="M0 26.4l6.7-6.7L17.3 30.2l24-24L48 13 17.3 43.7z"/>"#,
        Sign::Round => {
            r#"<path d="M39 17a17 17 0 1 0 2 11" fill="none" stroke="currentColor" stroke-width="7"/><path d="M46 4v19H27z"/>"#
        }
    }
}

/// A colour as SVG and Typst read it.
fn hex(rgba: u32) -> String {
    format!("#{rgba:08x}")
}

/// What every document begins with. `line` sets a line as a browser does, `high` times its size high: a font's letters reach
/// about 0.72 of its size further up than down, and stand in the middle of it.
fn begin(family: &str, ink: u32) -> String {
    format!(
        r#"#set page(margin: 0pt, fill: none, height: auto)
#set par(leading: 0pt, spacing: 0pt)
#set text(font: {family:?}, fill: rgb("{ink}"))
#let line(size, high, body, weight: "regular") = {{
  set text(size: size, weight: weight, top-edge: (high / 2 + 0.36) * 1em, bottom-edge: (0.36 - high / 2) * 1em)
  body
}}
"#,
        ink = hex(ink),
    )
}

/// The document of `part`, but for one in which nothing stands.
fn document(part: Part, colours: &Colours, family: &str) -> Option<String> {
    let edge = hex(colours.edge);
    // A browser's border is inside the box, and a stroke here is on its edge.
    let pill = |wide: &str, high: f32, words: &str| {
        format!(
            r#"#set page(width: auto)
#pad(1pt, rect(width: {wide}, height: {high}pt - 2pt, inset: (x: 17pt), radius: {high}pt / 2, stroke: 2pt + rgb("{edge}"), align(center + horizon, line(16pt, 1, weight: 600, {words:?}))))"#
        )
    };
    let body = match part {
        Part::Nothing => return None,
        Part::Dots => format!(
            r#"#set page(width: {DOTS}pt)
#circle(radius: {DOTS}pt / 2 - 1pt, stroke: (paint: rgb("{edge}"), thickness: 2pt, dash: (2pt, 2pt)))"#
        ),
        Part::Disc {
            look,
            sign,
            word,
            words,
        } => {
            let (fill, edge, on) = match look {
                Look::Ready | Look::Playing | Look::Stopped => {
                    (colours.ground, colours.ink, colours.ink)
                }
                Look::Recording => (colours.keep, colours.keep, colours.on_keep),
                Look::Adding => (colours.add, colours.add, colours.on_add),
            };
            // What a press on the dot begins is kept.
            let of_sign = match sign {
                Sign::Dot => colours.keep,
                Sign::Round | Sign::Plus | Sign::Tick | Sign::Triangle => on,
            };
            let [fill, edge, on, of_sign] = [fill, edge, on, of_sign].map(hex);
            // The picture of the sign has one part of room around it, so that its rim is not cut. The edge of the disc is a
            // whole number of points, as a browser makes it of five parts of `u`.
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-1 -1 50 50" fill="{of_sign}" color="{of_sign}">{}</svg>"#,
                shape(sign)
            );
            format!(
                r#"#let u = {U}pt
#set page(width: 248 * u, height: 248 * u)
#set text(fill: rgb("{on}"))
#let edge = 4pt
#let top-of-word = edge + 106 * u
#place(dx: edge / 2, dy: edge / 2, circle(radius: 124 * u - edge / 2, fill: rgb("{fill}"), stroke: edge + rgb("{edge}")))
#place(top + center, dy: edge + 47 * u, image(bytes({svg:?}), format: "svg", width: 50 * u))
#place(top + center, dy: top-of-word, line(38 * u, 1.15, weight: "bold", {word:?}))
#place(top + center, dy: top-of-word + 38 * 1.15 * u, line(20 * u, 1.6, {words:?}))"#
            )
        }
        Part::Corner(words) => pill("auto", CORNER, words),
        Part::Button(words) => pill(&format!("{}pt", BUTTON.0 - 2.0), BUTTON.1, words),
        Part::Choice(plays) => {
            let (wide, high) = (CHOICE.0 / 2.0 - RIM, CHOICE.1 - 2.0 * RIM);
            let options = Instrument::ALL.map(|option| {
                // The edge is inside the box here too.
                let look = if option == plays {
                    format!(
                        r#"fill: rgb("{}"), stroke: 1pt + rgb("{edge}")"#,
                        hex(colours.chosen)
                    )
                } else {
                    "stroke: none".to_owned()
                };
                format!(
                    r"pad(0.5pt, rect(width: {wide}pt - 1pt, height: {high}pt - 1pt, radius: 11.5pt, {look}, align(center + horizon, line(16pt, 1, weight: 600, {:?}))))",
                    option.name()
                )
            });
            format!(
                r#"#set page(width: {}pt)
#block(width: 100%, height: {}pt, radius: 12pt + {RIM}pt, inset: {RIM}pt, fill: rgb("{}"), stack(dir: ltr, {}))"#,
                CHOICE.0,
                CHOICE.1,
                hex(colours.fill),
                options.join(", ")
            )
        }
        Part::Say(words) => {
            format!("#set page(width: {LINES}pt)\n#align(center, line(18pt, {LINE}, {words:?}))")
        }
        Part::Plays(words) => format!(
            r"#set page(width: {LINES}pt, height: 4 * {LINE} * 16pt)
#block(width: 100%, height: 100%, clip: true, align(center, line(16pt, {LINE}, {words:?})))"
        ),
        Part::Notice([what, then]) => format!(
            r#"#set page(width: {LINES}pt)
#pad(1pt, block(width: 100%, inset: (x: 17pt, y: 9pt), radius: 11pt, stroke: 2pt + rgb("{}"))[#line(15pt, {LINE}, weight: "bold", {what:?}) \ #line(15pt, {LINE}, {then:?})])"#,
            hex(colours.ink)
        ),
        Part::Foot(words) => format!(
            r#"#set page(width: {LINES}pt)
#set text(fill: rgb("{}"))
#align(center, line({NOTE}pt, 1.6, {words:?}))"#,
            hex(colours.note)
        ),
    };
    Some(begin(family, colours.ink) + &body)
}

#[derive(Debug, thiserror::Error)]
pub enum NoFont {
    #[error("the desktop names no font")]
    Unnamed,
    #[error("the font {0} cannot be read: {1}")]
    Unread(PathBuf, io::Error),
}

/// Typst with the font that a browser takes for a page on this desktop.
pub struct Typst {
    typesetter: typeset::Typesetter,
    family: String,
}

/// What a browser asks for, as the page does.
const FAMILY: &std::ffi::CStr = c"system-ui";

/// The one file of a document.
const MAIN: &str = "/main.typ";

impl Typst {
    pub fn of_desktop() -> Result<Typst, NoFont> {
        let desktop = Fontconfig::new().ok_or(NoFont::Unnamed)?;
        let find = |weight| {
            let mut asked = Pattern::new(&desktop);
            asked.add_string(FC_FAMILY, FAMILY);
            asked.add_integer(FC_WEIGHT, weight);
            let font = asked.font_match();
            font.get_string(FC_FAMILY)
                .zip(font.get_string(FC_FILE))
                .map(|(family, file)| (family.to_owned(), PathBuf::from(file)))
                .ok_or(NoFont::Unnamed)
        };
        let (family, regular) = find(FC_WEIGHT_REGULAR)?;
        let (_, strong) = find(FC_WEIGHT_DEMIBOLD)?;
        let (_, bold) = find(FC_WEIGHT_BOLD)?;
        let mut typesetter = typeset::Typesetter::new(Library::Closed);
        for file in [regular, strong, bold] {
            let bytes = fs::read(&file).map_err(|error| NoFont::Unread(file, error))?;
            typesetter.add_font(bytes);
        }
        Ok(Typst { typesetter, family })
    }
}

impl scene::Typeset for Typst {
    type Content = Still;
    /// The pages of the part, which is one, or none where nothing stands.
    type Layer = Vec<Pixels>;

    fn typeset(&mut self, Still { part, paper }: Still) -> Vec<Pixels> {
        let Some(document) = document(part, &paper.light.colours(), &self.family) else {
            return Vec::new();
        };
        let drawn = self.typesetter.set_file(MAIN, &document).and_then(|()| {
            self.typesetter
                .draw(MAIN, paper.per_point())
                .map_err(|faults| lines(&faults))
        });
        // The memo keeps what is answered, so a fault of a document is not told in each frame.
        drawn.unwrap_or_else(|fault| {
            eprintln!("{part:?} is not drawn: {fault}");
            Vec::new()
        })
    }
}

/// How many parts may be asked for and not yet typeset.
pub const ASKS: usize = 8;

pub type Typesetter = scene::Typesetter<Typing, Typst, ASKS>;

/// Typesets on a thread of its own, until what this answers is dropped. A frame that has asked for something sends a word,
/// and does not wait.
#[must_use]
pub fn beside(mut typesetter: Typesetter) -> SyncSender<()> {
    let (wake, woken) = sync_channel(1);
    thread::spawn(move || {
        let mut typing = Runner::new(Typing);
        for () in woken {
            for _ in 0..ASKS {
                typing.step(&mut typesetter, ());
            }
        }
    });
    wake
}
