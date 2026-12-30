//! What the hands do while the strings are timed. The circuit has no dampers, so its strokes are all that it hears of this.

use strings::Key;

pub const RATE: u32 = 48_000;
/// `web/e2e/keys.test.ts` plays each state for as long.
const SECONDS: usize = 60;
pub const SPEED: f32 = 2.0;
/// From one stroke of a key to its next, and from a key to the one above it.
const AGAIN: usize = 4_800;
const APART: usize = 50;

#[derive(Clone, Copy)]
pub enum State {
    Rest,
    Ten,
    Once,
    Again,
}

impl State {
    pub const ALL: [Self; 4] = [Self::Rest, Self::Ten, Self::Once, Self::Again];

    /// Each stroke in the order of time: its sample, and its key, counted from the lowest.
    pub fn strokes(self) -> Vec<(usize, usize)> {
        let keys = 0..Key::all().count();
        let all = |times: usize| {
            let each = (0..times).flat_map(|n| keys.clone().map(move |key| (n, key)));
            each.map(|(n, key)| (n * AGAIN + key * APART, key))
                .collect()
        };
        match self {
            Self::Rest => vec![],
            Self::Ten => keys
                .clone()
                .step_by(8)
                .take(10)
                .map(|key| (0, key))
                .collect(),
            Self::Once => all(1),
            Self::Again => all(SECONDS * RATE as usize / AGAIN),
        }
    }
}
