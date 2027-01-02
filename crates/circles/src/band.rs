//! A band that plays for the person, in the place of a microphone. Like a microphone it is a function of the clock, and
//! this one is known at every sample: drums, a bass, chords and a tune, one at a time, on the beat of the cycle.

use std::f32::consts::TAU;
use std::sync::LazyLock;

use flooper::tape::whole;

use crate::{RATE, Sample};

/// About how long a step of the band is, and how many make the bar that it plays before there is a cycle.
const STEP: Sample = RATE / 8;
const BAR: Sample = 16;

/// Whether the band plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Band,
    Nobody,
}

/// The steps of the band: so many in a turn that began at `origin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beat {
    origin: Sample,
    turn: Sample,
    steps: Sample,
}

impl Beat {
    /// Before there is a cycle.
    #[must_use]
    pub fn free(origin: Sample) -> Beat {
        Beat {
            origin,
            turn: BAR * STEP,
            steps: BAR,
        }
    }

    /// In quarters of the turn, so that what it plays is together with each part of the cycle.
    #[must_use]
    pub fn of(origin: Sample, turn: Sample) -> Beat {
        let fours = (turn + 2 * STEP) / (4 * STEP);
        Beat {
            origin,
            turn,
            steps: (4 * fours).max(1),
        }
    }

    fn at(self, step: Sample) -> Sample {
        self.origin + step * self.turn / self.steps
    }

    /// The last step that began by `n`.
    fn step(self, n: Sample) -> Sample {
        // A step begins at a rounded sample, so the next one may have begun too.
        let step = ((n - self.origin) * self.steps).div_euclid(self.turn);
        if self.at(step + 1) <= n {
            step + 1
        } else {
            step
        }
    }
}

/// The number of a part: each fourth one plays the same instrument, another way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Instrument {
    Drums,
    Bass,
    Chords,
    Tune,
}

impl Part {
    fn instrument(self) -> Instrument {
        match self.0 % 4 {
            0 => Instrument::Drums,
            1 => Instrument::Bass,
            2 => Instrument::Chords,
            _ => Instrument::Tune,
        }
    }

    #[must_use]
    pub fn words(self) -> &'static str {
        match self.instrument() {
            Instrument::Drums => "drums",
            Instrument::Bass => "a bass",
            Instrument::Chords => "chords",
            Instrument::Tune => "a tune",
        }
    }

    /// What begins at a step, counted from the start of the clock's turn.
    fn sound(self, beat: Beat, step: Sample) -> Option<Sound> {
        let way = Sample::from(self.0 / 4);
        let (turn, step) = (step.div_euclid(beat.steps), step.rem_euclid(beat.steps));
        // Each way of an instrument plays the same bar from another place of it.
        let place = usize::try_from((step + 6 * way) % BAR).ok()?;
        let note = |degrees: [u8; 16]| match degrees[place] {
            0 => None,
            degree => Some(usize::from(degree - 1)),
        };
        match self.instrument() {
            Instrument::Drums => match place {
                0 | 8 | 10 => Some(Sound::Kick),
                4 | 12 => Some(Sound::Snare),
                2 | 6 | 14 | 15 => Some(Sound::Hat),
                _ => None,
            },
            Instrument::Bass => {
                note([1, 0, 0, 1, 0, 0, 3, 0, 1, 0, 0, 4, 0, 0, 5, 0]).map(Sound::Bass)
            }
            Instrument::Chords => {
                note([1, 0, 0, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0]).map(Sound::Chord)
            }
            Instrument::Tune if turn % 2 == 0 => {
                note([5, 0, 4, 0, 3, 0, 0, 4, 0, 0, 5, 0, 6, 0, 0, 0]).map(Sound::Tune)
            }
            Instrument::Tune => {
                note([7, 0, 0, 6, 0, 0, 5, 0, 4, 0, 3, 0, 1, 0, 0, 0]).map(Sound::Tune)
            }
        }
    }
}

