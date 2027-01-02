//! What the page's script has of the pictures.

use std::cell::RefCell;

use flooper::ring::Inks;
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::pictures::{Levels, Ring};

thread_local! {
    static LEVELS: RefCell<Levels> = RefCell::new(Levels::new(0));
}

/// The audio thread says how loud what was played is, from the share of this number on.
#[wasm_bindgen]
pub fn played(start: usize, first: usize, levels: &[f32]) {
    LEVELS.with_borrow_mut(|held| held.of(start).told(first, levels));
}

/// The fills of the picture that the view wrote in `props`, when sample `n` is heard.
// A sample of a visit is far below 2^53.
#[allow(clippy::cast_possible_truncation)]
#[wasm_bindgen]
pub fn picture(
    props: &str,
    n: f64,
    wide: f32,
    bar: u32,
    layer: u32,
    ground: u32,
    hand: u32,
) -> Result<Vec<u32>, JsError> {
    let ring: Ring = serde_json::from_str(props)?;
    let inks = Inks {
        bar,
        layer,
        ground,
        hand,
    };
    Ok(LEVELS.with_borrow_mut(|held| ring.fills(n as i64, wide, inks, held.of(ring.start))))
}
