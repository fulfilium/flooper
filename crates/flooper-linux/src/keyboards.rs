//! The MIDI keyboards, by the sequencer of ALSA: those that are there and those that are plugged in later. Another program's
//! port reaches the looper when a person joins the two (`aconnect`).

use std::collections::HashMap;
use std::thread;
use std::time::{Duration, Instant};

use alsa::seq::{
    Addr, ClientIter, EventType, MidiEvent, PortCap, PortIter, PortSubscribe, PortType, Seq,
};
use alsa::{Direction, Result};
use clocked::{Full, Latest, Queue, Read, Runner, Write};
use flooper::keyboard::{Keyboard, Sent, WAITING};
use flooper::log::Sample;
use mpe::Message;

use crate::clocks::{Hands, RATE};

/// What the audio thread says when it begins a block: the first sample of the block after it.
#[derive(Clone, Copy, Debug)]
pub struct Beat {
    pub next: Sample,
    pub moment: Instant,
}

impl Beat {
    /// The sample at which something acts that happened at `moment`: as long after it as a block lasts, wherever in the block
    /// the moment was. So what is played evenly sounds evenly.
    // A key follows the beat by some milliseconds.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    #[must_use]
    pub fn sample(self, moment: Instant) -> Sample {
        let after = moment.saturating_duration_since(self.moment);
        Sample(self.next.0 + (after.as_secs_f64() * f64::from(RATE.hertz())) as u64)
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
    fn send(&mut self, clock: &mut Runner<Hands>, moment: Instant, message: Message) {
        let at = self.beat.read(clock.tick()).sample(moment);
        let mut sent = Sent { at, message };
        while let Err(Full(back)) = self.sent.push(clock.tick(), sent) {
            sent = back;
            thread::sleep(AGAIN);
        }
    }
}

/// Joins `port` to ours if a keyboard is there: it is a device, and may be listened to.
fn join(seq: &Seq, port: Addr, ours: Addr) -> Result<()> {
    let info = seq.get_any_port_info(port)?;
    let heard = PortCap::READ | PortCap::SUBS_READ;
    if info.get_capability().contains(heard) && info.get_type().contains(PortType::HARDWARE) {
        subscribe(seq, port, ours)?;
        println!("a keyboard: {}", info.get_name()?);
    }
    Ok(())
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
    for client in ClientIter::new(&seq) {
        for port in PortIter::new(&seq, client.get_client()) {
            report(join(&seq, port.addr(), ours));
        }
    }
    thread::spawn(move || {
        let mut clock = Runner::new(Hands);
        report(hear(&seq, ours, |moment, message| {
            ends.send(&mut clock, moment, message);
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

/// Gives each message of each keyboard to `tell`, with the moment at which it came. It ends with the sequencer.
fn hear(seq: &Seq, ours: Addr, mut tell: impl FnMut(Instant, Message)) -> Result<()> {
    let decoder = MidiEvent::new(0)?;
    decoder.enable_running_status(false);
    let mut keyboards: HashMap<Addr, Keyboard> = HashMap::new();
    let mut input = seq.input();
    loop {
        let mut event = match input.event_input() {
            Ok(event) => event,
            // The sequencer had no room for some events, and one of them may have been the end of a note.
            Err(error) if error.errno() == NO_SPACE => {
                let now = Instant::now();
                Message::rest().for_each(|message| tell(now, message));
                continue;
            }
            Err(error) => return Err(error),
        };
        let now = Instant::now();
        match event.get_type() {
            EventType::PortStart => {
                if let Some(port) = event.get_data() {
                    report(join(seq, port, ours));
                }
            }
            EventType::PortExit => {
                if let Some(port) = event.get_data::<Addr>()
                    && keyboards.remove(&port).is_some()
                {
                    Message::rest().for_each(|message| tell(now, message));
                }
            }
            _ => {
                let port = event.get_source();
                let mut bytes = [0; 12];
                // What has no bytes in MIDI is not for us.
                let Ok(len) = decoder.decode(&mut bytes, &mut event) else {
                    continue;
                };
                let keyboard = keyboards
                    .entry(port)
                    .or_insert_with(|| Keyboard::named(&name(seq, port)));
                for message in bytes[..len].iter().filter_map(|&byte| keyboard.read(byte)) {
                    tell(now, message);
                }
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

/// `ENOSPC`.
const NO_SPACE: i32 = 28;
