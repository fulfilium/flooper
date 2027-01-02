//! What the pages have of the hands that play the strings: the keys as they are drawn, and the keyboards for the script
//! `web/hands/hands.ts`.

use components::{Go, button};
use viewtree::Attr::{AriaLabel, Data, Role};
use viewtree::node::Handler;
use viewtree::{Moment, Node, When, view};

/// Where the keys of the page begin: at a C.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Octave(u8);

impl Octave {
    pub const MIDDLE: Octave = Octave(3);

    /// The last one of which each key is among the 88 of the strings.
    const LAST: u8 = 6;

    /// The note of the first key, as MIDI counts them.
    #[must_use]
    pub fn first(self) -> u8 {
        12 * (self.0 + 1)
    }

    /// Its number in the name of a note.
    #[must_use]
    pub fn number(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn lower(self) -> Octave {
        Octave((self.0 - 1).max(1))
    }

    #[must_use]
    pub fn higher(self) -> Octave {
        Octave((self.0 + 1).min(Self::LAST))
    }
}

/// The keys from a C on: how many half tones over it, and the letter that plays it, by its place on an English keyboard.
const WHITE: [(u8, &str); 9] = [
    (0, "A"),
    (2, "S"),
    (4, "D"),
    (5, "F"),
    (7, "G"),
    (9, "H"),
    (11, "J"),
    (12, "K"),
    (14, "L"),
];

/// Those between two white keys, and nothing where there is none.
const BLACK: [Option<(u8, &str)>; 8] = [
    Some((1, "W")),
    Some((3, "E")),
    None,
    Some((6, "T")),
    Some((8, "Y")),
    Some((10, "U")),
    None,
    Some((13, "O")),
];

/// What moves the keys to other octaves.
#[must_use]
pub fn octaves<M: Clone + 'static>(
    lower: Handler<Moment, M>,
    higher: Handler<Moment, M>,
) -> Node<M> {
    // They act as the finger comes down, as all that is played does. At the end of the octaves they stay, or the key that
    // pressed one would press what is drawn in its place next.
    view! { Div "octaves" [button("Lower", Go::Press(When::Down, lower)), button("Higher", Go::Press(When::Down, higher))] }
}

/// The page's own keys, which `web/hands/hands.ts` plays by what stands here, and `above` over them.
pub fn keys<M: 'static>(octave: Octave, above: impl Into<Option<Node<M>>>) -> Node<M> {
    let key = |(over, letter): (u8, &'static str)| {
        let name = (over % 12 == 0).then(|| {
            let name = format!("C{}", octave.number() + over / 12);
            view! { Span "name" [name] }
        });
        let note = (octave.first() + over).to_string();
        view! { Div "key" {Data("note") => note, Data("letter") => letter} [view! { Span "letter" [letter] }, name] }
    };
    let white: Vec<Node<M>> = WHITE.into_iter().map(key).collect();
    let black: Vec<Node<M>> = BLACK
        .into_iter()
        .map(|black| view! { Div "between" [black.map(key)] })
        .collect();
    view! { Div "hands" [
        above.into(),
        view! { Div "keys" {Role => "group", AriaLabel => "Keys"} [
            view! { Div "white" [white] },
            view! { Div "black" [black] },
        ] },
    ] }
}

#[cfg(target_arch = "wasm32")]
pub mod script {
    use clocked::Crosses;
    use flooper::keyboard::{Plugged, Told};
    use wasm_bindgen::prelude::wasm_bindgen;

    /// [`flooper::keyboard::Keyboards`] for the page's script, by the names that the browser gives the ports. What it answers is a
    /// list of [`Told`], as they cross to the audio thread.
    #[wasm_bindgen]
    #[derive(Default)]
    pub struct Keyboards(flooper::keyboard::Keyboards<String>);

    fn crossing(told: impl Iterator<Item = Told>) -> Vec<u8> {
        let bytes = told.flat_map(|told| {
            let mut bytes = [0; Told::LEN];
            told.depart(&mut bytes);
            bytes
        });
        bytes.collect()
    }

    #[wasm_bindgen]
    impl Keyboards {
        #[must_use]
        #[wasm_bindgen(constructor)]
        pub fn new() -> Keyboards {
            Keyboards::default()
        }

        /// Whether what `port` says is heard from now on, and was not before.
        pub fn plug(&mut self, port: String, name: &str) -> bool {
            self.0.plug(port, name) == Plugged::Plays
        }

        pub fn read(&mut self, port: &str, bytes: &[u8]) -> Vec<u8> {
            crossing(self.0.read(&port.to_owned(), bytes))
        }

        pub fn unplug(&mut self, port: &str) -> Vec<u8> {
            crossing(self.0.unplug(&port.to_owned()).into_iter())
        }

        #[must_use]
        pub fn let_go(&self) -> Vec<u8> {
            crossing(self.0.let_go())
        }
    }
}
