//! A canvas for the scene on the pixels of the window itself. It allocates nothing, so a frame does not.

use scene::{Affine, Canvas, Look, Point, Rect};
use typeset::Pixels;

use crate::paper::Paper;

/// Red, green and blue, and nothing in the highest byte, as a window's surface has them.
type Pixel = u32;

/// `under` with `over` on it: red, green and blue, multiplied by the alpha already, and the alpha. All are of 255.
fn on(under: Pixel, over: [u32; 4]) -> Pixel {
    let [red, green, blue, alpha] = over;
    let [_, r, g, b] = under.to_be_bytes().map(u32::from);
    let [r, g, b] = [(r, red), (g, green), (b, blue)]
        .map(|(under, over)| (over + (under * (255 - alpha) + 127) / 255).min(255));
    r << 16 | g << 8 | b
}

/// The numbers `n` for which `from + n * step` is at most `most` away from 0, as the first and the last.
fn span(from: f32, step: f32, most: f32) -> (f32, f32) {
    if step.abs() < 1e-6 {
        return if from.abs() <= most {
            (f32::NEG_INFINITY, f32::INFINITY)
        } else {
            (f32::INFINITY, f32::NEG_INFINITY)
        };
    }
    let (a, b) = ((-most - from) / step, (most - from) / step);
    (a.min(b), a.max(b))
}

/// The surface of a window, and how many of its pixels a point has.
pub struct Screen<'a> {
    pixels: &'a mut [Pixel],
    wide: usize,
    per_point: f32,
}

impl<'a> Screen<'a> {
    /// `pixels` row by row, each row of `wide`, and nothing drawn on them yet.
    pub fn new(pixels: &'a mut [Pixel], wide: usize, paper: Paper) -> Self {
        pixels.fill(paper.light.colours().surface >> 8);
        Self {
            pixels,
            wide,
            per_point: paper.per_point(),
        }
    }

    fn placed(&self, look: Look) -> Affine {
        look.to.then(Affine::scale(self.per_point, self.per_point))
    }
}

impl Canvas<Vec<Pixels>> for Screen<'_> {
    /// Each pixel takes as much of the colour as the shape covers of it, by how far its middle is from the shape's edge.
    // A pixel's place and a colour's part are small and not below 0.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    fn fill(&mut self, look: Look, rect: Rect, round: f32, rgba: u32) {
        let half = Point {
            x: rect.w / 2.0,
            y: rect.h / 2.0,
        };
        // From the middle of the rectangle to the pixels, and back.
        let to = Affine::translate(rect.x + half.x, rect.y + half.y).then(self.placed(look));
        let Some(back) = to.inverse() else {
            return;
        };
        let per_point = (to.a * to.d - to.b * to.c).abs().sqrt();
        let round = round.clamp(0.0, half.x.min(half.y));
        let [red, green, blue, alpha] = rgba.to_be_bytes().map(f32::from);
        // A shape that is thinner than a pixel covers no whole one.
        let most = (2.0 * per_point * half.x.min(half.y)).clamp(0.0, 1.0);
        let alpha = alpha / 255.0 * look.opacity.get() as f32 * most;

        // The furthest pixel that is covered a little is half a diagonal away.
        let edge = std::f32::consts::FRAC_1_SQRT_2 / per_point;
        let reach = to.b.abs() * half.x + to.d.abs() * half.y + 1.0;
        let rows = self.pixels.len() / self.wide;
        let first = (to.f - reach).max(0.0) as usize;
        let last = ((to.f + reach).max(0.0) as usize).min(rows);
        for (y, row) in self
            .pixels
            .chunks_exact_mut(self.wide)
            .enumerate()
            .take(last)
            .skip(first)
        {
            let start = back.apply(Point {
                x: 0.5,
                y: y as f32 + 0.5,
            });
            let across = span(start.x, back.a, half.x + edge);
            let along = span(start.y, back.b, half.y + edge);
            let from = across.0.max(along.0).max(0.0).ceil();
            let to = across.1.min(along.1).min(row.len() as f32 - 1.0).floor();
            if from > to {
                continue;
            }
            for (x, pixel) in row
                .iter_mut()
                .enumerate()
                .take(to as usize + 1)
                .skip(from as usize)
            {
                let step = x as f32;
                let over_x = (start.x + step * back.a).abs() - half.x + round;
                let over_y = (start.y + step * back.b).abs() - half.y + round;
                let (beyond_x, beyond_y) = (over_x.max(0.0), over_y.max(0.0));
                let corner = (beyond_x * beyond_x + beyond_y * beyond_y).sqrt();
                let outside = over_x.max(over_y).min(0.0) + corner - round;
                let part = alpha * (0.5 - outside * per_point).clamp(0.0, 1.0);
                let over = [red, green, blue, 255.0].map(|full| (full * part + 0.5) as u32);
                *pixel = on(*pixel, over);
            }
        }
    }

    /// A layer was typeset for these pixels, so it is laid on whole ones, upright and in its own size.
    // A place on a screen is a small number.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn layer(&mut self, look: Look, at: Point, pages: &Vec<Pixels>) {
        let at = self.placed(look).apply(at);
        let (left, top) = (
            at.x.round().max(0.0) as usize,
            at.y.round().max(0.0) as usize,
        );
        let opacity = (look.opacity.get() * 255.0).round() as u32;
        for page in pages {
            let rows = self.pixels.chunks_exact_mut(self.wide).skip(top);
            for (row, over) in rows.zip(page.rows()) {
                // Most of a layer is empty.
                let drawn = |(_, over): &(_, &[u8; 4])| over[3] > 0;
                for (pixel, over) in row.iter_mut().skip(left).zip(over).filter(drawn) {
                    let over = over.map(|part| (u32::from(part) * opacity + 127) / 255);
                    *pixel = on(*pixel, over);
                }
            }
        }
    }
}
