//! The page to try many circles (`docs/circles.md`). It folds the presses as the audio thread does, and what it shows at a
//! sample is a function of that fold and the sample.

pub mod app;
pub mod pictures;
#[cfg(target_arch = "wasm32")]
mod script;
mod view;

#[cfg(target_arch = "wasm32")]
pub use hands::script::Keyboards;
#[cfg(target_arch = "wasm32")]
viewtree::export_element!(CirclesPage = app::Page);
