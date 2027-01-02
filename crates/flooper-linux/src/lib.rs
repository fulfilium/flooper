//! The looper as a program for Linux. The window decides and writes the log; the sound card's callback follows it.

pub mod canvas;
pub mod clocks;
pub mod device;
pub mod keyboards;
mod lent;
pub mod light;
pub mod panel;
pub mod paper;
pub mod sides;
pub mod still;
pub mod window;
pub mod wire;

#[cfg(test)]
mod tests;
