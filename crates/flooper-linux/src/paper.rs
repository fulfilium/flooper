//! What the picture is drawn on: the colours of the day or of the night, and how large a point is.

use components::look::{PLAIN, Theme, palette};

/// Whether the desktop is light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Light {
    Day,
    Night,
}

/// The colours of the window, `0xrrggbbaa`. They are those of Prosopon's plain look, whose `act` is what is added here and
/// whose ground stands on it. What is kept has the looper's own red, which `flooper.css` writes too.
pub struct Colours {
    pub ground: u32,
    pub ink: u32,
    pub note: u32,
    pub edge: u32,
    /// The ground of what is chosen among, and that of what is chosen.
    pub fill: u32,
    pub chosen: u32,
    /// What is being kept.
    pub keep: u32,
    pub on_keep: u32,
    /// What is being added, and the last layer.
    pub add: u32,
    pub on_add: u32,
}

impl Light {
    #[must_use]
    pub fn colours(self) -> Colours {
        let (theme, keep, on_keep) = match self {
            Light::Day => (Theme::Light, 0xb326_1eff, 0xffff_ffff),
            Light::Night => (Theme::Dark, 0xff8a_80ff, 0x2b0b_08ff),
        };
        let look = palette(&PLAIN, theme);
        Colours {
            ground: look.ground.rgba(),
            ink: look.ink.rgba(),
            note: look.note.rgba(),
            edge: look.edge.rgba(),
            fill: look.fill.rgba(),
            chosen: look.chosen.rgba(),
            keep,
            on_keep,
            add: look.act.rgba(),
            on_add: look.ground.rgba(),
        }
    }
}

/// `percent` of `colour`, and the rest of `other`.
#[must_use]
pub fn mixed(colour: u32, percent: u32, other: u32) -> u32 {
    let (a, b) = (colour.to_be_bytes(), other.to_be_bytes());
    let part =
        |n: usize| (u32::from(a[n]) * percent + u32::from(b[n]) * (100 - percent) + 50) / 100;
    part(0) << 24 | part(1) << 16 | part(2) << 8 | part(3)
}

/// The size of the window, in points: that of a phone, and as high as a small screen allows.
pub const SIZE: (f32, f32) = (390.0, 680.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Paper {
    pub light: Light,
    /// How many pixels the window is wide.
    pub wide: u32,
}

impl Paper {
    /// How many pixels a point has.
    // A window is narrower than 2^23 pixels.
    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn per_point(self) -> f32 {
        self.wide as f32 / SIZE.0
    }
}
