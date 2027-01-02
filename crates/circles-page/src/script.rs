//! What the page's script has of the pictures.

use flooper::ring::Inks;
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::pictures::Picture;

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
    let picture: Picture = serde_json::from_str(props)?;
    let inks = Inks {
        bar,
        layer,
        ground,
        hand,
    };
    Ok(picture.fills(n as i64, wide, inks))
}
