//! A circuit of numbers with its diagram: a box for each value that has a name and for each call, and a wire from box to
//! box. The boxes stand in the order of the circuit's table, in which a tick is worked out, so a wire that goes back is one
//! through a delay.

mod record;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;
use std::sync::Arc;

use circuits::numbers::{Circuit, Numbers, Sheet, Signal};
use circuits::{Faces, Id, Kind, On, Values};
use clocked::Clock;
use clocked::wiring::Delay;

pub use record::{Flat, Row, rows, written};

/// A circuit, and what stands behind each call in it. `circuits` keeps the calls and the names of what is inside to itself,
/// so they are noted as they are written: `docs/what-was-missing.md` asks for the reading that makes this a function of the
/// circuit alone.
pub struct Written<F: Faces<Numbers>> {
    pub circuit: Circuit<F>,
    pub diagram: Arc<Diagram>,
}

/// The sheet on which the body of a [`Written`] writes.
#[derive(Clone, Copy)]
pub struct Paper<'p, 'c> {
    sheet: Sheet<'p>,
    noted: &'c Noted,
}

#[derive(Default)]
struct Noted {
    names: RefCell<Vec<(Id, &'static str)>>,
    calls: RefCell<Vec<Called>>,
}

struct Called {
    outputs: Vec<Id>,
    diagram: Arc<Diagram>,
}

/// What a person sees of a circuit without its numbers.
pub struct Diagram {
    pub name: String,
    /// The equations, without those of the definitions that are called.
    pub text: String,
    /// What each name in the equations is. A name that says nothing of its own here is that of a definition that is called.
    pub words: Vec<(&'static str, &'static str)>,
    pub boxes: Vec<Shown>,
    pub calls: Vec<Call>,
}

/// Each name of a definition, and what it is in plain English.
pub type Words = &'static [(&'static str, &'static str)];

/// One box.
pub struct Shown {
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
    /// What this one of the calls gives.
    Call(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wire {
    /// The box that it comes from.
    pub from: usize,
    pub heard: Heard,
}

/// When a change at one end of a wire is heard at the other, at the earliest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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

impl<'p> Deref for Paper<'p, '_> {
    type Target = Sheet<'p>;

    fn deref(&self) -> &Sheet<'p> {
        &self.sheet
    }
}

/// `named! { p; let push = force * second; }`: the variable gets a name in the text and a box in the diagram, on the paper
/// `p`.
#[macro_export]
macro_rules! named {
    ($paper:expr; $(let $name:ident = $signal:expr;)+) => {
        $(let $name = $paper.named(stringify!($name), $signal);)+
    };
}

impl<'p> Paper<'p, '_> {
    /// The same signal, by this name. [`named!`] says the name of a variable once.
    #[must_use]
    pub fn named<C: Clock, K: Kind<Numbers>, const N: usize>(
        self,
        name: &'static str,
        signal: Signal<'p, C, K, N>,
    ) -> Signal<'p, C, K, N> {
        let id = <[K; N]>::ports::<C>(&signal).id();
        self.noted.names.borrow_mut().push((id, name));
        signal.named(name)
    }

    pub fn call<C: Clock, I: Values<Numbers>, O: Values<Numbers>>(
        self,
        definition: &Written<On<C, I, O>>,
        inputs: I::Signals<'p, C>,
    ) -> O::Signals<'p, C> {
        let outputs = self.sheet.call(&definition.circuit, inputs);
        let ids = RefCell::new(vec![]);
        O::moved(&O::ports::<C>(&outputs), &|id| {
            ids.borrow_mut().push(id);
            id
        });
        self.noted.calls.borrow_mut().push(Called {
            outputs: ids.into_inner(),
            diagram: definition.diagram.clone(),
        });
        outputs
    }
}

