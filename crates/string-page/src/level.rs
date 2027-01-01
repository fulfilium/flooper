//! A definition as the page shows it: the circuit itself, or one that is called on the way to `hammer/power/exp`.

use std::sync::Arc;

use circuits::numbers::Numbers;
use circuits::{Definition, Inside};

use strings::written::{Rings, WORDS, Words};

use crate::Written;
use crate::diagram::{Diagram, Heard, Stands};
use crate::signal::{Shape, Signal};

/// Where the person is. The address holds it, so the way back of the browser is the way back here.
#[derive(Clone)]
pub struct Place {
    /// The names of the calls that were opened, the last one innermost.
    pub names: Vec<String>,
    pub level: Level,
}

#[derive(Clone)]
pub struct Level {
    pub diagram: Arc<Diagram>,
    /// Which value of the opened circuit each of its layers is.
    inside: Inside,
    rings: Rings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// A number that no stroke changes.
    Still,
    Drawn(Signal),
}

/// One line of a diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Box(usize),
    /// A call. Its outputs that have a name of their own stand on the lines under it.
    Call(usize),
}

impl Place {
    /// The place that an address names, `#hammer/power`, as far as there is one.
    #[must_use]
    pub fn read(hash: &str, rings: Rings) -> Self {
        let mut place = Self {
            names: vec![],
            level: Written::of(rings).level.clone(),
        };
        for name in hash.trim_start_matches('#').split('/') {
            let calls = &place.level.diagram.calls;
            let Some(at) = calls.iter().position(|call| call.diagram.name == name) else {
                break;
            };
            place.level = place.level.open(at);
            place.names.push(name.to_owned());
        }
        place
    }

    /// The address of the definition behind the call of `name` here.
    #[must_use]
    pub fn beyond(&self, name: &str) -> String {
        let names: Vec<&str> = self
            .names
            .iter()
            .map(String::as_str)
            .chain([name])
            .collect();
        format!("#{}", names.join("/"))
    }
}

impl Level {
    pub(crate) fn of(rings: Rings, circuit: &Definition<Numbers>, inside: &Inside) -> Self {
        Level {
            diagram: Arc::new(Diagram::of(circuit)),
            inside: inside.clone(),
            rings,
        }
    }

    /// What stands behind the call `at`.
    fn open(&self, at: usize) -> Level {
        Level {
            diagram: self.diagram.calls[at].diagram.clone(),
            inside: self.inside.calls()[at].clone(),
            rings: self.rings,
        }
    }

    fn box_seen(&self, at: usize) -> Seen {
        let layer = self.inside.values()[&self.diagram.boxes[at].of];
        let signals = &Written::of(self.rings).signals;
        signals
            .get(&layer)
            .map_or(Seen::Still, |signal| Seen::Drawn(*signal))
    }

    /// The numbers that no stroke changes, and the names of what hears them.
    pub fn still(&self) -> impl Iterator<Item = (Line, Vec<&str>)> {
        let still = self.diagram.boxes.iter().enumerate();
        let still = still.filter(|(at, _)| self.box_seen(*at) == Seen::Still);
        still.map(|(at, _)| {
            let mut hears: Vec<&str> = vec![];
            for to in &self.diagram.boxes {
                if to.hears.iter().any(|wire| wire.from == at) {
                    let name = match to.stands {
                        Stands::Call(call) | Stands::Output(call) => {
                            &self.diagram.calls[call].diagram.name
                        }
                        Stands::Input(_) | Stands::Here => &to.name,
                    };
                    if !hears.contains(&name.as_str()) {
                        hears.push(name);
                    }
                }
            }
            (Line::Box(at), hears)
        })
    }

    /// The lines of all but the numbers that stay the same, in the order in which a sample is worked out.
    #[must_use]
    pub fn lines(&self) -> Vec<Line> {
        let mut lines = vec![];
        for (at, shown) in self.diagram.boxes.iter().enumerate() {
            match (self.box_seen(at), shown.stands) {
                (Seen::Still, _) => {}
                (Seen::Drawn(_), Stands::Call(call)) => lines.push(Line::Call(call)),
                (Seen::Drawn(_), Stands::Output(call)) => {
                    if !lines.contains(&Line::Call(call)) {
                        lines.push(Line::Call(call));
                    }
                    lines.push(Line::Box(at));
                }
                (Seen::Drawn(_), Stands::Input(_) | Stands::Here) => {
                    lines.push(Line::Box(at));
                }
            }
        }
        lines
    }

    /// The signal that a line draws: none for one that never changes, and none for a call whose value has no line of its
    /// own, because its outputs have.
    #[must_use]
    pub fn signal(&self, line: Line) -> Option<Signal> {
        let at = match line {
            Line::Box(at) => at,
            Line::Call(call) => {
                let mut boxes = self.diagram.boxes.iter();
                boxes.position(|shown| shown.stands == Stands::Call(call))?
            }
        };
        match self.box_seen(at) {
            Seen::Drawn(signal) => Some(signal),
            Seen::Still => None,
        }
    }

