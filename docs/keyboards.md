# The keyboards

How a MIDI keyboard plays the strings of [`strings.md`](strings.md): what its bytes mean, where they are read, and at which sample they act.
The page asks for them when a person presses "Use a MIDI keyboard". The Linux program hears those that are plugged in, or will be, for as long as "Strings" is chosen in its window.

## What it means

A keyboard is a function from time to what sixteen hands do: each hand bends, presses and slides, and each zone has one lever and one pedal. Strikes and releases are events in it. MIDI is a way to write down the changes. So:

- `mpe::Parser` reads bytes into messages, wherever they are cut. After it there is no byte that could be wrong.
- `mpe::Mpe` is the state of one keyboard's channels. It takes a message and gives the events: a strike, a release, a channel that lets go of all its notes, what a hand is now, what a zone is now. A hand is told whole, so an event says what *is* and not
  what changed. *Law:* whoever keeps the last thing told knows the state (`what_was_told_is_what_is`).
- `flooper::keyboard::Keyboards` is what a driver holds: up to four ports, each with a parser of its own and the number of its line.
- `flooper::keyboard::Hands` has an `Mpe` for each line, and says their events in the words of a string.
- `flooper::keyboard::Played` is the circuit on the audio clock: a queue of what the lines say, each with its sample, then `Hands`, then the strings. Its input is what the person plays: where that begins to be the microphone all hands let go, and until it is the strings again they hear no hand. `Hands` hears all the while, and tells the strings what is when they are chosen, so a keyboard that is set or that leaves meanwhile is known. *Laws:* a note that is played to the microphone is not heard, and all hands let go where it is chosen (`the_hands_are_heard_with_the_strings_alone`); what a keyboard sets, and that it leaves and another one comes, counts whatever is chosen (`a_keyboard_is_set_whatever_is_chosen`).
- `flooper::loud::Loud` stands between the strings and the loudspeaker (see `strings.md`).

**What crosses to the audio thread is the message** with the number of its keyboard, that the keyboard leaves, or that all hands leave it, and not the events. One message to a manager changes sixteen hands. And it crosses the browser's port in four bytes, by the kit's `Crosses`.
The state of the channels then lives on one clock. With a string held by each of sixteen hands, a sample at which one hand presses takes the audio thread 4 µs in the median, one at which all do 19 µs, and a configuration 29 µs, of the 2,667 µs of a block; I measured these once, with a program that is not kept.

## Decisions

**From the specification** (M1-100-UM 1.1; the tests in `crates/mpe/src/tests.rs` name its sections):

- It begins with the lower zone and all fifteen members (2.2.2). A keyboard without MPE that sends on channel 1 is then right too: its wheel reaches two semitones, and its pedal is the manager's. On another channel, its wheel reaches 48 semitones and its pedal is
  ignored, until it is set to channel 1. That is the price of the default.
- A configuration takes channels from the other zone, and notes stop on each channel that enters or leaves (2.2.1, 2.2.3). They stop as a finger that leaves stops them: the damper falls. The pedals come up at the same sample, so that none holds them. Both zones may be there.
- A channel in no zone is a zone of its own: that is MIDI without MPE, so there is no second mode.
- For a member and its manager, the bends add, the greater pressure counts, and the slides add as they differ from the middle (appendices C and D).
- "Reset all controllers", "all notes off" and "all sound off" on a manager are for its zone (appendix F). "All sound off" is all notes off here: nothing cuts a string that has no damper, and a pedal that is down holds the others.
- Left out, as it permits: key pressure, program change, mono mode, and every controller that a string has no use for.
- Two of its examples contradict themselves: B.5 says "channels 6 to 15" beside a message for eleven, and 2.4.1 says "a quarter tone" beside the bytes of a semitone. The bytes count.

**For a string:**

| A key | For the string |
|---|---|
| Velocity 2 to 127 | The hammer's speed, 0.25 to 8 m/s, by `velocity = 52 + 25 log₂(speed)`, the map of a computer-controlled grand (Goebl and Bresin, [J. Acoust. Soc. Am. 114, 2003](https://iwk.mdw.ac.at/goebl/papers/Goebl-Bresin_JASA2003_reproAccuracy.pdf), note 11) |
| Velocity 1 | No hammer: the key went down as slowly as a keyboard can say. The string is open, answers the others, and can be bowed |
| Release velocity | 64 and more is at once, and so is 0: a keyboard that does not measure it says 64, as MIDI asks, and I expect that some say 0. Between them, the lower it is the more slowly the damper falls |
| Pressed deeper | The bow |
| Slide | 64 is where this string's hammer strikes. Below it goes to the end of the string, above it to the middle |
| Bend | The tension |

**An Osmose** says "pressed deeper" with controller 74, and its channel pressure only repeats the strike (see `strings.md`). `Keyboards::plug` reads that from the port's name, and turns it into the pressure that other keyboards send. After it nothing knows of makers.
Of its five ports only the first, "play", is heard: the second repeats the performance for the instrument's own sound, and the others are not its keys (its manual, pages 15 and 16).
It has to stand in its configuration "mpe" with the two assignments as they are when it is new. Two cases are not caught: its configuration "poly aftertouch" says the depth in key pressure, which is left out, so there is no bow; and through the MIDI plug of another device nobody
sees its name, so its channel pressure bows every note that is held.

