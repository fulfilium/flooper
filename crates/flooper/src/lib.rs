//! An audio looper on `clocked`. The player's decisions are a log of entries, each at a sample of the audio clock; the
//! audio thread makes each sample from the state they fold to, the loop's samples and the clock. There is no driver in
//! here: a sound card, a browser and a test each step it.

pub mod blob;
pub mod clocks;
pub mod log;
pub mod sound;
pub mod stored;
