//! The page of one string. The circuit that it plays is [`STRING`], and the equations, the diagram, the signals and the
//! module for the audio thread are readings of that value.

use std::sync::LazyLock;

use circuits::Inside;
use circuits::numbers::Circuit;
use strings::Key;
use strings::written::{Lone, lone};

pub mod app;
pub mod diagram;
pub mod level;
#[cfg(target_arch = "wasm32")]
mod script;
pub mod signal;
mod view;
pub mod wires;

pub static STRING: LazyLock<Circuit<Lone>> = LazyLock::new(lone);

/// The same string, which gives out each value inside its calls too. It is played once more for what is drawn.
pub static OPENED: LazyLock<(Circuit<Lone>, Inside)> = LazyLock::new(|| STRING.opened());

/// The string that sounds: the A below middle C.
pub const KEY: Key = Key::A3;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(StringPage = app::Page);