/// A sound that begins at a step. A number is a degree of the scale.
#[derive(Clone, Copy, Debug)]
enum Sound {
    Kick,
    Snare,
    Hat,
    Bass(usize),
    Chord(usize),
    Tune(usize),
}

/// The longest that a sound lasts.
const TAIL: Sample = RATE / 2;

/// How far a wave of this many hertz goes in a sample, where a whole turn of it is 2³².
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn pace(hertz: f64) -> u32 {
    (hertz / f64::from(48_000) * 4_294_967_296.0) as u32
}

/// A minor scale of five notes, from the A of 55 Hz up: any of them sound well together.
static SCALE: LazyLock<[u32; 20]> = LazyLock::new(|| {
    std::array::from_fn(|n| {
        let (octave, degree) = (n / 5, n % 5);
        let half_tones = f64::from([0_u8, 3, 5, 7, 10][degree]);
        #[allow(clippy::cast_precision_loss)]
        let octave = octave as f64;
        pace(55.0 * (octave + half_tones / 12.0).exp2())
    })
});

static SINE: LazyLock<[f32; 1024]> = LazyLock::new(|| {
    #[allow(clippy::cast_precision_loss)]
    std::array::from_fn(|n| (n as f32 / 1024.0 * TAU).sin())
});

fn sine(turns: u32) -> f32 {
    SINE[(turns >> 22) as usize]
}

fn noise(age: u32) -> f32 {
    let mixed = (age ^ 0x9e37).wrapping_mul(0x85eb_ca6b);
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(0xc2b2_ae35);
    #[allow(clippy::cast_precision_loss)]
    let noise = (mixed >> 16) as f32 / 32_768.0 - 1.0;
    noise
}

impl Sound {
    fn lasts(self) -> u32 {
        match self {
            Sound::Kick => 10_000,
            Sound::Snare => 7_000,
            Sound::Hat => 2_400,
            Sound::Bass(_) => 13_000,
            Sound::Chord(_) => 24_000,
            Sound::Tune(_) => 15_000,
        }
    }

    /// How loud it is so many samples after it began.
    fn loud(self, age: u32) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let (age, lasts) = (age as f32, self.lasts() as f32);
        let left = (1.0 - age / lasts).max(0.0);
        let begins = |samples: f32| (age / samples).min(1.0);
        match self {
            Sound::Kick => 0.34 * left * left * begins(40.0),
            Sound::Snare => 0.16 * left.powi(4) * begins(20.0),
            Sound::Hat => 0.08 * left.powi(4) * begins(10.0),
            Sound::Bass(_) => 0.26 * left * left * begins(200.0),
            Sound::Chord(_) => 0.20 * left * left * begins(900.0),
            Sound::Tune(_) => 0.16 * left.powi(3) * begins(150.0),
        }
    }

    fn sample(self, age: u32) -> f32 {
        let wave = |degree: usize| sine(SCALE[degree].wrapping_mul(age));
        let shape = match self {
            Sound::Kick => {
                // It falls to 48 Hz from above.
                #[allow(clippy::cast_precision_loss)]
                let left = (1.0 - age as f32 / 2_500.0).max(0.0);
                let fell = 1.6 * (1.0 - left * left * left);
                #[allow(clippy::cast_precision_loss)]
                let turns = age as f32 * 48.0 / 48_000.0 + fell;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                sine((turns.fract() * 4_294_967_296.0) as u32)
            }
            Sound::Snare => 0.7 * noise(age) + 0.3 * sine(pace(185.0).wrapping_mul(age)),
            Sound::Hat => noise(age),
            Sound::Bass(degree) => 0.8 * wave(degree) + 0.2 * wave(degree + 5),
            Sound::Chord(degree) => {
                (wave(degree + 10) + wave(degree + 11) + wave(degree + 13)) / 3.0
            }
            Sound::Tune(degree) => wave(degree + 10),
        };
        self.loud(age) * shape
    }
}

