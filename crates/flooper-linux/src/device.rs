//! The sound's way to the sound card. It steps the [`Sides`], and what the rest of the program hears of it is how it
//! [`Stands`].

mod cards;

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use flooper::log::Late;

pub use self::cards::Error;
use crate::sides::Sides;

/// How often an open device is asked how it stands.
const LOOK: Duration = Duration::from_millis(100);

/// How long to wait before trying again to open one.
const AGAIN: Duration = Duration::from_secs(1);

/// How the program and the sound card stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    Open(Microphone),
    /// The card or the server went away, and nothing steps the sound.
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Microphone {
    /// It hears what is played with the loudspeaker this much later.
    There(Late),
    Missing,
}

/// An open device. It plays and hears for as long as this is held.
pub struct Device(cards::Streams);

impl Device {
    pub fn open(sides: &Arc<Sides>) -> Result<Self, Error> {
        cards::open(sides).map(Device)
    }

    pub fn stands(&mut self) -> Stands {
        self.0.stands()
    }
}

/// Looks after `device` until the other end of `stopped` is dropped, and opens another when it goes. `told` hears how it stands,
/// now and at each change.
pub fn keep(
    sides: &Arc<Sides>,
    device: Device,
    stopped: &Receiver<Infallible>,
    told: impl Fn(Stands),
) {
    let mut kept = Some(device);
    let mut before = None;
    loop {
        let stands = kept.as_mut().map_or(Stands::Gone, Device::stands);
        if before.replace(stands) != Some(stands) {
            told(stands);
        }
        kept = kept.filter(|_| stands != Stands::Gone);
        let wait = if kept.is_some() { LOOK } else { AGAIN };
        match stopped.recv_timeout(wait) {
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
            Ok(never) => match never {},
        }
        kept = kept.or_else(|| Device::open(sides).ok());
    }
}
