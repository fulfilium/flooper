# The keyboards

How a MIDI keyboard plays the strings of [`strings.md`](strings.md): what its bytes mean, where they are read, and at which sample they act.
The page does not ask for a keyboard yet, and the Linux window does not play one. An example plays the strings from the keyboards of a Linux machine:

```
nix develop --command cargo run --release -p flooper-linux --example strings
```

## What it means

A keyboard is a function from time to what sixteen hands do: each hand bends, presses and slides, and each zone has one lever and one pedal. Strikes and releases are events in it. MIDI is a way to write down the changes. So:

- `mpe::Parser` reads bytes into messages, wherever they are cut. After it there is no byte that could be wrong.
- `mpe::Mpe` is the state of the channels. It takes a message and gives the events: a strike, a release, a channel that lets go of all its notes, what a hand is now, what a zone is now. A hand is told whole, so an event says what *is* and not
  what changed. *Law:* whoever keeps the last thing told knows the state (`what_was_told_is_what_is`).
- `flooper::keyboard::Hands` says these events in the words of a string.
- `flooper::keyboard::Played` is the machine on the audio clock: a queue of messages, each with its sample, then `Hands`, then the strings.

**What crosses to the audio thread is the message**, three bytes with a sample, and not the events. One message to a manager changes sixteen hands. And MIDI is a written form already, so the browser's port needs no other one.
The state of the channels then lives on one clock. A message to one hand takes the audio thread 3 µs, one to all hands 14 µs, and a configuration 25 µs, of the 2,667 µs of a block; I measured these once, with a program that is not kept.

## Decisions

**From the specification** (M1-100-UM 1.1; the tests in `crates/mpe/src/tests.rs` name its sections):

- It begins with the lower zone and all fifteen members (2.2.2). A keyboard without MPE that sends on channel 1 is then right too: its wheel reaches two semitones, and its pedal is the manager's. On another channel, its wheel reaches 48 semitones and its pedal is
  ignored, until it is set to channel 1. That is the price of the default.
- A configuration takes channels from the other zone, and notes stop on each channel that enters or leaves (2.2.1, 2.2.3). Both zones may be there.
- A channel in no zone is a zone of its own: that is MIDI without MPE, so there is no second mode.
- For a member and its manager, the bends add, the greater pressure counts, and the slides add as they differ from the middle (appendices C and D).
- Left out, as it permits: key pressure, program change, mono mode, and every controller that a string has no use for.
- Two of its examples contradict themselves: B.5 says "channels 6 to 15" beside a message for eleven, and 2.4.1 says "a quarter tone" beside the bytes of a semitone. The bytes count.

**For a string:**

| A key | For the string |
|---|---|
| Velocity 2 to 127 | The hammer's speed, 0.25 to 8 m/s, by `velocity = 52 + 25 log₂(speed)`, the map of a computer-controlled grand (Goebl and Bresin, [J. Acoust. Soc. Am. 114, 2003](https://iwk.mdw.ac.at/goebl/papers/Goebl-Bresin_JASA2003_reproAccuracy.pdf), note 11) |
| Velocity 1 | No hammer: the key went down as slowly as a keyboard can say. The string is open, answers the others, and can be bowed |
| Release velocity | 64 and more is at once, and 64 is what a keyboard says that does not measure it. Below, the damper falls more slowly |
| Pressed deeper | The bow |
| Slide | 64 is where the hammer strikes. Below it goes to the end of the string, above it to the middle |
| Bend | The tension |

**An Osmose** says "pressed deeper" with controller 74, and its channel pressure only repeats the strike (see `strings.md`). `Keyboard::named` reads that from the port's name, and turns it into the pressure that other keyboards send. After it nothing knows of makers.
A person who has changed the two assignments on the instrument has to set them back.

**Several keyboards** are merged into one line, message by message, as a MIDI merge box does; each has a parser of its own. Two that both send MPE share their channels' bends. Two zones share the one pedal, where the deepest counts, and the one lever, where they add: there is one instrument.

**A keyboard that is gone** may have held a note. Whoever notices says for it what a keyboard at rest says, "reset the controllers" and "all notes off" on each channel, in ordinary messages. With two keyboards, the other one's notes stop too.

**The sample.** A message is stamped when it arrives, and acts one block after its moment, wherever in the block the moment was. So what is played evenly sounds evenly, and the cost is one block of delay, 5.3 ms at 256 samples. One that comes later than its sample acts at once.
On Linux `Beat` is that map. In the browser the moment is the event's own time stamp, and the pull request that lets the page play makes a sample of it.

**ALSA's sequencer and not its raw ports:** several programs can listen to one keyboard, the sequencer tells of one that is plugged in, and another program can be joined to the looper with `aconnect`. Only devices are joined without being asked.

## What the person sees

Now: the example prints each keyboard that it finds, also one that is plugged in later, and at the end how many blocks were late. Without a sound card or a sequencer it says so and ends.

For the page, which comes next: `keyboards.open` answers with one of three things. *Nothing*: it listens, and a keyboard that is plugged in later plays without another press. *`refused`*: the person or the browser said no. *`missing`*: the browser has no
way to a keyboard, as Safari. The words for each are written with the part that shows them.

*Behaviour:* a keyboard plays when it is plugged in; there is nothing to set. *Code:* one crate without dependencies, one module in the looper, and a listener for each of the two systems.

## How it was tried

- `cargo test -p mpe`: the specification's examples, and three laws over any bytes.
- `cargo test -p flooper keyboard`: what is played through the queue is, bit for bit, the list of its events played by `strings::Player`, for blocks of 1, 128, 77 and 700 samples, and nothing is allocated.
- `scripts/scene.sh keyboards`: Chromium's own events, from ports that the scene makes. No real keyboard has been tried in a browser.
- ALSA: this machine has no sound system, so I ran the example in an emulated one (QEMU, Linux 6.18) with a USB MIDI device that Linux makes itself, named "Osmose", and an emulated sound card that writes a file. The program was running when the device was
  plugged in, and joined it. A strike sounded at −29 dB and died away; channel pressure changed nothing; controller 74 raised the string again, from −43 to −38 dB; and when the device was taken out while the key was down, the sound fell by 30 dB in a quarter of a second.
  The emulation is too slow to say anything of late blocks: most were. This was done once, by hand; CI does not do it.

**Not tried:** a real keyboard, a real sound card, and how it feels.

## Five questions for each new concept

**`Mpe`.** *Meaning:* what the hands and the zones do now, as a fold over the messages. *Already there:* no. *Law:* what was told is what is. *By construction:* a channel's role is a function of two numbers, so no channel is in two zones. *What goes:* a mode without MPE.

**`Keyboard`.** *Meaning:* one device's bytes, in the common words. *Already there:* no. *Law:* `parse ∘ write = id` on messages. *By construction:* the maker's choice is gone after it. *What goes:* a setting for it in the instrument.

**`Played`.** *Meaning:* the strings after the hands, over a list of messages on the clock. *Already there:* the queue and the machine are the kit's; `Sound` follows its presses in the same way. *Law:* it is `Player` on the same list. *What goes:* nothing.

**`Beat`.** *Meaning:* the line from moments to samples, as of the last block. *Already there:* `Heard` maps a moment to the sample that is *heard* then, for a press on what sounds; this one is for what will sound, and lies one block ahead. *What goes:* nothing.