impl<F: Faces<Numbers>> Written<F> {
    /// As [`Circuit::new`], with a [`Paper`] that calls what is itself written.
    pub fn new(
        name: &str,
        words: Words,
        names: F::Names,
        body: impl for<'p, 'c> FnOnce(Paper<'p, 'c>, F::Inputs<'p>) -> F::Outputs<'p>,
    ) -> Self {
        let noted = Noted::default();
        let circuit = Circuit::<F>::new(name, names, |sheet, inputs| {
            let noted = &noted;
            body(Paper { sheet, noted }, inputs)
        });
        let diagram = Arc::new(Diagram::of(name, words, &circuit, noted));
        Self { circuit, diagram }
    }
}

impl Diagram {
    fn of<F: Faces<Numbers>>(name: &str, words: Words, circuit: &Circuit<F>, noted: Noted) -> Self {
        let calls = noted.calls.into_inner();
        let inputs: Vec<Id> = circuit.inputs().map(|(id, _)| id).collect();
        // The layers that someone hears.
        let heard: BTreeSet<Id> = circuit
            .layers()
            .flat_map(|(id, _)| circuit.parts(id))
            .collect();
        // The first name of a layer stands, as in the text.
        let mut names: BTreeMap<Id, String> = BTreeMap::new();
        let noted = noted.names.into_inner().into_iter();
        for (id, name) in circuit.inputs().chain(noted).chain(circuit.outputs()) {
            names.entry(id).or_insert_with(|| name.to_owned());
        }
        let mut called = BTreeMap::new();
        for (at, call) in calls.iter().enumerate() {
            for id in &call.outputs {
                called.insert(*id, at);
                if heard.contains(id) {
                    let name = || call.diagram.name.clone();
                    names.entry(*id).or_insert_with(name);
                }
            }
        }
        let places: BTreeMap<Id, usize> = names.keys().copied().zip(0..).collect();
        let boxes = names.into_iter().map(|(id, name)| Shown {
            name,
            stands: match (
                inputs.iter().position(|input| *input == id),
                called.get(&id),
            ) {
                (Some(input), _) => Stands::Input(input),
                (None, Some(call)) => Stands::Call(*call),
                (None, None) => Stands::Here,
            },
            hears: hears(circuit, &places, id),
        });
        let boxes: Vec<Shown> = boxes.collect();
        let own = words.iter().copied();
        let theirs = calls
            .iter()
            .flat_map(|call| call.diagram.words.iter().copied());
        let theirs = theirs.filter(|(name, _)| {
            words.iter().all(|(own, _)| own != name)
                && boxes.iter().any(|shown| shown.name == *name)
        });
        let words = own.chain(theirs).collect();
        let place = |id: Id| places.get(&id).copied();
        let calls = calls.into_iter().map(|call| Call {
            // An output of a call has as its parts what goes into the call.
            inputs: circuit
                .parts(call.outputs[0])
                .into_iter()
                .map(place)
                .collect(),
            outputs: call.outputs.into_iter().map(place).collect(),
            diagram: call.diagram,
        });
        Self {
            name: name.to_owned(),
            // An empty line stands between two definitions, and the circuit's own is the first.
            text: circuit
                .to_string()
                .split("\n\n")
                .next()
                .unwrap_or_default()
                .trim_end()
                .to_owned(),
            words,
            boxes,
            calls: calls.collect(),
        }
    }

    /// The box whose name this is.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<usize> {
        self.boxes.iter().position(|shown| shown.name == name)
    }
}

/// The boxes from which something reaches the layer `to` without going through another box, in their order.
fn hears<F: Faces<Numbers>>(
    circuit: &Circuit<F>,
    places: &BTreeMap<Id, usize>,
    to: Id,
) -> Vec<Wire> {
    let mut seen = BTreeSet::new();
    let mut from: BTreeMap<Id, Heard> = BTreeMap::new();
    let mut next = vec![(to, Heard::AtOnce)];
    while let Some((id, heard)) = next.pop() {
        for part in circuit.parts(id) {
            // A delay has one part, so the way from a layer to one of its parts has a delay only if the layer is one.
            let heard = match circuit.delay(part, id) {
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
