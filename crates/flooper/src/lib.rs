//! An audio looper on `clocked`. The player's decisions are a log, each at a sample of the audio clock. One thread
//! writes it; the audio thread follows it, and makes each sample from the state it folds to, the loop's samples and the
//! clock. There is no driver in here: a sound card, a browser and a test each step it.

pub mod clicks;
pub mod crossing;
pub mod face;
pub mod heard;
pub mod keyboard;
pub mod leak;
pub mod log;
pub mod looped;
pub mod loud;
pub mod ring;
pub mod sound;
pub mod stepped;
pub mod stored;
pub mod tape;
pub mod watch;

#[cfg(test)]
mod tests;
