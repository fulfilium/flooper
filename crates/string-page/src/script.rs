//! What the page's script has of the circuit: the module with the places that the driver reads, the record of a stroke, and
//! the pictures.

use circuits::numbers::Numbers;
use circuits::wasm::Compiled;
use strings::written::{Lone, given, numbers};
use strings::{Rate, Speed};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::signal::{Inks, Signal, Traces, WINDOWS, stroke, tick};
use crate::wires::{Wires, draw};
use crate::{KEY, OPENED, STRING};

#[wasm_bindgen]
pub struct Played {
    rate: Rate,
    /// What the audio thread plays.
    compiled: Compiled<Numbers, Lone>,
    /// The opened string, which is played once more for what is drawn. It takes the same record and keeps the same state.
    opened: Compiled<Numbers, Lone>,
    traces: Traces,
}

fn fault(fault: impl std::fmt::Display) -> JsError {
    JsError::new(&fault.to_string())
}

#[wasm_bindgen]
impl Played {
    #[wasm_bindgen(constructor)]
    pub fn new(rate: u32) -> Result<Played, JsError> {
        let rate = Rate::new(rate).ok_or_else(|| fault("no sound card has this rate"))?;
        let compiled = STRING.compile();
        let opened = OPENED.0.compile();
        Ok(Played {
            rate,
            traces: Traces::new(rate, &opened),
            compiled,
            opened,
        })
    }

    pub fn module(&self) -> Vec<u8> {
        self.compiled.bytes.clone()
    }

    /// The module of the opened string.
    #[wasm_bindgen(js_name = openedModule)]
    pub fn opened_module(&self) -> Vec<u8> {
        self.opened.bytes.clone()
    }

    #[wasm_bindgen(js_name = openedFreeFrom)]
    pub fn opened_free_from(&self) -> usize {
        self.opened.free
    }

    #[wasm_bindgen(js_name = openedGives)]
    pub fn opened_gives(&self) -> usize {
        self.opened.clocks[0].outputs.size
    }

    pub fn state(&self) -> Vec<u8> {
        self.compiled.state.clone()
    }

    /// Where in the module's memory the blocks may begin. JavaScript's `free` of a class is its destructor.
    #[wasm_bindgen(js_name = freeFrom)]
    pub fn free_from(&self) -> usize {
        self.compiled.free
    }

    /// The size of the record that goes in at a sample.
    pub fn takes(&self) -> usize {
        self.compiled.clocks[0].inputs.size
    }

    /// The size of the record that comes out.
    pub fn gives(&self) -> usize {
        self.compiled.clocks[0].outputs.size
    }

    /// Where in that record the sample to hear stands: it is the first output.
    pub fn heard(&self) -> usize {
        self.compiled.clocks[0]
            .outputs
            .rows
            .first()
            .map_or(0, |(_, at, _)| *at)
    }

    /// What goes in at a sample without a stroke.
    pub fn rest(&self) -> Vec<u8> {
        tick(&self.compiled, given(numbers(KEY, self.rate), None))
    }

    /// What goes in at the sample of a stroke. The velocity is as a MIDI keyboard says it.
    pub fn stroke(&self, velocity: u8) -> Vec<u8> {
        let given = stroke(self.rate, Speed::midi(velocity));
        tick(&self.compiled, given)
    }

    /// A stroke is heard from here on.
    pub fn begin(&mut self) {
        self.traces.begin();
    }

    /// What came out at the next samples.
    pub fn hear(&mut self, records: &[u8]) {
        self.traces.hear(records);
    }

    /// For how many samples a stroke is drawn: the longer window.
    pub fn drawn(&self) -> f64 {
        f64::from(self.rate.get()) * WINDOWS[1]
    }

    /// The value of each signal that was furthest from zero, a list of `Greatest` as JSON.
    pub fn greatest(&self) -> Result<String, JsError> {
        serde_json::to_string(&self.traces.greatest()).map_err(fault)
    }

    /// The picture of a signal for a canvas.
    pub fn signal(
        &self,
        props: &str,
        wide: f32,
        high: f32,
        ink: u32,
        zero: u32,
    ) -> Result<Vec<u32>, JsError> {
        let signal: Signal = serde_json::from_str(props).map_err(fault)?;
        Ok(self
            .traces
            .draw(signal, wide, high, Inks { signal: ink, zero }))
    }
}

/// The picture of the wires beside a line, for a canvas.
#[wasm_bindgen]
pub fn wires(props: &str, wide: f32, high: f32, ink: u32) -> Result<Vec<u32>, JsError> {
    let wires: Wires = serde_json::from_str(props).map_err(fault)?;
    Ok(draw(&wires, wide, high, ink))
}