**Several keyboards** play at once, up to four, each with sixteen fingers of its own. Two on the same channels share nothing but the strings: a key is held while any finger holds it. All zones share the one pedal, where the deepest counts, and the one lever, where they add: there is one instrument.
A fifth keyboard is not heard until one of the four goes, and the words say that no more can play. On the page its own keys are one of the four.

**A keyboard that is gone** may have held a note, and may have set its zones and its bends. Its line leaves: its fingers let go, and all that it set is forgotten. The others play on. The same is said when its port is parted from ours, and of all keyboards when the sequencer had to drop events; then the ports are listed again.

**The sample.** What is said is stamped when it arrives, and acts one block after its moment, wherever in the block the moment was. So what is played evenly sounds evenly while the blocks come evenly, and the cost is one block of delay, 5.3 ms at 256 samples. What comes later than its sample acts at once. When the card
stands still, a key that is struck meanwhile sounds in the second block after it at the latest.
On Linux `Beat` is that map. The card's callback says it for each block, on a clock that has a tick for a block. In the browser a message acts at the first sample that is made after it has arrived ([`instrument.md`](instrument.md)).

**ALSA's sequencer and not its raw ports:** several programs can listen to one keyboard, the sequencer tells of one that is plugged in, and another program can be joined to the looper with `aconnect`. Only devices are joined without being asked.

**Without a keyboard**, touches on the page's keys and the letters of the computer's keyboard play the strings. They are one MPE keyboard more (`web/hands/hands.ts`): each finger has a channel of its own, and what it does is written in the bytes that a real one would send. So there is one way from a hand to a string, and it has one parser and one law.
A finger strikes harder the nearer to the bottom of a key it lands. A slide of the width of a half tone bends by one, and a slide up of the height of a key bows as strongly as a string is bowed. The first 8 pixels mean nothing, since a finger that rests is never still. A letter has one strength. It is the longest free of the fifteen channels that a finger gets, so a string that still sounds keeps its bend.

## What the person sees

On the page: [`instrument.md`](instrument.md) has each state of the question for the keyboards, and what each says.

In the window it is the same line, under the choice, by the name that ALSA gives the port. A system without a sequencer says "No way to a MIDI keyboard here."

*Behaviour:* a keyboard plays when it is plugged in; there is nothing to set. *Code:* one crate without dependencies, one module in the looper, and a listener for each of the two systems.

## How it was tried

- `cargo test -p mpe`: the specification's examples, and three laws over any bytes.
- `cargo test -p flooper keyboard`: what is played through the queue is, bit for bit, the list of its events played by `strings::Player`, for blocks of 1, 128, 77 and 700 samples, and nothing is allocated. Four keyboards on the same channels do not touch each other's hands.
- `scripts/scene.sh hands`: fingers, letters and a MIDI keyboard on the built page, in Chromium. The touches are the browser's own, the keyboard's messages come from a port that the scene makes. No real keyboard has been tried in a browser.
- ALSA: this machine has no sound system, so I ran an example that the program has replaced in an emulated one (QEMU, Linux 6.18) with a USB MIDI device that Linux makes itself, named "Osmose", and an emulated sound card that writes a file. The program was running when the device was
  plugged in, and joined it. A strike sounded at −17 dB and died away. `aconnect -d` in the middle of the note ended it: 20 dB softer after a quarter of a second, nearly 60 after half a second. Joined again by hand, it played again; controller 74 raised a string that died away from −28 to −25 dB; and when the device was taken out
  while the key was down, the sound was 45 dB softer after half a second. The emulation is too slow to say anything of late blocks: the card ran dry all the time. This was done once, by hand; CI does not do it.

**Not tried:** a real keyboard, a real sound card, and how it feels.

## Five questions for each new concept

**`Mpe`.** *Meaning:* what the hands and the zones of a keyboard do now, as a fold over its messages. *Already there:* no. *Law:* what was told is what is. *By construction:* a channel's role is a function of two numbers, so no channel is in two zones. *What goes:* a mode without MPE.

**`Keyboards`.** *Meaning:* a finite map from ports to lines, each with its parser. *Already there:* no; `clocked`'s `Pool` holds circuits and not the state of a driver's thread. *Law:* a port that has no line says nothing. *By construction:* a line has one port, and the maker's choice is gone after it. *What goes:* a setting for it in the instrument, and two copies of the
list of ports in the two drivers. It keeps the words for each port too, for the line in the window.

**`Played`.** *Meaning:* the strings after the hands, over a list of what the lines say on the clock. *Already there:* the queue and the circuit are the kit's; `Sound` follows its presses in the same way. *Law:* it is `Player` on the same list. *What goes:* the rule in the page's script that kept the keyboards quiet.

**`Beat`.** *Meaning:* the line from moments to samples, as of the last block. *Already there:* `Heard` maps a moment to the sample that is *heard* then, for a press on what sounds; this one is for what will sound, and lies one block ahead. *What goes:* nothing.

**`Loud`.** *Meaning:* a factor, and below it a second one that is 1 as long as there is room. *Already there:* no. *Law:* nothing is above full, and what has room is only multiplied. *By construction:* the second factor is never above one part of the greater ear. *What goes:* a clip.
