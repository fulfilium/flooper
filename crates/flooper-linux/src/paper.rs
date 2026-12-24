//! What the picture is drawn on: the colours of the day or of the night, and how large a point is.

/// Whether the desktop is light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Light {
    Day,
    Night,
}

/// The colours of the page, `0xrrggbbaa`: those of its style (`web/page/flooper.css`), and those that it takes from
/// Prosopon's `tokens.css`.
pub struct Colours {
    pub surface: u32,
    pub ink: u32,
    pub muted: u32,
    pub rule: u32,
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
        match self {
            Light::Day => Colours {
                surface: 0xffff_ffff,
                ink: 0x1b1d_21ff,
                muted: 0x5d63_6dff,
                rule: 0x8a8f_98ff,
                keep: 0xb326_1eff,
                on_keep: 0xffff_ffff,
                add: 0x1f4f_d8ff,
                on_add: 0xffff_ffff,
            },
            Light::Night => Colours {
                surface: 0x1517_1aff,
                ink: 0xe8ea_edff,
                muted: 0xa0a6_b0ff,
                rule: 0x5d63_6dff,
                keep: 0xff8a_80ff,
                on_keep: 0x2b0b_08ff,
                add: 0x8fb0_ffff,
                on_add: 0x1018_20ff,
            },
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
