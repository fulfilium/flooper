//! What the page's script has of the circuit: the module with the places that the driver reads, the record of a stroke, and
//! the pictures.

use circuits::wasm::{Blocks, Compiled};
use strings::{Rate, Speed};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::STRING;
use crate::signal::{Inks, Signal, Traces, WINDOWS, stroke};
use crate::wires::{Wires, draw};

#[wasm_bindgen]
pub struct Played {
    rate: Rate,
    module: Vec<u8>,
    state: Vec<u8>,
    free: usize,
    blocks: Blocks,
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
        let Compiled {
            bytes,
            state,
            free,
            clocks,
            ..
        } = STRING.compile();
        let [blocks] =
            <[Blocks; 1]>::try_from(clocks).map_err(|_| fault("the string has one clock"))?;
        Ok(Played {
            rate,
            module: bytes,
            state,
            free,
            traces: Traces::new(rate, &blocks.inputs, &blocks.outputs),
            blocks,
        })
    }

    pub fn module(&self) -> Vec<u8> {
        self.module.clone()
    }

    pub fn state(&self) -> Vec<u8> {
        self.state.clone()
    }

    /// Where in the module's memory the blocks may begin. JavaScript's `free` of a class is its destructor.
    #[wasm_bindgen(js_name = freeFrom)]
    pub fn free_from(&self) -> usize {
        self.free
    }

    /// The size of the record that goes in at a sample.
    pub fn takes(&self) -> usize {
        self.blocks.inputs.size
    }

    /// The size of the record that comes out.
    pub fn gives(&self) -> usize {
        self.blocks.outputs.size
    }

    /// Where in that record the sample to hear stands: it is the first output.
    pub fn heard(&self) -> usize {
        self.blocks.outputs.rows.first().map_or(0, |(_, at)| *at)
    }

    /// What goes in at a sample without a stroke.
    pub fn rest(&self) -> Vec<u8> {
        self.traces.rest().to_vec()
    }

    /// What goes in at the sample of a stroke. The velocity is as a MIDI keyboard says it.
    pub fn stroke(&self, velocity: u8) -> Vec<u8> {
        let given = stroke(self.rate, Speed::midi(velocity));
        strings::record::written(&given, &self.blocks.inputs)
    }

    /// A stroke is heard from here on, and this went in at its sample.
    pub fn begin(&mut self, act: Vec<u8>) {
        self.traces.begin(act);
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
