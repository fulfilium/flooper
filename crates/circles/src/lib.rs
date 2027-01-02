//! Many circles on one clock, for the page to try (`docs/circles.md`). The microphone there is a band, which is a function
//! of the clock, so a circle needs no tape: it is the intervals of that function that the person recorded.
//!
//! The page and the audio thread fold the same presses with [`set::Circles`], and each has all that it needs.

pub mod band;
pub mod crossing;
#[cfg(test)]
mod laws;
pub mod length;
pub mod player;
pub mod set;
pub mod start;

/// The samples in a second of this page's sound.
pub const RATE: Sample = 48_000;

/// A sample of the clock, or a number of them. What a page starts with was recorded before sample 0.
pub type Sample = i64;
