//! What the picture is drawn on: the colours of the day or of the night, and how large a point is.

/// Whether the desktop is light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Light {
    Day,
    Night,
}

/// The colours of the page, `0xrrggbbaa`, by their names there: the first six are of Prosopon's look, and the others of
/// the page's own style. The library tells its look as a style sheet alone, so they are written again here, and
/// `the_colours_are_the_page_s` compares them.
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
        match self {
            Light::Day => Colours {
                ground: 0xf2f3_f5ff,
                ink: 0x1f22_27ff,
                note: 0x4d50_55ff,
                edge: 0x7477_7dff,
                fill: 0xdde0_e5ff,
                chosen: 0xc8d6_f4ff,
                keep: 0xb326_1eff,
                on_keep: 0xffff_ffff,
                add: 0x1f4f_d8ff,
                on_add: 0xffff_ffff,
            },
            Light::Night => Colours {
                ground: 0x0c0d_0fff,
                ink: 0xe4e8_efff,
                note: 0xced1_d8ff,
                edge: 0xa5a8_aeff,
                fill: 0x282b_31ff,
                chosen: 0x2040_67ff,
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
