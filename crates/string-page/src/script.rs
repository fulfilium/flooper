//! What the page's script has of the circuit: the module with the places that the driver reads, the record of a stroke, and
//! the pictures.

use circuits::numbers::Numbers;
use circuits::wasm::Compiled;
use strings::written::{Sound, Tuning};
use strings::{Rate, Share, Speed};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

use strings::written::Rings;

use crate::signal::{Field, Inks, Signal, Traces, WINDOWS, across};
use crate::wires::{Wires, draw};
use crate::{KEY, OneKey, Written};

#[wasm_bindgen]
pub struct Played {
    rate: Rate,
    /// What the audio thread plays, in each form. All have the same records.
    compiled: [Compiled<Numbers, OneKey>; Rings::ALL.len()],
    /// The opened circuits, which are played once more for what is drawn. Each takes the same record and keeps the same state.
    opened: [Compiled<Numbers, OneKey>; Rings::ALL.len()],
    traces: Traces,
}

fn fault(fault: impl std::fmt::Display) -> JsError {
    JsError::new(&fault.to_string())
}

impl Played {
    /// What goes in at a sample: the speed of a hammer that is thrown at it, or zero.
    fn record(&self, strike: f64) -> Vec<u8> {
        let mut record = vec![0; self.takes()];
        self.compiled[0].write::<Sound, _>([strike], &mut record);
        record
    }
}

#[wasm_bindgen]
impl Played {
    #[wasm_bindgen(constructor)]
    pub fn new(rate: u32) -> Result<Played, JsError> {
        let rate = Rate::new(rate).ok_or_else(|| fault("no sound card has this rate"))?;
        let compiled = Rings::ALL.map(|rings| Written::of(rings).circuit.compile());
        let opened = Rings::ALL.map(|rings| Written::of(rings).opened.0.compile());
        Ok(Played {
            rate,
            traces: Traces::new(rate, &opened[0]),
            compiled,
            opened,
        })
    }

    /// How many forms there are. Below, `form` is the number of one.
    pub fn forms(&self) -> usize {
        Rings::ALL.len()
    }

    pub fn module(&self, form: usize) -> Vec<u8> {
        self.compiled[form].bytes.clone()
    }

    /// The module of the opened circuit.
    #[wasm_bindgen(js_name = openedModule)]
    pub fn opened_module(&self, form: usize) -> Vec<u8> {
        self.opened[form].bytes.clone()
    }

    #[wasm_bindgen(js_name = openedFreeFrom)]
    pub fn opened_free_from(&self, form: usize) -> usize {
        self.opened[form].free
    }

    #[wasm_bindgen(js_name = openedGives)]
    pub fn opened_gives(&self) -> usize {
        self.opened[0].clocks[0].outputs.size
    }

    /// How many bytes of the module's memory, from the first on, are what the circuit remembers.
    pub fn remembers(&self) -> usize {
        self.compiled[0].state.len()
    }

    /// What goes from the state of the form `old` into that of the form `new` when it takes its place, in threes: where it
    /// stands in the one, where in the other, and how many bytes.
    pub fn rows(&self, old: usize, new: usize) -> Vec<usize> {
        let [old, new] = [old, new].map(|form| Written::of(Rings::ALL[form]));
        let rows = new.after(old).rows().into_iter();
        rows.flat_map(|(from, to)| [from.start, to.start, from.len()])
            .collect()
    }

    /// What goes in once, before the first sample: the numbers of the strings and the hammer.
    pub fn numbers(&self) -> Vec<u8> {
        let mut record = vec![0; self.compiled[0].clocks[1].inputs.size];
        // The page's one key is held, so no damper lies on it.
        let numbers = *KEY.tuner(self.rate, [true], Share::NONE).numbers();
        self.compiled[0].write::<Tuning, _>(numbers, &mut record);
        record
    }

    /// Where in the module's memory the blocks may begin. JavaScript's `free` of a class is its destructor.
    #[wasm_bindgen(js_name = freeFrom)]
    pub fn free_from(&self, form: usize) -> usize {
        self.compiled[form].free
    }

    /// The size of the record that goes in at a sample.
    pub fn takes(&self) -> usize {
        self.compiled[0].clocks[0].inputs.size
    }

    /// The size of the record that comes out.
    pub fn gives(&self) -> usize {
        self.compiled[0].clocks[0].outputs.size
    }

    /// Where in that record the sample to hear stands: it is the first output.
    pub fn heard(&self) -> usize {
        self.compiled[0].clocks[0]
            .outputs
            .rows
            .first()
            .map_or(0, |(_, at, _)| *at)
    }

    /// What goes in at a sample without a stroke.
    pub fn rest(&self) -> Vec<u8> {
        self.record(0.0)
    }

    /// What goes in at the sample of a stroke. The velocity is as a MIDI keyboard says it.
    pub fn stroke(&self, velocity: u8) -> Vec<u8> {
        self.record(f64::from(Speed::midi(velocity).get()))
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

    /// The picture of a signal of few values for a canvas.
    pub fn lines(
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
            .lines(signal, wide, high, Inks { signal: ink, zero }))
    }

    /// Another text than before when the picture of a signal of all partials has changed.
    pub fn version(&self, props: &str, wide: u16) -> Result<String, JsError> {
        Ok(self.traces.version(self.field(props)?, wide))
    }

    /// The picture of a signal of all partials, as `ImageData` takes it.
    pub fn pixels(&self, props: &str, wide: u16) -> Result<Vec<u8>, JsError> {
        Ok(self.field(props)?.pixels(wide))
    }

    /// How many pixels that picture is wide.
    pub fn across(&self, wide: u16) -> usize {
        across(wide)
    }
}

impl Played {
    fn field(&self, props: &str) -> Result<&Field, JsError> {
        let signal: Signal = serde_json::from_str(props).map_err(fault)?;
        let field = self.traces.field(signal);
        field.ok_or_else(|| fault("this signal is no field of partials"))
    }
}

/// The picture of the wires beside a line, for a canvas.
#[wasm_bindgen]
pub fn wires(props: &str, wide: f32, high: f32, ink: u32) -> Result<Vec<u32>, JsError> {
    let wires: Wires = serde_json::from_str(props).map_err(fault)?;
    Ok(draw(&wires, wide, high, ink))
}
