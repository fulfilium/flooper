//! A pixel font for the panel's labels: the capitals those labels use, each a 5 by 7 grid of squares. Typst sets text
//! for the other applications; this stands in for it until the window can use it.

use scene::{Rect, Typeset};

/// Each lit pixel is this many points wide and high.
const PIXEL: f32 = 2.0;

/// The width of a glyph and the space after it, in points.
pub const ADVANCE: f32 = 6.0 * PIXEL;

/// The rows of `c`, top to bottom, the leftmost of five columns the highest bit. A character with no glyph is a space.
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
        'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        _ => [0; 7],
    }
}

/// Sets a line as one square for each lit pixel of its glyphs.
pub struct Pixels;

impl Typeset for Pixels {
    type Content = &'static str;
    type Layer = Vec<Rect>;
    #[allow(clippy::cast_precision_loss)]
    fn typeset(&mut self, line: &'static str) -> Vec<Rect> {
        let mut squares = Vec::new();
        for (n, c) in line.chars().enumerate() {
            for (row, bits) in glyph(c).into_iter().enumerate() {
                for column in 0..5_u8 {
                    if bits >> (4 - column) & 1 == 1 {
                        squares.push(Rect {
                            x: ADVANCE * n as f32 + PIXEL * f32::from(column),
                            y: PIXEL * row as f32,
                            w: PIXEL,
                            h: PIXEL,
                        });
                    }
                }
            }
        }
        squares
    }
}
