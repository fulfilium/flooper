//! The looper's page. It decides, and writes the log; the audio thread follows what it posts.

pub mod app;
pub mod ring;
mod view;
pub mod watch;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(FlooperPage = app::Flooper);

/// [`watch::Watch`] for the page's script. Moments are in milliseconds, and samples may lie between two.
#[cfg(target_arch = "wasm32")]
mod script {
    use std::num::NonZeroU32;

    use flooper::heard::Said;
    use flooper::log::{Rate, Sample};
    use wasm_bindgen::JsError;
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    pub struct Watch(crate::watch::Watch);

    #[wasm_bindgen]
    impl Watch {
        #[wasm_bindgen(constructor)]
        pub fn new(rate: u32) -> Result<Watch, JsError> {
            let rate = NonZeroU32::new(rate).ok_or_else(|| JsError::new("the rate is zero"))?;
            Ok(Watch(crate::watch::Watch::new(Rate(rate))))
        }

        /// The sample heard at `moment`, when the browser says that `heard` was at `said` and that it has made `made`.
        // A sound of 2^53 samples lasts six thousand years.
        #[allow(clippy::cast_precision_loss)]
        pub fn at(&mut self, heard: f64, said: f64, made: f64, moment: f64) -> f64 {
            let said = Said {
                heard,
                moment: said,
                made,
            };
            self.0.at(said, moment).0 as f64
        }

        pub fn follow(&mut self, order: &[u8]) {
            self.0.follow(order);
        }

        /// What is news, each as the frame of a stream that the program hears.
        pub fn hear(&mut self, reading: &[u8], missed: Option<u32>) -> Vec<String> {
            let news = self.0.hear(reading, missed).into_iter();
            news.filter_map(|news| serde_json::to_string(&news).ok())
                .collect()
        }

        /// The bars of the ring when `at` is heard: those of all the layers but the last, then those of the last.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        pub fn bars(&self, at: f64) -> Vec<f32> {
            let (under, last) = self.0.ring().bars(Sample(at as u64));
            under.into_iter().chain(last).collect()
        }

        /// How far round the hand is, from 0 to 1; nothing where nothing sounds.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        pub fn hand(&self, at: f64) -> Option<f64> {
            self.0.ring().hand(Sample(at as u64))
        }
    }
}
