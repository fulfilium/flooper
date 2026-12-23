//! The looper's page. It decides, and writes the log; the audio thread follows what it posts.

pub mod app;
mod view;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(FlooperPage = app::Flooper);

/// The map from the page's moments to the samples that are heard, for the script that hears a press.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub struct Heard(flooper::heard::Heard);

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl Heard {
    #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
    pub fn new(rate: u32) -> Result<Heard, wasm_bindgen::JsError> {
        let rate = std::num::NonZeroU32::new(rate)
            .ok_or_else(|| wasm_bindgen::JsError::new("the rate is zero"))?;
        Ok(Heard(flooper::heard::Heard::new(flooper::log::Rate(rate))))
    }

    /// The sample heard at `moment`, when the browser says that `heard` was at `said` and that it has made `made`. Moments
    /// are in milliseconds.
    // A sound of 2^53 samples lasts six thousand years.
    #[allow(clippy::cast_precision_loss)]
    pub fn at(&mut self, heard: f64, said: f64, made: f64, moment: f64) -> f64 {
        let said = flooper::heard::Said {
            heard,
            moment: said,
            made,
        };
        self.0.at(said, moment).0 as f64
    }
}
