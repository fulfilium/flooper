//! The page of one key. The circuit that it plays is [`CIRCUIT`], and the equations, the diagram, the signals and the
//! module for the audio thread are readings of that value.

use std::collections::HashSet;
use std::sync::LazyLock;

use circuits::numbers::{Circuit, Numbers};
use circuits::{ClockName, Definition, Inside};
use strings::Key;
use strings::written::{Stringing, Struck};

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

pub static CIRCUIT: LazyLock<Circuit<OneKey>> = LazyLock::new(|| KEY.struck());

/// The same circuit, which gives out each named value of its equations and inside its calls too. It is played once more for
/// what is drawn.
pub static OPENED: LazyLock<(Circuit<OneKey>, Inside)> = LazyLock::new(|| CIRCUIT.opened());

/// The clocks on which something comes out of a circuit. What stands on another one changes with no sample.
fn clocks_of_outputs(definition: &Definition<Numbers>) -> HashSet<ClockName> {
    let outputs = definition.outputs();
    outputs.map(|(id, _)| definition.layer(id).clock).collect()
}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(StringPage = app::Page);
