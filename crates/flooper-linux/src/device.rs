//! The sound's way to the sound card: through JACK when a server answers, and through ALSA when none does. Both step the same
//! [`Sides`], and what the rest of the program hears of either is how it [`Stands`].

mod cards;
mod jack;
#[cfg(test)]
mod tests;

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use flooper::log::Late;

use self::jack::Refused;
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
pub enum Device {
    Jack(jack::Ports),
    Alsa(cards::Streams),
}

/// A device that was open and is gone.
#[derive(Clone, Copy)]
enum Lost {
    Jack,
    Alsa,
}

/// Why the program has no sound: neither way is open.
#[derive(Debug, thiserror::Error)]
#[error("{alsa} (and not through JACK: {jack})")]
pub struct NoSound {
    jack: Refused,
    alsa: cards::Error,
}

impl Device {
    pub fn open(sides: &Arc<Sides>) -> Result<Self, NoSound> {
        Self::jack(sides).or_else(|refused| Self::alsa(sides, refused))
    }

    fn jack(sides: &Arc<Sides>) -> Result<Self, Refused> {
        let ports = jack::open(sides)?;
        println!("The sound goes through JACK, which says how late it is.");
        Ok(Device::Jack(ports))
    }

    fn alsa(sides: &Arc<Sides>, jack: Refused) -> Result<Self, NoSound> {
        let streams = match cards::open(sides) {
            Ok(streams) => streams,
            Err(alsa) => return Err(NoSound { jack, alsa }),
        };
        println!("The sound goes through ALSA, which does not say how late it is ({jack}).");
        Ok(Device::Alsa(streams))
    }

    /// Opens a device in the place of the one that was lost. A JACK server that is gone, or that waits for its card to be
    /// plugged in, still has a claim to the card: with ALSA at it, the server would find it taken. So the program waits. A
    /// server that stays at another rate may share the card, as `PipeWire` does, and ALSA is tried.
    fn again(sides: &Arc<Sides>, lost: Lost) -> Option<Self> {
        match (Self::jack(sides), lost) {
            (Ok(device), _) => Some(device),
            (Err(Refused::NoServer | Refused::NoLoudspeaker | Refused::Client(_)), Lost::Jack) => {
                None
            }
            (Err(refused @ (Refused::NoLibrary | Refused::Rate(_))), Lost::Jack)
            | (Err(refused), Lost::Alsa) => Self::alsa(sides, refused).ok(),
        }
    }

    pub fn stands(&mut self) -> Stands {
        match self {
            Device::Jack(ports) => ports.stands(),
            Device::Alsa(streams) => streams.stands(),
        }
    }

    fn lost(self) -> Lost {
        match self {
            Device::Jack(_) => Lost::Jack,
            Device::Alsa(_) => Lost::Alsa,
        }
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
    let mut kept = Ok(device);
    let mut before = None;
    loop {
        let stands = kept.as_mut().map_or(Stands::Gone, Device::stands);
        if before.replace(stands) != Some(stands) {
            told(stands);
        }
        kept = match (kept, stands) {
            (Ok(device), Stands::Gone) => Err(device.lost()),
            (kept, _) => kept,
        };
        let wait = if kept.is_ok() { LOOK } else { AGAIN };
        match stopped.recv_timeout(wait) {
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
            Ok(never) => match never {},
        }
        kept = kept.or_else(|lost| Device::again(sides, lost).ok_or(lost));
    }
}
