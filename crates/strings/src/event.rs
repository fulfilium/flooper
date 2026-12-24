//! What a hand does to a string. Each value can only be made valid, so the instrument refuses nothing.

/// A key of the 88, counted from the lowest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(u8);

impl Key {
    pub const COUNT: usize = 88;
    /// The number that MIDI gives the lowest key, A0.
    const LOWEST: u8 = 21;

    /// The key of a MIDI note number, if this keyboard has it.
    #[must_use]
    pub fn midi(number: u8) -> Option<Self> {
        let key = number.checked_sub(Self::LOWEST)?;
        (usize::from(key) < Self::COUNT).then_some(Self(key))
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (Self::LOWEST..).map_while(Self::midi)
    }

    #[must_use]
    pub fn number(self) -> u8 {
        self.0 + Self::LOWEST
    }

    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// One of the sixteen hands that a string can hear: a channel of MIDI has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finger(u8);

impl Finger {
    pub const COUNT: usize = 16;
    pub const ALL: [Self; Self::COUNT] = {
        let mut all = [Self(0); Self::COUNT];
        let mut n = 0;
        while n < all.len() {
            all[n].0 = n as u8;
            n += 1;
        }
        all
    };

    #[must_use]
    pub fn new(finger: u8) -> Option<Self> {
        (usize::from(finger) < Self::COUNT).then_some(Self(finger))
    }

    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// The number in `[least, most]` that is nearest to `x`, which is `least` for what is no number.
fn within(x: f32, least: f32, most: f32) -> f32 {
    if x > least { x.min(most) } else { least }
}

/// A part of a whole, in `[0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share(f32);

impl Share {
    pub const NONE: Self = Self(0.0);
    pub const ALL: Self = Self(1.0);

    #[must_use]
    pub fn new(share: f32) -> Option<Self> {
        (0.0..=1.0).contains(&share).then_some(Self(share))
    }

    /// The share that comes nearest to `share`.
    #[must_use]
    pub fn nearest(share: f32) -> Self {
        Self(within(share, 0.0, 1.0))
    }

    #[must_use]
    pub fn get(self) -> f32 {
        self.0
    }
}

/// How fast a hammer flies, in metres a second. A pianist plays from 0.3 to 6.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speed(f32);

impl Speed {
    pub const GREATEST: f32 = 8.0;

    #[must_use]
    pub fn new(metres_a_second: f32) -> Option<Self> {
        (metres_a_second > 0.0 && metres_a_second <= Self::GREATEST)
            .then_some(Self(metres_a_second))
    }

    /// The speed that a computer-controlled grand gives the hammer for a MIDI velocity: `velocity = 52 + 25 log2(speed)`, from 0.24 to 8
    /// metres a second (Goebl and Bresin, J. Acoust. Soc. Am. 114, 2003, note 11, for a Bösendorfer SE).
    #[must_use]
    pub fn midi(velocity: u8) -> Self {
        // The same on every machine, which a logarithm of the system's library is not.
        let speed = crate::math::power(2.0, (f64::from(velocity.min(127)) - 52.0) / 25.0);
        Self((speed as f32).min(Self::GREATEST))
    }

    #[must_use]
    pub fn get(self) -> f32 {
        self.0
    }
}

/// What the hammer does when a key goes down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hammer {
    /// The key went down too slowly to throw it.
    Stays,
    Flies(Speed),
}

/// A change of the tension, said as the change of pitch of a string without stiffness, in semitones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend(f32);

impl Bend {
    pub const NONE: Self = Self(0.0);
    /// What MPE lets a channel be set to.
    pub const GREATEST: f32 = 96.0;

    #[must_use]
    pub fn semitones(by: f32) -> Option<Self> {
        (by.abs() <= Self::GREATEST).then_some(Self(by))
    }

    /// The bend that comes nearest to `by` semitones.
    #[must_use]
    pub fn nearest(by: f32) -> Self {
        Self(within(by, -Self::GREATEST, Self::GREATEST))
    }

    #[must_use]
    pub fn get(self) -> f32 {
        self.0
    }
}

/// A place on a string, as a part of its length from the end that is near the keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place(f32);

impl Place {
    /// Nearer to the end no finger fits, and the half is the middle.
    pub const RANGE: std::ops::RangeInclusive<f32> = 0.02..=0.5;

    #[must_use]
    pub fn new(part: f32) -> Option<Self> {
        Self::RANGE.contains(&part).then_some(Self(part))
    }

    /// The place that comes nearest to `part`.
    #[must_use]
    pub fn nearest(part: f32) -> Self {
        Self(within(part, *Self::RANGE.start(), *Self::RANGE.end()))
    }

    #[must_use]
    pub fn get(self) -> f32 {
        self.0
    }
}

/// Where a finger lies on the string that it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// Where the maker of the instrument put the hammer.
    Hammer,
    At(Place),
}

/// What happens at one sample. `Bend`, `Press` and `Slide` are remembered for the finger, also while it holds nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The damper leaves the strings of `key`, and `finger` holds them from now on, also when another one did.
    Down {
        key: Key,
        finger: Finger,
        hammer: Hammer,
    },
    /// The finger leaves the key. `slowness` is how much longer than at once the damper takes to fall, up to a tenth of a second.
    Up {
        key: Key,
        finger: Finger,
        slowness: Share,
    },
    /// The finger leaves all keys that it holds, at once.
    LetGo(Finger),
    /// The tension of the strings that the finger holds.
    Bend { finger: Finger, by: Bend },
    /// How deep the finger presses after the strike: the weight and the speed of a bow.
    Press { finger: Finger, depth: Share },
    /// The place where the finger's bow rubs and its next hammer strikes.
    Slide { finger: Finger, to: Touch },
    /// The tension of all strings.
    BendAll(Bend),
    /// How far the pedal lifts the dampers.
    Pedal(Share),
}
