//! The diagram of a circuit: a box for each value that has a name in its equations and for each call, and a wire from box
//! to box. It shows what one tick works out, so a value of another clock than that of the outputs has no box. The boxes stand
//! in the order of the circuit's table, in which a tick is worked out, so a wire that goes back is one through a delay.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use circuits::numbers::Numbers;
use circuits::{Definition, Id};
use clocked::wiring::Delay;
use serde::{Deserialize, Serialize};

/// What a person sees of a circuit, or of a definition that it calls, without its numbers.
pub struct Diagram {
    pub name: String,
    /// Its own equations.
    pub text: String,
    pub boxes: Vec<Shown>,
    /// The box of each output.
    pub outputs: Vec<usize>,
    pub calls: Vec<Call>,
}

/// One box.
pub struct Shown {
    /// The layer of its definition that it shows.
    pub of: Id,
    pub name: String,
    pub stands: Stands,
    pub hears: Vec<Wire>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// The input with this number.
    Input(usize),
    /// An equation of this circuit.
    Here,
    /// An output of this one of the calls, which has a name in the equations.
    Output(usize),
    /// This one of the calls itself, which stands inside another equation.
    Call(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wire {
    /// The box that it comes from.
    pub from: usize,
    pub heard: Heard,
}

/// When a change at one end of a wire is heard at the other, at the earliest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Heard {
    AtOnce,
    Later,
}

/// A call, and the boxes round it that are the inputs and the outputs of its definition. One of them may have no box.
pub struct Call {
    pub diagram: Arc<Diagram>,
    pub inputs: Vec<Option<usize>>,
    pub outputs: Vec<Option<usize>>,
}

impl Diagram {
    #[must_use]
    pub fn of(definition: &Definition<Numbers>) -> Self {
        let clock = |id| definition.layer(id).clock;
        let clocks: Vec<_> = definition.outputs().map(|(id, _)| clock(id)).collect();
        let named = definition.names().into_iter();
        let named = named.filter(|(id, _)| clocks.contains(&clock(*id)));
        let mut shown: BTreeMap<Id, (String, Stands)> =
            named.map(|(id, name)| (id, (name, Stands::Here))).collect();
        for (at, (id, _)) in definition.inputs().enumerate() {
            if let Some((_, stands)) = shown.get_mut(&id) {
                *stands = Stands::Input(at);
            }
        }
        // The layers that someone hears.
        let layers = definition.layers();
        let heard: BTreeSet<Id> = layers.flat_map(|(id, _)| definition.parts(id)).collect();
        for (at, call) in definition.calls().iter().enumerate() {
            for id in call.outputs() {
                if let Some((_, stands)) = shown.get_mut(&id) {
                    *stands = Stands::Output(at);
                } else if heard.contains(&id) {
                    let name = call.definition.name().to_owned();
                    shown.insert(id, (name, Stands::Call(at)));
                }
            }
        }
        let places: BTreeMap<Id, usize> = shown.keys().copied().zip(0..).collect();
        let place = |id: Id| places.get(&id).copied();
        let boxes = shown.into_iter().map(|(id, (name, stands))| Shown {
            of: id,
            name,
            stands,
            hears: hears(definition, &places, id),
        });
        let calls = definition.calls().iter().map(|call| Call {
            diagram: Arc::new(Self::of(&call.definition)),
            inputs: call.inputs.iter().copied().map(place).collect(),
            outputs: call.outputs().map(place).collect(),
        });
        Self {
            name: definition.name().to_owned(),
            text: definition.equations(),
            boxes: boxes.collect(),
            outputs: definition.outputs().map(|(id, _)| places[&id]).collect(),
            calls: calls.collect(),
        }
    }
}

/// The boxes from which something reaches the layer `to` without going through another box, in their order.
fn hears(definition: &Definition<Numbers>, places: &BTreeMap<Id, usize>, to: Id) -> Vec<Wire> {
    let mut seen = BTreeSet::new();
    let mut from: BTreeMap<Id, Heard> = BTreeMap::new();
    let mut next = vec![(to, Heard::AtOnce)];
    while let Some((id, heard)) = next.pop() {
        for part in definition.parts(id) {
            // A delay has one part, so the way from a layer to one of its parts has a delay only if the layer is one.
            let heard = match definition.delay(part, id) {
                Delay::After(0) => heard,
                Delay::After(_) | Delay::Never => Heard::Later,
            };
            if places.contains_key(&part) {
                let first = from.entry(part).or_insert(heard);
                *first = heard.min(*first);
            } else if seen.insert((part, heard)) {
                next.push((part, heard));
            }
        }
    }
    from.into_iter()
        .map(|(id, heard)| Wire {
            from: places[&id],
            heard,
        })
        .collect()
}
