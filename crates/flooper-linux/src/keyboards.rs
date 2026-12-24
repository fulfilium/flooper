//! The MIDI keyboards, by the sequencer of ALSA: those that are there and those that are plugged in later. Another program's
//! port reaches the looper when a person joins the two (`aconnect`).

use std::thread;
use std::time::{Duration, Instant};

use alsa::seq::{
    Addr, ClientIter, Connect, EventType, MidiEvent, PortCap, PortIter, PortSubscribe, PortType,
    Seq,
};
use alsa::{Direction, Result};
use clocked::{Full, Latest, Queue, Read, Runner, Write};
use flooper::keyboard::{Keyboards, Line, Plugged, Sent, Told, WAITING};
use flooper::log::Sample;

use crate::clocks::{Hands, RATE};

/// What the audio thread says when it begins a block.
#[derive(Clone, Copy, Debug)]
pub struct Beat {
    pub moment: Instant,
    /// The first sample of the block after it.
    pub next: Sample,
    /// How many samples the block has.
    pub long: u32,
}

impl Beat {
    /// Before the first block.
    #[must_use]
    pub fn start() -> Self {
        Self {
            moment: Instant::now(),
            next: Sample(0),
            long: 0,
        }
    }

    /// The sample at which something acts that happened at `moment`: as long after it as a block lasts, wherever in the block
    /// the moment was. So what is played evenly sounds evenly. When the sound is held up, it acts as soon as the sound goes on.
    // It is below the length of a block.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    #[must_use]
    pub fn sample(self, moment: Instant) -> Sample {
        let after = moment.saturating_duration_since(self.moment).as_secs_f64();
        let after = (after * f64::from(RATE.hertz())).min(f64::from(self.long));
        Sample(self.next.0 + after as u64)
    }
}

/// How long to wait when the audio thread takes no messages, before trying again. None may be lost: it could be the end of a note.
const AGAIN: Duration = Duration::from_millis(1);

/// The ends of the buffers to the audio thread.
pub struct Ends {
    pub sent: Write<Hands, Queue<Sent, WAITING>>,
    pub beat: Read<Hands, Latest<Beat>>,
}

impl Ends {
    fn send(&mut self, clock: &mut Runner<Hands>, moment: Instant, told: Told) {
        let at = self.beat.read(clock.tick()).sample(moment);
        let mut sent = Sent { at, told };
        while let Err(Full(back)) = self.sent.push(clock.tick(), sent) {
            sent = back;
            thread::sleep(AGAIN);
        }
    }
}

/// Listens to `port` if the keys of a keyboard are heard there: it is a device, and may be listened to.
fn join(keyboards: &mut Keyboards<Addr>, seq: &Seq, port: Addr, ours: Addr) -> Result<()> {
    let info = seq.get_any_port_info(port)?;
    let heard = PortCap::READ | PortCap::SUBS_READ;
    if !info.get_capability().contains(heard) || !info.get_type().contains(PortType::HARDWARE) {
        return Ok(());
    }
    let name = name(seq, port);
    match keyboards.plug(port, &name) {
        Plugged::Plays => {
            println!("a keyboard: {name}");
            match subscribe(seq, port, ours) {
                // It is joined already, by a person or by us.
                Err(error) if error.errno() == libc::EBUSY => Ok(()),
                Err(error) => {
                    // It has said nothing yet.
                    keyboards.unplug(&port);
                    Err(error)
                }
                Ok(()) => Ok(()),
            }
        }
        Plugged::TooMany => {
            println!("{name} is not heard: {} keyboards play", Line::COUNT);
            Ok(())
        }
        Plugged::Known | Plugged::Beside => Ok(()),
    }
}

/// Listens to all that are there.
fn join_all(keyboards: &mut Keyboards<Addr>, seq: &Seq, ours: Addr) {
    for client in ClientIter::new(seq) {
        for port in PortIter::new(seq, client.get_client()) {
            report(join(keyboards, seq, port.addr(), ours));
        }
    }
}

