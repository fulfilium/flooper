//! The sound card: an output stream that runs the looper and an input stream that carries the microphone to it, both at
//! 48 kHz. The two callbacks are two clocks, so the microphone crosses in a queue. A configuration the card cannot give is
//! refused here, once, before any stream is built.

use std::fmt;
use std::sync::Arc;

use clocked::{Queue, Runner, Write};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Device as Card_, SampleFormat, Stream, StreamConfig, SupportedBufferSize,
    SupportedStreamConfigRange,
};

use flooper::clocks::{Capture, Card, Deadlines, Device, RATE};
use flooper::sound::{MIC, Sound};

/// The block the stream asks for when the card allows a size, in samples.
const BLOCK: u32 = 256;

/// The most samples one run of the looper makes; a larger callback is made in parts.
const MOST: usize = 4096;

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
    _input: Stream,
    pub deadlines: Arc<Deadlines>,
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
                .try_with_sample_rate(RATE)
                .map(|config| StreamConfig {
                    channels: config.channels(),
                    sample_rate: RATE,
                    buffer_size,
                })
        })
        .ok_or(Error::NoStream(way))
}

/// Starts the looper on the default output device and its microphone on the default input device.
pub fn open(
    sound: Sound<Card<Device>>,
    card: Card<Device>,
    mic: Write<Capture, Queue<f32, MIC>>,
) -> Result<Streams, Error> {
    let host = cpal::default_host();
    let out: Card_ = host
        .default_output_device()
        .ok_or(Error::NoDevice(Way::Output))?;
    let input: Card_ = host
        .default_input_device()
        .ok_or(Error::NoDevice(Way::Input))?;
    let out_config = configuration(Way::Output, out.supported_output_configs()?)?;
    let in_config = configuration(Way::Input, input.supported_input_configs()?)?;

    let deadlines = card.deadlines();
    let ran_dry = Arc::clone(&deadlines);
    let counted = Arc::clone(&deadlines);
    let (mut sound, mut runner) = (sound, Runner::new(card));
    let channels = usize::from(out_config.channels);
    let mut mono = vec![0.0_f32; MOST].into_boxed_slice();
    let output = out.build_output_stream(
        out_config,
        move |data: &mut [f32], _| {
            for part in data.chunks_mut(channels * MOST) {
                let frames = part.len() / channels;
                counted.timed(frames, || {
                    runner.run(&mut sound, &[(); MOST][..frames], &mut mono[..frames]);
                });
                for (frame, &x) in part.chunks_exact_mut(channels).zip(&*mono) {
                    frame.fill(x);
                }
            }
        },
        move |error| {
            eprintln!("the output stream: {error}");
            if error.kind() == cpal::ErrorKind::Xrun {
                ran_dry.ran_dry();
            }
        },
        None,
    )?;

    let channels = usize::from(in_config.channels);
    let (mut mic, mut capture) = (mic, Runner::new(Capture));
    let input = input.build_input_stream(
        in_config,
        move |data: &[f32], _| {
            let frames = data.chunks_exact(channels);
            for (t, frame) in capture.block(frames.len()).into_iter().zip(frames) {
                // A full queue means the output side is behind; the sample is dropped, as a late one would be.
                let _ = mic.push(t, frame[0]);
            }
        },
        |error| eprintln!("the input stream: {error}"),
        None,
    )?;
    output.play()?;
    input.play()?;
    Ok(Streams {
        _output: output,
        _input: input,
        deadlines,
    })
}
