//! The sound card: an output stream that runs the looper and an input stream that carries the microphone to it, both at
//! 48 kHz. The two callbacks are two clocks, so the microphone crosses in a queue. A configuration the card cannot give is
//! refused here, once, before any stream is built.

use std::fmt;
use std::sync::Arc;

use clocked::{Latest, Periodic, Queue, Runner, Write};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Device, SampleFormat, Stream, StreamConfig, SupportedBufferSize,
    SupportedStreamConfigRange,
};

use crate::clocks::{Blocks, Capture, Card, Deadlines};
use crate::keyboards::Beat;
use flooper::log::Sample;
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
    /// The microphone, or why there is none.
    pub input: Result<Stream, Error>,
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
/// microphone, so the looper runs without one. `beat` is told when each block begins.
pub fn open(
    mut sound: Sound<Card>,
    mic: Write<Capture, Queue<f32, MIC>>,
    mut beat: Write<Blocks, Latest<Beat>>,
) -> Result<Streams, Error> {
    let out: Device = cpal::default_host()
        .default_output_device()
        .ok_or(Error::NoDevice(Way::Output))?;
    let config = configuration(Way::Output, out.supported_output_configs()?)?;
    let deadlines = Arc::<Deadlines>::default();
    let ran_dry = Arc::clone(&deadlines);
    let counted = Arc::clone(&deadlines);
    let channels = usize::from(config.channels);
    let (mut runner, mut blocks) = (Runner::new(Card), Runner::new(Blocks));
    let mut mono = vec![0.0_f32; MOST].into_boxed_slice();
    let mut made = 0;
    let output = out.build_output_stream(
        config,
        move |data: &mut [f32], _| {
            for part in data.chunks_mut(channels * MOST) {
                let mono = &mut mono[..part.len() / channels];
                made += mono.len() as u64;
                beat.put(blocks.tick(), Beat::now(Sample(made), mono.len()));
                counted.timed(mono.len(), || {
                    runner.run(&mut sound, &[(); MOST][..mono.len()], mono);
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
    output.play()?;
    Ok(Streams {
        _output: output,
        input: listen(mic),
        deadlines,
    })
}

/// Starts the microphone.
fn listen(mut mic: Write<Capture, Queue<f32, MIC>>) -> Result<Stream, Error> {
    let input: Device = cpal::default_host()
        .default_input_device()
        .ok_or(Error::NoDevice(Way::Input))?;
    let config = configuration(Way::Input, input.supported_input_configs()?)?;
    let channels = usize::from(config.channels);
    let mut capture = Runner::new(Capture);
    let input = input.build_input_stream(
        config,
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
    input.play()?;
    Ok(input)
}
