//! What the hands on a keyboard do, from its MIDI. [`Parser`] reads bytes into [`Message`]s, and [`Mpe`] reads messages into
//! [`Event`]s, as MIDI 1.0 and the specification of MPE say (M1-100-UM, version 1.1; the numbers of its sections are in the
//! tests). Nothing here allocates, but [`Message::bytes`].
//!
//! What it leaves out, as the specification permits: key pressure, program change, mono mode, and every controller that
//! [`Event`] has no word for.

mod hands;
mod message;

pub use hands::{Event, Hand, Mpe, Wide};
pub use message::{Channel, Message, Parser, Says, Struck, U7};

#[cfg(test)]
mod tests;