/// From `from` on, until the next one, this is played.
#[derive(Clone, Debug, PartialEq)]
struct Run {
    from: Sample,
    plays: Plays,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Plays {
    Nothing,
    Part(Part, Beat),
}

/// What is played at each sample of the clock.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub who: Who,
    /// Who plays next.
    part: Part,
    /// Their starts go up.
    runs: Vec<Run>,
}

impl Band {
    #[must_use]
    pub fn new(who: Who) -> Band {
        Band {
            who,
            part: Part(0),
            runs: vec![],
        }
    }

    /// From `from` on nothing else is as it was planned.
    fn run(&mut self, from: Sample, plays: Plays) {
        self.runs.retain(|run| run.from < from);
        self.runs.push(Run { from, plays });
    }

    /// The part that is next plays, if there is a band.
    pub fn play(&mut self, from: Sample, beat: Beat) {
        match self.who {
            Who::Band => self.run(from, Plays::Part(self.part, beat)),
            Who::Nobody => self.run(from, Plays::Nothing),
        }
    }

    /// Another part plays, because what was played is in a circle now.
    pub fn next(&mut self, from: Sample, beat: Beat) {
        self.part = Part(self.part.0 + 1);
        self.play(from, beat);
    }

    pub fn rest(&mut self, from: Sample) {
        self.run(from, Plays::Nothing);
    }

    /// The part that plays at `n`.
    #[must_use]
    pub fn playing(&self, n: Sample) -> Option<Part> {
        let run = self.runs.iter().rev().find(|run| run.from <= n)?;
        match run.plays {
            Plays::Nothing => None,
            Plays::Part(part, _) => Some(part),
        }
    }

    /// The sounds that are heard in some of the samples from `since` to `until`, each with its first sample.
    fn sounds(&self, since: Sample, until: Sample) -> impl Iterator<Item = (Sample, Sound)> {
        let after = self.runs.partition_point(|run| run.from < until);
        let ends = |n: usize| self.runs.get(n + 1).map_or(Sample::MAX, |run| run.from);
        self.runs[..after]
            .iter()
            .enumerate()
            .rev()
            .take_while(move |(n, _)| ends(*n).saturating_add(TAIL) > since)
            .filter_map(move |(n, run)| match run.plays {
                Plays::Nothing => None,
                Plays::Part(part, beat) => Some((run.from, ends(n), part, beat)),
            })
            .flat_map(move |(from, to, part, beat)| {
                let first = beat.step((since - TAIL).max(from) - 1) + 1;
                let last = beat.step(until.min(to) - 1);
                (first..=last)
                    .filter_map(move |step| Some((beat.at(step), part.sound(beat, step)?)))
            })
    }

    /// What is played at `n`.
    #[must_use]
    pub fn sample(&self, n: Sample) -> i32 {
        let heard = self.sounds(n, n + 1).filter_map(|(at, sound)| {
            let age = u32::try_from(n - at).ok()?;
            (age < sound.lasts()).then(|| sound.sample(age))
        });
        whole(heard.sum())
    }

    /// Calls `bar` with each sample from `since` to `until` at which something can be loudest, and how loud: where a
    /// sound begins, and each `apart` samples while it lasts.
    pub fn loud(
        &self,
        since: Sample,
        until: Sample,
        apart: Sample,
        mut bar: impl FnMut(Sample, f32),
    ) {
        for (at, sound) in self.sounds(since, until) {
            let ends = (at + Sample::from(sound.lasts())).min(until);
            // A little after its first sample, which is silent.
            let mut n = at + 200;
            while n < ends {
                if let Ok(age) = u32::try_from(n - at)
                    && n >= since
                {
                    bar(n, sound.loud(age));
                }
                n += apart.max(1);
            }
        }
    }
}
