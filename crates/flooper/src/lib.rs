//! An audio looper on `clocked` and `scene`. The player's decisions are a log of entries, each at a sample of the audio
//! clock; the audio thread makes each sample from the state they fold to, the loop's samples and the clock, and a
//! writer thread keeps the log and the loops, named by their hash.

pub mod blob;
pub mod canvas;
pub mod clocks;
pub mod device;
pub mod font;
pub mod log;
pub mod panel;
pub mod sound;
pub mod stored;
pub mod window;
pub mod wire;
pub mod writer;

#[cfg(test)]
mod tests;
