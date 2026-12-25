//! The MIDI keyboards, by the sequencer of ALSA: those that are there and those that are plugged in later. Another program's
//! port reaches the looper when a person joins the two (`aconnect`).

use std::convert::Infallible;
use std::thread;
use std::time::{Duration, Instant};

use alsa::seq::{
    Addr, ClientIter, Connect, EventType, MidiEvent, PortCap, PortIter, PortSubscribe, PortType,
    Seq,
};
use alsa::{Direction, Result};
use clocked::{Full, Latest, Queue, Read, Runner, Write};
use flooper::face;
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
    /// A block of `long` samples begins now, and `next` is the first sample after it.
    // A card's block has far fewer samples than a `u32` counts.
    #[allow(clippy::cast_possible_truncation)]
    #[must_use]
    pub fn now(next: Sample, long: usize) -> Self {
        Self {
            moment: Instant::now(),
            next,
            long: long as u32,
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

/// How the window and the MIDI keyboards stand.
#[derive(Clone, Copy, Debug)]
pub enum Midi {
    /// The system has no way to them.
    Missing,
    /// Which play, in words for a person. They stay for as long as the program runs, since what is typeset has to be `Copy`.
    Heard(&'static str),
}

impl Midi {
    #[must_use]
    pub fn of(keyboards: &Keyboards<Addr>) -> Self {
        Midi::Heard(face::heard(&keyboards.names(), Line::COUNT).leak())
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
    pub(crate) fn send(&mut self, clock: &mut Runner<Hands>, moment: Instant, told: Told) {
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
        Plugged::Plays => match subscribe(seq, port, ours) {
            // It is joined already, by a person or by us.
            Err(error) if error.errno() == libc::EBUSY => Ok(()),
            Err(error) => {
                // It has said nothing yet.
                keyboards.unplug(&port);
                Err(error)
            }
            Ok(()) => Ok(()),
        },
        Plugged::Known | Plugged::Beside | Plugged::TooMany => Ok(()),
    }
}

/// Listens to all that are there and that `may` be listened to.
fn join_all(keyboards: &mut Keyboards<Addr>, seq: &Seq, ours: Addr, may: impl Fn(Addr) -> bool) {
    for client in ClientIter::new(seq) {
        let ports = PortIter::new(seq, client.get_client()).map(|port| port.addr());
        for port in ports.filter(|&port| may(port)) {
            report(join(keyboards, seq, port, ours));
        }
    }
}

/// `port` is gone, or parted from us. Where as many played as can, another one has room now.
fn part(keyboards: &mut Keyboards<Addr>, seq: &Seq, port: Addr, ours: Addr) -> Option<Told> {
    let full = keyboards.names().len() == Line::COUNT;
    let told = keyboards.unplug(&port)?;
    if full {
        join_all(keyboards, seq, ours, |other| other != port);
    }
    Some(told)
}

fn subscribe(seq: &Seq, sender: Addr, dest: Addr) -> Result<()> {
    let joined = PortSubscribe::empty()?;
    joined.set_sender(sender);
    joined.set_dest(dest);
    seq.subscribe_port(&joined)
}

/// Our place in the sequencer, which tells it of the ports that come and go.
fn open() -> Result<(Seq, Addr)> {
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
    Ok((seq, ours))
}

/// Listens to the keyboards on a thread of its own, until the program ends. `stands` is told how they stand, now and at each change.
pub fn listen(mut ends: Ends, stands: impl Fn(Midi) + Send + 'static) {
    thread::spawn(move || {
        let mut clock = Runner::new(Hands);
        let tell = |moment, told| ends.send(&mut clock, moment, told);
        let Err(error) = open().and_then(|(seq, ours)| hear(&seq, ours, &stands, tell));
        eprintln!("the keyboards: {error}");
        stands(Midi::Missing);
    });
}

/// What goes wrong with one keyboard does not end the others.
fn report(result: Result<()>) {
    if let Err(error) = result {
        eprintln!("the keyboards: {error}");
    }
}

/// Gives what each keyboard says to `tell`, with the moment at which it came. It ends with the sequencer.
fn hear(
    seq: &Seq,
    ours: Addr,
    stands: &impl Fn(Midi),
    mut tell: impl FnMut(Instant, Told),
) -> Result<Infallible> {
    let decoder = MidiEvent::new(0)?;
    decoder.enable_running_status(false);
    let mut keyboards = Keyboards::default();
    join_all(&mut keyboards, seq, ours, |_| true);
    stands(Midi::of(&keyboards));
    let mut input = seq.input();
    loop {
        let mut event = match input.event_input() {
            Ok(event) => event,
            Err(error) => {
                let now = Instant::now();
                keyboards.clear().for_each(|told| tell(now, told));
                // The sequencer had no room for some events. One may have been the end of a note, or a keyboard that came or went.
                if error.errno() == libc::ENOSPC {
                    join_all(&mut keyboards, seq, ours, |_| true);
                    stands(Midi::of(&keyboards));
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
                let gone = event.get_data();
                let gone = gone.and_then(|port| part(&mut keyboards, seq, port, ours));
                if let Some(told) = gone {
                    tell(now, told);
                }
            }
            // A person took the two apart.
            EventType::PortUnsubscribed => {
                let parted = event
                    .get_data()
                    .filter(|joined: &Connect| joined.dest == ours);
                let gone = parted.and_then(|joined| part(&mut keyboards, seq, joined.sender, ours));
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
                    stands(Midi::of(&keyboards));
                }
                keyboards
                    .read(&port, &bytes[..len])
                    .for_each(|told| tell(now, told));
                continue;
            }
        }
        stands(Midi::of(&keyboards));
    }
}

/// The name of a port, after that of its device unless it begins with it; none when it has gone already.
fn name(seq: &Seq, port: Addr) -> String {
    let client = seq.get_any_client_info(port.client);
    let device = client.and_then(|client| client.get_name().map(str::to_owned));
    let device = device.unwrap_or_default();
    let info = seq.get_any_port_info(port);
    let port = info.and_then(|info| info.get_name().map(str::to_owned));
    let port = port.unwrap_or_default();
    if port.starts_with(&device) {
        port
    } else {
        format!("{device} {port}")
    }
}
