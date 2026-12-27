//! The looper's page. It decides, and writes the log; the audio thread follows what it posts.

pub mod app;
pub mod kept;
mod view;
pub mod watch;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(FlooperPage = app::Flooper);

/// [`watch::Watch`] for the page's script. It takes the numbers that the browser gives, and here they become times.
#[cfg(target_arch = "wasm32")]
mod script {
    use std::convert::Infallible;
    use std::num::NonZeroU32;

    use clocked::Crosses;
    use flooper::heard::Said;
    use flooper::keyboard::{Plugged, Told};
    use flooper::log::{Rate, Sample};
    use flooper::ring::{FILLS, Inks, Ring, WIDE};
    use prosopon::{Never, Thing};
    use scene::{Affine, Scene, Time};
    use wasm_bindgen::JsError;
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    pub struct Watch(crate::watch::Watch);

    #[wasm_bindgen]
    impl Watch {
        #[wasm_bindgen(constructor)]
        pub fn new(rate: u32) -> Result<Watch, JsError> {
            let rate = NonZeroU32::new(rate).ok_or_else(|| JsError::new("the rate is zero"))?;
            Ok(Watch(crate::watch::Watch::new(Rate(rate), Ring::default())))
        }

        /// The sample heard at `moment`, when the browser says that `heard` was at `said` and that the sound is made up to
        /// `made`. The two of the sound are in seconds from its sample 0, and the two moments in milliseconds.
        // A sound of 2^53 samples lasts six thousand years.
        #[allow(clippy::cast_precision_loss)]
        pub fn at(&mut self, heard: f64, said: f64, made: f64, moment: f64) -> f64 {
            let said = Said {
                heard: (Time::ZERO + said / 1e3, Time::ZERO + heard),
                made: Time::ZERO + made,
            };
            self.0.0.at(said, Time::ZERO + moment / 1e3).0 as f64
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

        /// The picture of the ring when `at` is heard, `wide` across, as [`Scene::fills`] writes it. The colours are those
        /// of [`Inks`].
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        pub fn ring(
            &self,
            at: f64,
            wide: f32,
            bar: u32,
            layer: u32,
            ground: u32,
            hand: u32,
        ) -> Vec<u32> {
            let mut scene = Scene::<Never, Infallible>::with_capacity(FILLS, 0);
            let k = wide / WIDE;
            let place = Affine::scale(k, k).then(Affine::translate(wide / 2.0, wide / 2.0));
            let inks = Inks {
                bar,
                layer,
                ground,
                hand,
            };
            let at = Sample(at as u64);
            self.0.0.ring().draw(&mut scene, place, inks, at);
            scene.fills()
        }
    }

    /// [`flooper::keyboard::Keyboards`] for the page's script, by the names that the browser gives the ports. What it answers is a
    /// list of [`Told`], as they cross to the audio thread.
    #[wasm_bindgen]
    #[derive(Default)]
    pub struct Keyboards(flooper::keyboard::Keyboards<String>);

    fn crossing(told: impl Iterator<Item = Told>) -> Vec<u8> {
        let bytes = told.flat_map(|told| {
            let mut bytes = [0; Told::LEN];
            told.depart(&mut bytes);
            bytes
        });
        bytes.collect()
    }

    #[wasm_bindgen]
    impl Keyboards {
        #[wasm_bindgen(constructor)]
        pub fn new() -> Keyboards {
            Keyboards::default()
        }

        /// Whether what `port` says is heard from now on, and was not before.
        pub fn plug(&mut self, port: String, name: &str) -> bool {
            self.0.plug(port, name) == Plugged::Plays
        }

        pub fn read(&mut self, port: &str, bytes: &[u8]) -> Vec<u8> {
            crossing(self.0.read(&port.to_owned(), bytes))
        }

        pub fn unplug(&mut self, port: &str) -> Vec<u8> {
            crossing(self.0.unplug(&port.to_owned()).into_iter())
        }

        pub fn let_go(&self) -> Vec<u8> {
            crossing(self.0.let_go())
        }
    }

    /// [`crate::kept::Copy`] for the page's script. What it answers is a thing with its name, for the device.
    #[wasm_bindgen]
    #[derive(Default)]
    pub struct Copy(crate::kept::Copy);

    #[wasm_bindgen]
    impl Copy {
        #[wasm_bindgen(constructor)]
        pub fn new() -> Copy {
            Copy::default()
        }

        pub fn next(&self) -> Copy {
            Copy(self.0.next())
        }

        pub fn piece(&mut self, samples: Vec<u8>) -> Option<String> {
            self.0.piece(samples)
        }

        pub fn pieces(&self) -> Option<String> {
            self.0.pieces()
        }

        pub fn head(&self, events: Vec<String>) -> Option<String> {
            self.0.head(events)
        }
    }

    /// [`crate::kept::Found`] for the page's script.
    #[wasm_bindgen]
    pub struct Found(crate::kept::Found);

    /// What `things` hold, a list of them as the device tells them.
    #[wasm_bindgen]
    pub fn found(things: &str) -> Result<Found, JsError> {
        let things: Vec<Thing> = prodrome_json::from_slice(things.as_bytes())
            .map_err(|fault| JsError::new(&fault.to_string()))?;
        Ok(Found(crate::kept::Found::of(&things)))
    }

    #[wasm_bindgen]
    impl Found {
        /// The names of the roots, as JSON.
        pub fn roots(&self) -> Option<String> {
            serde_json::to_string(&self.0.roots).ok()
        }

        pub fn copy(&self) -> Copy {
            Copy(self.0.copy.clone())
        }

        /// The greatest whole head with its pieces, as JSON.
        pub fn root(&self) -> Option<String> {
            serde_json::to_string(self.0.root.as_ref()?).ok()
        }

        /// What takes the place of a loop that was cleared, as JSON.
        pub fn over(&self) -> Option<String> {
            self.0.over.clone()
        }

        pub fn held(self) -> Option<Held> {
            self.0.held.map(Held)
        }
    }

    /// [`crate::kept::Held`] for the page's script.
    #[wasm_bindgen]
    pub struct Held(crate::kept::Held);

    #[wasm_bindgen]
    impl Held {
        #[wasm_bindgen(getter)]
        pub fn rate(&self) -> u32 {
            self.0.rate.hertz()
        }

        /// What the program opens with.
        pub fn events(&self) -> Vec<String> {
            self.0.log.prints()
        }

        pub fn watch(&self) -> Watch {
            Watch(crate::watch::Watch::new(self.0.rate, self.0.ring()))
        }

        /// The loop as the audio thread reads it.
        pub fn looped(&self) -> Vec<u8> {
            let mut bytes = vec![0; flooper::log::Loop::LEN];
            self.0.looped.depart(&mut bytes);
            bytes
        }

        pub fn places(&self) -> Vec<u32> {
            self.0.places()
        }

        pub fn samples(&self) -> Vec<u8> {
            self.0.samples.clone()
        }
    }
}
