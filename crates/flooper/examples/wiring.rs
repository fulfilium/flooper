//! Prints how the sound is wired, as its root describes itself: before it has run, and while a layer is recorded on a device that is
//! 1,850 samples late. With a file's name, the second is drawn into it as a graph for Graphviz. `docs/wiring.md` has both.
//!
//! `cargo run -p flooper --example wiring [wiring.dot]`

use std::fs;
use std::io;

use clocked::wiring::{Hears, Inside, Placed, Wire};
use clocked::{Delay, Machine, Wiring};
use flooper::log::{Late, Press, Pressed, Sample, Source};
use flooper::sound::Order;
use flooper::stepped::Driver;
use strings::Rate;

/// The nodes that a value is made of.
type Nodes = Vec<String>;

/// The parts with their frames, and the edges, which stand after all frames: one that is written in a frame takes both its ends in.
#[derive(Default)]
struct Graph {
    parts: Vec<String>,
    edges: Vec<String>,
}

/// Draws the parts of `wiring`, whose inputs come from `heard`, and answers where its output comes from. A part that stands for the
/// whole at its input has no frame of its own: `a` before `b` before `c` is one row, however the three are held.
fn draw(wiring: &Wiring, path: &str, heard: &[Nodes], graph: &mut Graph) -> Nodes {
    let Inside::Parts { parts, out, .. } = &wiring.inside else {
        return heard.concat();
    };
    let from = |wires: &[Wire], made: &[Nodes]| -> Nodes {
        let nodes = |wire: &Wire| match *wire {
            Wire::Input => heard.concat(),
            Wire::InputAt(place) => heard[place].clone(),
            Wire::Part(part) => made[part].clone(),
        };
        wires.iter().flat_map(nodes).collect()
    };
    let mut made: Vec<Nodes> = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        let Placed {
            name,
            hears,
            wiring,
        } = part;
        let heard: Vec<Nodes> = match hears {
            Hears::Same => heard.to_vec(),
            Hears::One(wires) => vec![from(wires, &made)],
            Hears::Each(places) => places.iter().map(|wires| from(wires, &made)).collect(),
        };
        let this = format!("{path}_{at}");
        made.push(match (&wiring.inside, hears) {
            (Inside::Part(_), _) => {
                let kind = wiring.name.split('<').next().unwrap_or_default();
                graph
                    .parts
                    .push(format!("{this} [label=\"{name}: {kind}\"]"));
                for (place, nodes) in heard.iter().enumerate() {
                    let look = match wiring.delay(Wire::InputAt(place)) {
                        Delay::After(0) => String::new(),
                        Delay::After(ticks) => format!("[style=bold label=\"after {ticks}\"]"),
                        Delay::Never => "[style=dashed label=never]".to_owned(),
                    };
                    for from in nodes {
                        graph.edges.push(format!("{from} -> {this} {look}"));
                    }
                }
                vec![this]
            }
            (Inside::Parts { .. }, Hears::Same) => draw(wiring, &this, &heard, graph),
            (Inside::Parts { .. }, Hears::One(_) | Hears::Each(_)) => {
                graph
                    .parts
                    .push(format!("subgraph cluster{this} {{ label=\"{name}\""));
                let out = draw(wiring, &this, &heard, graph);
                graph.parts.push("}".to_owned());
                out
            }
        });
    }
    from(out, &made)
}

fn main() -> io::Result<()> {
    let mut driver = Driver::new(Rate::new(48_000).expect("a rate"), 0);
    println!("{}\n", driver.sound.wiring());
    let source = Source::Microphone(Late::clamped(1_850));
    for (at, press) in [(0, Press::Record), (10_000, Press::Overdub)] {
        let at = Sample(at);
        let order = Order::Decided(Pressed { at, press, source });
        assert!(driver.send(order).is_ok(), "two orders fit");
    }
    for _ in 0..100 {
        driver.block(&[0.0; 128], &mut [0.0; 128]);
    }
    let wiring = driver.sound.wiring();
    println!("{wiring}");
    let Some(file) = std::env::args_os().nth(1) else {
        return Ok(());
    };
    let mut graph = Graph::default();
    for from in draw(&wiring, "part", &[], &mut graph) {
        graph.edges.push(format!("{from} -> out"));
    }
    let look = "digraph {
rankdir=LR fontname=sans
node [shape=box fontname=sans]
edge [fontname=sans fontsize=11]";
    let [parts, edges] = [graph.parts, graph.edges].map(|lines| lines.join("\n"));
    fs::write(
        file,
        format!("{look}\n{parts}\nout [shape=plaintext]\n{edges}\n}}\n"),
    )
}