    #[must_use]
    pub fn name(&self, line: Line) -> &str {
        match line {
            Line::Box(at) => &self.diagram.boxes[at].name,
            Line::Call(call) => &self.diagram.calls[call].diagram.name,
        }
    }

    /// Whether a stroke has a signal to draw here.
    #[must_use]
    pub fn draws(&self) -> bool {
        let mut boxes = 0..self.diagram.boxes.len();
        boxes.any(|at| self.box_seen(at) != Seen::Still)
    }

    /// Whether a picture here has gaps, where a number that must be above 0 is not.
    #[must_use]
    pub fn gaps(&self) -> bool {
        let above = &Written::of(self.rings).above;
        let mut layers = self.inside.values().values();
        layers.any(|layer| above.contains_key(layer))
    }

    /// Whether a picture here has a row for each partial.
    #[must_use]
    pub fn partials(&self) -> bool {
        let lines = self.lines().into_iter();
        let mut signals = lines.filter_map(|line| self.signal(line));
        signals.any(|signal| matches!(signal.shape(), Shape::Partials))
    }

    /// What this definition is, in words.
    #[must_use]
    pub fn is(&self) -> &'static str {
        words(&self.diagram.name).map_or("", |words| words.is)
    }

    /// What a line is, in words.
    #[must_use]
    pub fn word(&self, line: Line) -> &'static str {
        let word = match line {
            Line::Call(call) => words(&self.diagram.calls[call].diagram.name).map(|words| words.is),
            // The value of a call that has no name of its own is told as the call.
            Line::Box(at) => match self.diagram.boxes[at].stands {
                Stands::Call(call) => return self.word(Line::Call(call)),
                Stands::Output(_) | Stands::Input(_) | Stands::Here => self.told(at),
            },
        };
        word.unwrap_or_default()
    }

    /// The words of a name. One that goes into a call or comes out of it under the same name has the words it has there.
    fn told(&self, at: usize) -> Option<&'static str> {
        let name = &self.diagram.boxes[at].name;
        named(&self.diagram.name, name).or_else(|| {
            let mut calls = self.diagram.calls.iter();
            calls.find_map(|call| {
                let mut ends = call.inputs.iter().chain(&call.outputs);
                let there = ends.any(|end| *end == Some(at));
                there.then(|| named(&call.diagram.name, name)).flatten()
            })
        })
    }

    /// The wires between lines, as `(from, to, heard)`. Those from what never changes are left out.
    #[must_use]
    pub fn wires(&self, lines: &[Line]) -> Vec<(usize, usize, Heard)> {
        let place = |line: Line| lines.iter().position(|other| *other == line);
        let mut wires = vec![];
        for (at, shown) in self.diagram.boxes.iter().enumerate() {
            let to = match shown.stands {
                Stands::Call(call) | Stands::Output(call) => Line::Call(call),
                Stands::Input(_) | Stands::Here => Line::Box(at),
            };
            for wire in &shown.hears {
                let from = match self.diagram.boxes[wire.from].stands {
                    Stands::Call(call) => Line::Call(call),
                    Stands::Output(_) | Stands::Input(_) | Stands::Here => Line::Box(wire.from),
                };
                if let (Some(from), Some(to)) = (place(from), place(to)) {
                    wires.push((from, to, wire.heard));
                }
            }
        }
        wires.sort_unstable();
        // Of two ways between the same lines, the one through no delay comes first.
        wires.dedup_by_key(|(from, to, _)| (*from, *to));
        wires
    }
}

fn words(definition: &str) -> Option<&'static Words> {
    WORDS.iter().find(|words| words.definition == definition)
}

fn named(definition: &str, name: &str) -> Option<&'static str> {
    let mut names = words(definition)?.names.iter();
    names.find(|(own, _)| *own == name).map(|(_, word)| *word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_has_its_words() {
        fn look(level: &Level) {
            let Diagram {
                name, boxes, calls, ..
            } = &*level.diagram;
            let words = words(name).expect("each definition has them");
            for (at, shown) in boxes.iter().enumerate() {
                let own = matches!(shown.stands, Stands::Call(_));
                assert!(own || level.told(at).is_some(), "{name}: {}", shown.name);
            }
            for (line, _) in level.still() {
                assert!(!level.word(line).is_empty(), "{name}: {}", level.name(line));
            }
            for (told, _) in words.names {
                let there = boxes.iter().any(|shown| shown.name == *told);
                assert!(there, "{name} has no {told}");
            }
            for at in 0..calls.len() {
                look(&level.open(at));
            }
        }
        look(&Written::of(Rings::On).level);
    }
}
