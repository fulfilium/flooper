//! What a person is told and offered where the loop is, the same on every host. A host draws it, and a press on it is what
//! stands at the place that was pressed.

use crate::log::{Back, Last, Loop, Phase, Press};

/// What is true of every host.
pub const PRIVATE: &str = "No sound leaves this device.";

/// The look of the disc and the ring: what is being kept, and what sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Ready,
    Recording,
    Playing,
    Adding,
    Stopped,
}

/// What a press on the disc does, as a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sign {
    Dot,
    Round,
    Plus,
    Tick,
    Triangle,
}

/// Something to press, and what it does, in words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Act {
    pub words: &'static str,
    pub press: Press,
}

/// The places where something may stand to be pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Disc,
    /// Across the disc from the thumb, for what throws a loop away.
    Corner,
    /// Under the disc at the left, for the last layer.
    Layer,
    /// Under the disc at the right.
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub look: Look,
    pub sign: Sign,
    /// What is.
    pub word: &'static str,
    pub disc: Act,
    pub corner: Option<Act>,
    pub layer: Option<Act>,
    pub stop: Option<Act>,
    pub say: Option<&'static str>,
}

const PUT_BACK: Act = Act {
    words: "Put it back",
    press: Press::PutBack,
};

const STOP: Act = Act {
    words: "Stop",
    press: Press::Stop,
};

/// What can be done with the last recording of a loop.
fn layer(looped: Loop) -> Option<Act> {
    match looped.last {
        Last::First => None,
        Last::Layer => Some(Act {
            words: "Undo",
            press: Press::Undo,
        }),
        Last::Undone => Some(PUT_BACK),
    }
}

impl Face {
    /// A face with nothing beside the disc.
    fn bare(look: Look, sign: Sign, word: &'static str, words: &'static str, press: Press) -> Face {
        Face {
            look,
            sign,
            word,
            disc: Act { words, press },
            corner: None,
            layer: None,
            stop: None,
            say: None,
        }
    }

    #[must_use]
    pub fn of(phase: Phase) -> Face {
        match phase {
            Phase::Empty(back) => {
                let (corner, say) = match back {
                    Back::Nothing => (
                        None,
                        "Press, play something, and press again to hear it come round.",
                    ),
                    Back::Cleared(_) => (Some(PUT_BACK), "The loop is cleared."),
                };
                Face {
                    corner,
                    say: Some(say),
                    ..Face::bare(
                        Look::Ready,
                        Sign::Dot,
                        "Ready",
                        "Press to record",
                        Press::Record,
                    )
                }
            }
            Phase::Recording { .. } => Face {
                stop: Some(STOP),
                ..Face::bare(
                    Look::Recording,
                    Sign::Round,
                    "Recording",
                    "Press to loop",
                    Press::Play,
                )
            },
            Phase::Playing { looped, .. } => Face {
                layer: layer(looped),
                stop: Some(STOP),
                ..Face::bare(
                    Look::Playing,
                    Sign::Plus,
                    "Playing",
                    "Press to add",
                    Press::Overdub,
                )
            },
            Phase::Overdubbing { .. } => Face {
                stop: Some(STOP),
                ..Face::bare(
                    Look::Adding,
                    Sign::Tick,
                    "Adding",
                    "Press to finish",
                    Press::Play,
                )
            },
            Phase::Stopped(looped) => Face {
                corner: Some(Act {
                    words: "Clear",
                    press: Press::Clear,
                }),
                layer: layer(looped),
                ..Face::bare(
                    Look::Stopped,
                    Sign::Triangle,
                    "Stopped",
                    "Press to play",
                    Press::Play,
                )
            },
        }
    }

    /// What stands at `spot`.
    #[must_use]
    pub fn at(self, spot: Spot) -> Option<Act> {
        match spot {
            Spot::Disc => Some(self.disc),
            Spot::Corner => self.corner,
            Spot::Layer => self.layer,
            Spot::Stop => self.stop,
        }
    }
}
