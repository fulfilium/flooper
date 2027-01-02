//! The sound card through ALSA: an output stream that runs the looper and an input stream that carries the microphone to it,
//! both at 48 kHz. The two callbacks are two clocks, so the microphone crosses in a queue. A configuration the card cannot
//! give is refused here, once, before any stream is built.

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use clocked::Periodic;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Device, ErrorKind, SampleFormat, Stream, StreamConfig, SupportedBufferSize,
    SupportedStreamConfigRange,
};
use flooper::log::Late;

use super::{Microphone, Stands};
use crate::clocks::Card;
use crate::sides::{MOST, Sides};

/// The block the stream asks for when the card allows a size, in samples.
const BLOCK: u32 = 256;

#[derive(Clone, Copy, Debug)]
pub enum Way {
    Input,
    Output,
}

impl fmt::Display for Way {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Way::Input => "input",
            Way::Output => "output",
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the sound card has no {0} device")]
    NoDevice(Way),
    #[error("the {0} device has no stream of 32-bit floats at 48000 Hz")]
    NoStream(Way),
    #[error(transparent)]
    Card(#[from] cpal::Error),
}

/// The two streams, running while this is held.
pub struct Streams {
    _output: Stream,
    input: Option<Stream>,
    /// The stream whose device went away.
    gone: Receiver<Way>,
}

impl Streams {
    pub fn stands(&mut self) -> Stands {
        for way in self.gone.try_iter() {
            match way {
                Way::Output => return Stands::Gone,
                Way::Input => self.input = None,
            }
        }
        Stands::Open(match self.input {
            Some(_) => Microphone::There(Late::NONE),
            None => Microphone::Missing,
        })
    }
}

/// Reports what goes wrong with a stream, and tells `gone` when its device went away.
fn reported(way: Way, sides: &Arc<Sides>, gone: Sender<Way>) -> impl FnMut(cpal::Error) + use<> {
    let sides = Arc::clone(sides);
    move |error| {
        eprintln!("the {way} stream: {error}");
        match (error.kind(), way) {
            (ErrorKind::Xrun, Way::Output) => sides.deadlines.ran_dry(),
            (ErrorKind::DeviceNotAvailable, _) => {
                // Who no longer listens has closed the streams.
                let _ = gone.send(way);
            }
            _ => {}
        }
    }
}

/// The configuration of the first stream of `device` that has 32-bit floats at 48 kHz.
fn configuration(
    way: Way,
    configs: impl Iterator<Item = SupportedStreamConfigRange>,
) -> Result<StreamConfig, Error> {
    configs
        .filter(|config| config.sample_format() == SampleFormat::F32)
        .find_map(|config| {
            let buffer_size = match *config.buffer_size() {
                SupportedBufferSize::Range { min, max } if (min..=max).contains(&BLOCK) => {
                    BufferSize::Fixed(BLOCK)
                }
                SupportedBufferSize::Range { .. } | SupportedBufferSize::Unknown => {
                    BufferSize::Default
                }
            };
            config
                .try_with_sample_rate(Card::RATE)
                .map(|config| StreamConfig {
                    channels: config.channels(),
                    sample_rate: Card::RATE,
                    buffer_size,
                })
        })
        .ok_or(Error::NoStream(way))
}

/// Starts the looper on the default output device and its microphone on the default input device. The strings need no
/// microphone, so the looper runs without one.
pub fn open(sides: &Arc<Sides>) -> Result<Streams, Error> {
    let out: Device = cpal::default_host()
        .default_output_device()
        .ok_or(Error::NoDevice(Way::Output))?;
    sides.begin();
    let (goes, gone) = channel();
    let config = configuration(Way::Output, out.supported_output_configs()?)?;
    let player = Arc::clone(sides);
    let channels = usize::from(config.channels);
    let mut mono = vec![0.0_f32; MOST].into_boxed_slice();
    let output = out.build_output_stream(
        config,
        move |data: &mut [f32], _| {
            for part in data.chunks_mut(channels * MOST) {
                let mono = &mut mono[..part.len() / channels];
                player.play(mono);
                for (frame, &x) in part.chunks_exact_mut(channels).zip(&*mono) {
                    frame.fill(x);
                }
            }
        },
        reported(Way::Output, sides, goes.clone()),
        None,
    )?;
    output.play()?;
    let input = listen(sides, goes)
        .inspect_err(|error| eprintln!("flooper: {error}"))
        .ok();
    Ok(Streams {
        _output: output,
        input,
        gone,
    })
}

/// Starts the microphone.
fn listen(sides: &Arc<Sides>, goes: Sender<Way>) -> Result<Stream, Error> {
    let input: Device = cpal::default_host()
        .default_input_device()
        .ok_or(Error::NoDevice(Way::Input))?;
    let config = configuration(Way::Input, input.supported_input_configs()?)?;
    let channels = usize::from(config.channels);
    let ear = Arc::clone(sides);
    let input = input.build_input_stream(
        config,
        move |data: &[f32], _| {
            ear.hear(data.chunks_exact(channels).map(|frame| frame[0]));
        },
        reported(Way::Input, sides, goes),
        None,
    )?;
    input.play()?;
    Ok(input)
}
