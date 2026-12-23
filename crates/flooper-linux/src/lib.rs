//! The looper as a program for Linux: the window is one clock, the sound card another, and the writer's thread a third.

pub mod canvas;
pub mod device;
pub mod font;
pub mod panel;
pub mod window;
pub mod wire;
pub mod writer;

#[cfg(test)]
mod tests;
