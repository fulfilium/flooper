//! The wires at the side of a diagram's lines. What a line gives runs along one track past all lines that hear it: at the
//! left where they hear it in the same sample, which is down the page, and at the right where they hear it later, which is
//! mostly up. Each line draws its own piece of every track, so a line can have any height.

use std::collections::BTreeMap;
use std::convert::Infallible;

use crate::diagram::Heard;
use prosopon::Never;
use scene::{Affine, Item, Rect, Scene};
use serde::{Deserialize, Serialize};

/// The space between a line and the innermost track, in pixels, which an arrowhead takes.
const INNER: f32 = 9.0;
/// Where on a line its wires come in and go out.
const ENTERS: f32 = 15.0;
const LEAVES: f32 = 25.0;

/// A piece of a track on one line.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    track: u8,
    /// Whether the track goes on to the line above, and to the line below.
    above: bool,
    below: bool,
    ends: Ends,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Ends {
    Passes,
    Leaves,
    Enters,
}

/// The pieces of one side, for each line, and how many tracks there are.
#[derive(Default)]
pub struct Side {
    pub lines: Vec<Vec<Piece>>,
    pub tracks: u8,
}

/// The wires that are heard so, among this many lines.
#[must_use]
pub fn side(lines: usize, wires: &[(usize, usize, Heard)], heard: Heard) -> Side {
    let mut runs: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (from, to, _) in wires.iter().filter(|(.., when)| *when == heard) {
        runs.entry(*from).or_default().push(*to);
    }
    let mut runs: Vec<(usize, usize, usize, Vec<usize>)> = runs
        .into_iter()
        .map(|(from, to)| {
            let first = to.iter().copied().fold(from, usize::min);
            let last = to.iter().copied().fold(from, usize::max);
            (first, last, from, to)
        })
        .collect();
    // The shortest is the innermost, so few wires cross.
    runs.sort_by_key(|(first, last, ..)| last - first);
    let mut side = Side {
        lines: vec![vec![]; lines],
        tracks: 0,
    };
    for (first, last, from, to) in runs {
        let run = first..=last;
        let taken = |track| {
            let mut pieces = side.lines[run.clone()].iter().flatten();
            pieces.any(|piece: &Piece| piece.track == track)
        };
        let track = (0..u8::MAX).find(|track| !taken(*track)).unwrap_or(0);
        side.tracks = side.tracks.max(track + 1);
        for line in run {
            let mut put = |ends| {
                side.lines[line].push(Piece {
                    track,
                    above: line > first,
                    below: line < last,
                    ends,
                });
            };
            match (line == from, to.contains(&line)) {
                (false, false) => put(Ends::Passes),
                (true, false) => put(Ends::Leaves),
                (false, true) => put(Ends::Enters),
                (true, true) => {
                    put(Ends::Leaves);
                    put(Ends::Enters);
                }
            }
        }
    }
    side
}

/// What the picture of one line's wires at one side is drawn from.
#[derive(Debug, Serialize, Deserialize)]
pub struct Wires {
    pub heard: Heard,
    pub tracks: u8,
    pub pieces: Vec<Piece>,
}

/// The pieces of one line, as [`Scene::fills`] writes them. The lines of the diagram are at the right of a left side, and
/// at the left of a right one.
#[must_use]
pub fn draw(wires: &Wires, wide: f32, high: f32, ink: u32) -> Vec<u32> {
    let (pieces, heard) = (&wires.pieces, wires.heard);
    let track = (wide - INNER) / f32::from(wires.tracks.max(1));
    let mut scene = Scene::<Never, Infallible>::with_capacity(4 * pieces.len(), 0);
    // Measured from the edge at the lines.
    let across = |near: f32, far: f32| match heard {
        Heard::AtOnce => (wide - far, far - near),
        Heard::Later => (near, far - near),
    };
    let mut fill = |to: Affine, (x, w): (f32, f32), y: f32, h: f32| {
        scene.items.push(Item::Fill {
            to,
            rect: Rect { x, y, w, h },
            round: 0.0,
            rgba: ink,
        });
    };
    let still = Affine::IDENTITY;
    for piece in pieces {
        let far = INNER + track * f32::from(piece.track);
        let at = match piece.ends {
            Ends::Passes => None,
            Ends::Leaves => Some(LEAVES),
            Ends::Enters => Some(ENTERS),
        };
        let top = if piece.above { 0.0 } else { at.unwrap_or(0.0) };
        // Where a line hears itself, the two ends meet.
        let foot = match (piece.below, piece.above, piece.ends) {
            (true, ..) => high,
            (false, false, Ends::Enters) => LEAVES,
            (false, ..) => at.unwrap_or(high),
        };
        fill(still, across(far, far + 1.0), top, (foot - top).max(1.0));
        if let Some(y) = at {
            fill(still, across(1.0, far + 1.0), y, 1.0);
        }
        if piece.ends == Ends::Enters {
            let point = match heard {
                Heard::AtOnce => wide - 1.0,
                Heard::Later => 1.0,
            };
            let back = match heard {
                Heard::AtOnce => 0.5,
                Heard::Later => 0.0,
            };
            for turn in [0.1, -0.1] {
                let to = Affine::turn(back + turn).then(Affine::translate(point, ENTERS + 0.5));
                fill(to, (0.0, 6.0), -0.6, 1.2);
            }
        }
    }
    scene.fills()
}
