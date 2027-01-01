//! The page of one key. The circuit that it plays is a [`Written`], and the equations, the diagram, the signals and the module
//! for the audio thread are readings of that value. One of its equations has two forms, and the page goes from one to the other
//! while the strings sound.

use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

use circuits::numbers::{Circuit, Numbers};
use circuits::{Change, ClockName, Definition, Id, Inside};
use strings::Key;
use strings::written::{Rings, Stringing, Struck};

use crate::level::Level;
use crate::signal::Signal;

pub mod app;
pub mod diagram;
pub mod level;
#[cfg(target_arch = "wasm32")]
mod script;
pub mod signal;
mod view;
pub mod wires;

/// The key that sounds is the A below middle C. This is how many places its strings have together: 40 each.
pub const PLACES: usize = 120;
pub const STRINGS: usize = 3;

pub static KEY: LazyLock<Stringing<PLACES, STRINGS, 1>> =
    LazyLock::new(|| Stringing::new([Key::A3]).expect("the sizes of this key"));
/// What it is as a circuit.
pub type OneKey = Struck<PLACES, STRINGS, 1>;

/// The circuit in one of its forms, and what the page reads of it.
pub struct Written {
    pub circuit: Circuit<OneKey>,
    /// The same circuit, which gives out each named value of its equations and inside its calls too. It is played once more
    /// for what is drawn.
    pub opened: (Circuit<OneKey>, Inside),
    pub level: Level,
    /// The signal of each layer of the opened circuit that a stroke changes.
    pub signals: BTreeMap<Id, Signal>,
    /// Each layer of the opened circuit that says something only where another is above 0, with that one.
    pub above: BTreeMap<Id, Id>,
}

impl Written {
    fn new(rings: Rings) -> Self {
        let circuit = KEY.struck(rings);
        let opened = circuit.opened();
        Self {
            level: Level::of(rings, &circuit, &opened.1),
            signals: signal::changing(&circuit, &opened.0),
            above: signal::only_above(&circuit, &opened.1),
            circuit,
            opened,
        }
    }

    #[must_use]
    pub fn of(rings: Rings) -> &'static Self {
        static ON: LazyLock<Written> = LazyLock::new(|| Written::new(Rings::On));
        static SHORT: LazyLock<Written> = LazyLock::new(|| Written::new(Rings::Short));
        match rings {
            Rings::On => &ON,
            Rings::Short => &SHORT,
        }
    }

    /// The change to this form from another, in which `hit` has another equation.
    #[must_use]
    pub fn after(&self, old: &Self) -> Change<Numbers, OneKey> {
        let hit = |circuit: &Circuit<OneKey>| {
            let names = circuit.names().into_iter();
            names.filter_map(|(id, name)| (name == CHANGES).then_some(id))
        };
        let signals = hit(&self.circuit).zip(hit(&old.circuit));
        old.circuit.becomes(&self.circuit, signals.collect())
    }
}

/// The name of the equation that has two forms.
pub const CHANGES: &str = "hit";

/// The clocks on which something comes out of a circuit. What stands on another one changes with no sample.
fn clocks_of_outputs(definition: &Definition<Numbers>) -> HashSet<ClockName> {
    let outputs = definition.outputs();
    outputs.map(|(id, _)| definition.layer(id).clock).collect()
}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(StringPage = app::Page);
