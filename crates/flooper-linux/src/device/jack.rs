//! The sound card through a JACK server, which on most desktops is `PipeWire`. The server calls the program once for each block,
//! with what the microphone heard and the place for what the loudspeaker plays, and says how late each of the two is.

use std::sync::Arc;

use clocked::Periodic;
use flooper::log::Late;
use jack::{
    AsyncClient, AudioIn, AudioOut, Client, ClientOptions, Control, Frames, LatencyType,
    NotificationHandler, Port, PortFlags, ProcessHandler, ProcessScope, Unowned,
};

use super::{Microphone, Stands};
use crate::clocks::Card;
use crate::sides::Sides;

/// Why the sound does not go through JACK.
#[derive(Debug, thiserror::Error)]
pub enum Refused {
    #[error("there is no JACK library")]
    NoLibrary,
    #[error("no JACK server answers")]
    NoServer,
    #[error("the JACK server runs at {0} Hz, and the looper at 48000 Hz")]
    Rate(Frames),
    #[error("the JACK server has no loudspeaker")]
    NoLoudspeaker,
    #[error("JACK: {0}")]
    Client(jack::Error),
}

impl From<jack::Error> for Refused {
    fn from(error: jack::Error) -> Self {
        match error {
            jack::Error::LibraryError(_) => Refused::NoLibrary,
            jack::Error::ClientError(_) => Refused::NoServer,
            error => Refused::Client(error),
        }
    }
}

/// The program's place at the server, while this is held.
pub struct Ports {
    client: AsyncClient<Hears, Steps>,
    microphone: Port<Unowned>,
    loudspeaker: Port<Unowned>,
    /// The ports of the card that ours were joined to.
    card: Vec<String>,
}

/// Joins the server, and the program's two ports to the first microphone and the first pair of loudspeakers it has. A person may
/// join them to others then, or to another program.
pub fn open(sides: &Arc<Sides>) -> Result<Ports, Refused> {
    let (client, _) = Client::new("flooper", ClientOptions::NO_START_SERVER)?;
    if client.sample_rate() != Card::RATE {
        return Err(Refused::Rate(client.sample_rate()));
    }
    let of_the_card = |way| client.ports(None, Some(FLOATS), PortFlags::IS_PHYSICAL | way);
    let microphones = of_the_card(PortFlags::IS_OUTPUT);
    let loudspeakers = of_the_card(PortFlags::IS_INPUT);
    if loudspeakers.is_empty() {
        return Err(Refused::NoLoudspeaker);
    }
    let heard = client.register_port("microphone", AudioIn::default())?;
    let played = client.register_port("loudspeaker", AudioOut::default())?;
    let (microphone, loudspeaker) = (heard.clone_unowned(), played.clone_unowned());
    let steps = Steps {
        sides: Arc::clone(sides),
        heard,
        played,
    };
    let client = client.activate_async(Hears(Arc::clone(sides)), steps)?;
    let mut card = Vec::new();
    for name in microphones.into_iter().take(1) {
        let ours = microphone.name()?;
        client.as_client().connect_ports_by_name(&name, &ours)?;
        card.push(name);
    }
    for name in loudspeakers.into_iter().take(2) {
        let ours = loudspeaker.name()?;
        client.as_client().connect_ports_by_name(&ours, &name)?;
        card.push(name);
    }
    Ok(Ports {
        client,
        microphone,
        loudspeaker,
        card,
    })
}

const FLOATS: &str = "32 bit float mono audio";

impl Ports {
    /// What is played now comes back after the way out and the way in, and the ports say how long each is.
    pub fn stands(&self) -> Stands {
        let server = self.client.as_client();
        // A person may join the program's ports to others, and the card's are still there then. A card that is pulled out takes
        // its ports along.
        let pulled = self
            .card
            .iter()
            .any(|name| server.port_by_name(name).is_none());
        // The looper has no other rate.
        if pulled || server.sample_rate() != Card::RATE {
            return Stands::Gone;
        }
        let way_in = self.microphone.get_latency_range(LatencyType::Capture);
        let way_out = self.loudspeaker.get_latency_range(LatencyType::Playback);
        // The ports of a server that is gone say nothing.
        match (self.microphone.connected_count(), way_in, way_out) {
            (Ok(0), Ok(_), Ok(_)) => Stands::Open(Microphone::Missing),
            (Ok(_), Ok((_, way_in)), Ok((_, way_out))) => Stands::Open(Microphone::There(
                Late::clamped(way_in.saturating_add(way_out)),
            )),
            _ => Stands::Gone,
        }
    }
}

/// What the server tells beside the blocks: that one came too late.
struct Hears(Arc<Sides>);

impl NotificationHandler for Hears {
    fn xrun(&mut self, _: &Client) -> Control {
        self.0.deadlines.ran_dry();
        Control::Continue
    }
}

struct Steps {
    sides: Arc<Sides>,
    heard: Port<AudioIn>,
    played: Port<AudioOut>,
}

impl ProcessHandler for Steps {
    fn process(&mut self, client: &Client, block: &ProcessScope) -> Control {
        let played = self.played.as_mut_slice(block);
        // The server may change its rate at any block. The loop waits where it is.
        if client.sample_rate() == Card::RATE {
            self.sides.both(self.heard.as_slice(block), played);
        } else {
            played.fill(0.0);
        }
        Control::Continue
    }
}
