//! The page of one key. The circuit that it plays is [`STRINGS`], and the equations, the diagram, the signals and the
//! module for the audio thread are readings of that value.

use std::sync::LazyLock;

use circuits::Inside;
use circuits::numbers::Circuit;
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

/// The key that sounds is the A below middle C: three strings with 40 places each.
pub static KEY: LazyLock<Stringing<120, 3, 1>> =
    LazyLock::new(|| Stringing::new([Key::A3]).expect("the sizes of this key"));
/// What it is as a circuit.
pub type OneKey = Struck<120, 3, 1>;

pub static STRINGS: LazyLock<Circuit<OneKey>> = LazyLock::new(|| KEY.struck());

/// The same circuit, which gives out each named value of its equations and inside its calls too. It is played once more for
/// what is drawn.
pub static OPENED: LazyLock<(Circuit<OneKey>, Inside)> = LazyLock::new(|| STRINGS.opened());

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(StringPage = app::Page);