fn subscribe(seq: &Seq, sender: Addr, dest: Addr) -> Result<()> {
    let joined = PortSubscribe::empty()?;
    joined.set_sender(sender);
    joined.set_dest(dest);
    seq.subscribe_port(&joined)
}

/// Listens to the keyboards on a thread of its own, until the program ends.
pub fn listen(mut ends: Ends) -> Result<()> {
    let seq = Seq::open(None, Some(Direction::Capture), false)?;
    seq.set_client_name(c"flooper")?;
    let port = seq.create_simple_port(
        c"keyboards",
        PortCap::WRITE | PortCap::SUBS_WRITE,
        PortType::MIDI_GENERIC | PortType::APPLICATION,
    )?;
    let ours = Addr {
        client: seq.client_id()?,
        port,
    };
    // Before the ports are listed, so that none is missed between the two.
    subscribe(&seq, Addr::system_announce(), ours)?;
    thread::spawn(move || {
        let mut clock = Runner::new(Hands);
        report(hear(&seq, ours, |moment, told| {
            ends.send(&mut clock, moment, told);
        }));
    });
    Ok(())
}

/// What goes wrong with one keyboard does not end the others.
fn report(result: Result<()>) {
    if let Err(error) = result {
        eprintln!("the keyboards: {error}");
    }
}

/// Gives what each keyboard says to `tell`, with the moment at which it came. It ends with the sequencer.
fn hear(seq: &Seq, ours: Addr, mut tell: impl FnMut(Instant, Told)) -> Result<()> {
    let decoder = MidiEvent::new(0)?;
    decoder.enable_running_status(false);
    let mut keyboards = Keyboards::default();
    join_all(&mut keyboards, seq, ours);
    let mut input = seq.input();
    loop {
        let mut event = match input.event_input() {
            Ok(event) => event,
            Err(error) => {
                let now = Instant::now();
                keyboards.clear().for_each(|told| tell(now, told));
                // The sequencer had no room for some events. One may have been the end of a note, or a keyboard that came or went.
                if error.errno() == libc::ENOSPC {
                    join_all(&mut keyboards, seq, ours);
                    continue;
                }
                return Err(error);
            }
        };
        let now = Instant::now();
        match event.get_type() {
            EventType::PortStart => {
                if let Some(port) = event.get_data() {
                    report(join(&mut keyboards, seq, port, ours));
                }
            }
            EventType::PortExit => {
                let gone = event.get_data().and_then(|port| keyboards.unplug(&port));
                if let Some(told) = gone {
                    tell(now, told);
                }
            }
            // A person took the two apart.
            EventType::PortUnsubscribed => {
                let parted = event
                    .get_data()
                    .filter(|joined: &Connect| joined.dest == ours);
                let gone = parted.and_then(|joined| keyboards.unplug(&joined.sender));
                if let Some(told) = gone {
                    tell(now, told);
                }
            }
            _ => {
                let port = event.get_source();
                let mut bytes = [0; 12];
                // What has no bytes in MIDI is not for us.
                let Ok(len) = decoder.decode(&mut bytes, &mut event) else {
                    continue;
                };
                // A person joined it.
                if !keyboards.has(&port) {
                    keyboards.plug(port, &name(seq, port));
                }
                keyboards
                    .read(&port, &bytes[..len])
                    .for_each(|told| tell(now, told));
            }
        }
    }
}

/// The names of a port and of its device; none when it has gone already.
fn name(seq: &Seq, port: Addr) -> String {
    let client = seq.get_any_client_info(port.client);
    let device = client.and_then(|client| client.get_name().map(str::to_owned));
    let info = seq.get_any_port_info(port);
    let port = info.and_then(|info| info.get_name().map(str::to_owned));
    format!(
        "{} {}",
        device.unwrap_or_default(),
        port.unwrap_or_default()
    )
}
