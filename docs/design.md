# Design: a looper that is played in the browser

This note was written before the page. It says what a looper means, what we found when we ran the audio machine in a
browser, how a page and an audio thread meet, what a person sees in each state, and in which order the work is done.
"The machines note" is Prosopon's
[`design-machines.md`](https://github.com/fulfilium/prosopon/blob/main/docs/design-machines.md). What the libraries did
not serve is in [`what-was-missing.md`](what-was-missing.md).

## What a looper means

Time is counted in samples of the audio clock, 48,000 a second. The microphone is a function of time, `mic : ℕ → ℝ`.

```text
w[a,b)  : ℕ → [0,1]      rises from 0 to 1 over the fade that starts at a, and falls to 0 over the fade that starts at b
layer a b (p)          = Σ over n ≡ p (mod len) of  w[a,b)(n) · mic(from + n + late)
loop (p)               = the first recording + each layer that is not undone, added in the order they were played
out (n)                = loop ((n − from) mod len)   while it sounds, and 0 while it does not
session                = the log of what the person decided, each decision at a sample
```

`from` is the sample where the loop began, `len` its length, and `late` the samples between a sound leaving the program
and the same sound coming back in. Four things follow, and each is a law to test.

- **The length cannot drift.** `len` is the difference of two samples in the log. The place in the loop is computed from
  the clock and not counted, so there is no counter to go wrong.
- **The first recording is a layer too.** It is the layer whose interval is one turn of the loop.
- **The seam makes no click.** The fades of two intervals that touch add up to one: `w[a,b) + w[b,c) = w[a,c)`. The end
  of a recording therefore fades into its own beginning, by the same rule as any layer. No separate crossfade is written.
- **Undo is exact.** The loop is a left fold of additions. Dropping the last layer gives the sum before it, with the same
  bits. Subtracting a layer would not: `(a + b) − b` is not `a` in floats.

**Undo needs no memory that grows.** A left fold may be cut anywhere: folding `l₂` onto `(base + l₁)` is folding `l₁, l₂`
onto `base`, bit for bit. So two sums are kept, `base` and the last layer. When a new layer begins, the one before it is
added into `base`, some samples at a time, and nobody can hear when. That needs three tapes of fixed size. It is done
within a quarter of a second for the longest loop. A layer that begins sooner than that continues the one before it: two
presses that close together are a fumble, and one undo takes both away. There is no state in which a layer is refused.

**The longest loop is one minute.** A recording that reaches it loops by itself, as if the button had been pressed. This
is not an event: the fold of the log says it from the clock.

## The hypothesis

> The browser's audio thread is one more driver beside `Card` and `Stepped`, and `sound.rs` runs in it unchanged. The
> picture is one more `Canvas`.

**For the sound it is true, and we ran it.** We compiled `sound.rs`, `log.rs` and `clocks.rs` as they are for
`wasm32-unknown-unknown` and stepped them in an `AudioWorklet`, 128 samples at a time. Chromium 159 rendered 20 seconds of
a synthetic microphone with 13 presses, and the same Rust did so as a Linux program. All 960,000 samples had the same bits.
The module had 28 KB, imported nothing, and allocated nothing in its blocks. That was a trial outside this repository;
part 2 makes it a test inside it.

A driver is a way of cutting the stream of samples into blocks, and nothing else. Two drivers are one when
`run (xs ++ ys) = run xs, then run ys`: the cut does not reach the output. `Sound` has this law for its samples. It fails
in one place, below.

**Where it stops**, and which type or law stops it:

| Place | What stops |
|---|---|
| `Queue<Press, 64>` carries no time | "The same presses" is not yet a value. `Sound` stamps a press with the tick at which it takes it out, so the output depends on when a message arrived, and therefore on the driver. The trial gave each press at the same block on both sides. The entry must hold the sample: `Queue<(Sample, Press)>`. |
| `Write<A, K>` and `Read<B, K>` share an `Arc` | The two ends of a buffer must be in one memory. The page and the worklet are two instances of a module with a memory each. Shared memory would need two response headers that `serve.mjs` does not send, and a standard library built with atomics: the linker refuses the stable one ("`--shared-memory` is disallowed by std"). |
| `Deadlines::timed` calls `Instant::now` | It is the driver's own code, and that call panics in a browser. The worklet has no `performance` either, so a block cannot time itself there. The browser counts for us, in `AudioContext.playbackStats`, where it exists. |
| `scene::Time` names no clock | A frame's time and the audio clock's time are one type. The Linux window already mixes them: it samples a reading stamped from the start of the sound with a time counted from the start of the window. |
| `Item` is a rectangle, a layer or a group | The canvas fits as one more `Canvas`. A ring does not: a bar at an angle is a `Group`, which is a box on the heap for each bar and each frame. The ring is therefore a typeset layer, named by the loop it draws. |
| `hear` adds the microphone to the output | On a phone's speaker this howls. In the browser the output is the loop alone. This is the one change of meaning in `sound.rs`, and a person hears their own guitar without us. |

## How a page and a sound meet

This is the part that anyone who writes a page with sound, a game or a moving drawing needs.

```text
event clock                                            audio clock
the page's Program: a fold of decisions                Sound: a function of (decisions, microphone)
     │  an effect: a decision, at a sample  ── Queue ──▶  applied when it arrives, as of its sample
     ◀── Queue ── samples of a recording, in pieces
frame clock
the ring: a behaviour, sampled at each frame  ◀── Latest ── a reading, with the sample it was read at
```

1. **One writer.** The page decides, stamps and writes the log. The audio thread writes nothing: its state is the fold of
   the entries that have reached it. The Linux crate does it the other way round, where the audio thread decides and tells
   a writer. Turning it round removes `Told::Decided`, the count `unlogged` and the question of which of two states is
   true.
2. **A press is stamped with the sample the person was hearing.** The browser says which sample left the speaker at which
   moment (`getOutputTimestamp`), and an event carries its own moment on the same clock. In the trial the thread that makes
   the sound was 31 to 42 ms ahead of that sample, and the difference changed from press to press. A stamp by arrival
   puts this change into the length of the loop.
3. **When a message arrives does not matter.** The audio thread keeps the last second of the microphone. A recording that
   began 40 ms ago starts with what was heard 40 ms ago. The law: for any delay below that second, the tapes are the same,
   bit for bit.
4. **The loop enters where it should be by now.** `(n − from) mod len` is already right when `from` is in the past. The
   first turn begins some milliseconds inside the loop, and every later one is whole.
5. **The program is not told of each frame.** It hears of decisions, a few in a minute. What moves (the hand, the level)
   is a function of time from the last reading, and the canvas samples it. The canvas is a foreign part of the view.

**The one general piece is a buffer across a port.** `clocked` has the buffers and a browser has message ports. A queue, a
port and a queue make a queue, and a latest, a port and a latest make a latest, because a port keeps the order and loses
nothing; only the moment of reading moves, and that is what a buffer leaves open. So the two ends on each side of a port are
used as if they were the ends of one buffer. It names nothing of a looper. It is built here in part 2, and the
list of what was missing asks for it in `clocked`.

**What allocates in the worklet.** The Rust side: nothing, and a test counts it. The script side: the browser makes an
object for each message. So readings are sent once in some blocks and not in each, and a recording goes to the page in
pieces, copied into buffers that the page sent before and that come back to be used again.

## In time

There is one unknown, `late`: how many samples after its making a sound comes back in through the microphone. It is a
property of the device and not of the person, and it is one number.

- **At first** it is what the browser says: `outputLatency` and the `latency` of the microphone's track.
- **Set once, by a measurement.** The page plays five clicks and finds the shift at which the microphone matches them best.
  It is a machine over the same clock, so a test can give it a microphone that is late by a known number.
- **Or by ear.** Where the clicks are not heard, "Earlier" and "Later" move the last layer while it plays. The shift that
  sounds right is the number.
- **The same match finds the speaker that leaks into the microphone**: the microphone looks like our own output, `late`
  samples ago.

Echo cancelling, noise suppression and automatic gain are turned off in the request for the microphone.

## The types

- `Entry { at: Sample, press: Press }`, with `Press::{Record, Overdub, Play, Stop, Undo, PutBack, Clear}`. `Gain` goes: a
  device has a volume.
- `Phase::{Empty(Back), Recording { from }, Stopped(Loop), Playing { from, of: Loop }, Adding { from, since, of: Loop }}`.
  A recording has no length, and a stopped loop has no place, so neither can be written.
- `Loop { len, last: Last }`, with `Last::{None, Sounds(Interval), Undone(Interval)}`. Only the last layer can be undone,
  so only the last one is named.
- `Back::{Nothing, Cleared(Loop)}`. "Put it back" after a clear and after an undo is one press and one verb.
- `Microphone::{NotAsked, Asked, Refused, Missing, Heard}` and `Trouble`, a closed sum, for the lines on the page.

What goes from the crate that was brought here: `Told`, `Trouble::unlogged`, `Press::Gain`, the copy of a whole loop
inside one block (`Sound::seal`), and the assumption that a loop is four seconds.

### Five questions for each new concept

**The stamp of a press.** *Meaning:* the sample that the person heard when they pressed. *Already there:* yes. The event
has its moment and the browser has the map to samples; the crate lost it by stamping at arrival. *Law:* any delay of the
messages gives the same tapes. *By construction:* a `Press` cannot cross without an `at`. *What goes:* the stamp in
`Sound::decide`, and jitter in the length of a loop.

**The last layer.** *Meaning:* the second operand of the outermost addition. *Already there:* the log names its interval.
*Law:* undo and then put back is the identity, on samples; adding the last layer into `base` changes no sample.
*By construction:* the type holds one layer, so a stack cannot grow. *What goes:* a history of tapes.

**The window of an interval.** *Meaning:* `w[a,b)`. *Already there:* no. The crate cuts hard. *Law:* two intervals that
touch add up to their union. *By construction:* every recording passes through one function. *What goes:* a crossfade at the
seam, and a fade at each end of a layer.

**A buffer across a port.** *Meaning:* a buffer. *Already there:* `Queue` and `Latest` mean it, and their types ask for one
memory. *Law:* it reads as the direct buffer would, later. *By construction:* a page holds a `Write` or a `Read`, and never
a port. *What goes:* a protocol of our own for each kind of message.

**`late`.** *Meaning:* the shift between the output and the microphone. *Already there:* in part, in what the browser says.
*Law:* with a microphone that is the output, late by any number, the measurement finds the number. *By construction:* it is
in the one function that maps a sample of the microphone to a place in the loop. *What goes:* nothing.

## What the person sees

The pictures are drawings at 390 points of width, made before the page. A **filled disc means that what you play is being
kept**; an outlined one means that it is not. The word, the sign and the filling each say the state alone, so colour is not
needed. The word is what is; the line under it is what a press does.

The ring is the loop. It begins at the top and goes round as a clock does, and the hand is what sounds now. The last layer
is the outer row of bars, so an undo is seen as it is heard. While recording, the ring is the loop that you would have if
you pressed now: it closes up as you play, and at the press nothing jumps.

| | |
|---|---|
| **First open.** One button and one sentence. The foot says why the browser will ask. | <img src="drawings/first-open.png" width="240"> |
| **The browser asks.** Recording starts at the yes, so nobody has to press twice. | <img src="drawings/asking.png" width="240"> |
| **Recording.** | <img src="drawings/recording.png" width="240"> |
| **Playing.** | <img src="drawings/playing.png" width="240"> |
| **Adding.** | <img src="drawings/adding.png" width="240"> |
| **Playing, with a layer.** "Undo" appears. "Stop" has not moved. | <img src="drawings/playing-with-a-layer.png" width="240"> |
| **The layer is undone.** "Put it back" stands where "Undo" was, until the next layer. | <img src="drawings/layer-undone.png" width="240"> |
| **Stopped.** The ring is pale and has no hand. "Clear" is here only, where no sound can be lost by a slip. | <img src="drawings/stopped.png" width="240"> |
| **Cleared.** The first page, with the way back. | <img src="drawings/cleared.png" width="240"> |
| **Back after closing.** The loop is there, stopped, because a browser lets no page sound before a press. | <img src="drawings/come-back.png" width="240"> |
| **Setting the time.** In a fold, because most people set it once or never. | <img src="drawings/timing.png" width="240"> |
| **The clicks were not heard.** The way by ear. | <img src="drawings/timing-not-heard.png" width="240"> |
| **No microphone.** | <img src="drawings/no-microphone.png" width="240"> |
| **The person said no.** | <img src="drawings/refused.png" width="240"> |
| **The speaker leaks into the microphone.** | <img src="drawings/speaker-leaks.png" width="240"> |
| **A deadline was missed.** | <img src="drawings/missed.png" width="240"> |
| **The phone put the page away.** Going away is a "Stop", so the loop waits. | <img src="drawings/was-away.png" width="240"> |
| **No room on the device.** | <img src="drawings/not-kept.png" width="240"> |
| **At night, and wide.** | <img src="drawings/dark-adding.png" width="160"> <img src="drawings/wide-playing.png" width="420"> |

What changed between the first drawings and these: the line of trouble stood above the buttons and pushed them down, and
now it stands below them. "Stop" was in the middle when it was alone and moved when "Undo" came, and now each of the two
has its own side. The disc of the waiting state said "Say yes", which reads as something to press; now it says "Waiting".
The disc and its word grew, because the word is what is read from a distance.

### The states of pressing the one button

| State | What the person sees |
|---|---|
| Before | The word of the state, and what a press does. |
| Just tapped | The disc fills or empties, and the word changes. No picture waits for the audio thread, because the page decides. |
| On its way | Nothing more. The sound follows within the time that the device needs. |
| Kept on the device, no network | The same. There is no network in this program after the page is open. |
| Refused | Only the microphone can be refused: "The browser does not let this page use the microphone. Allow it beside the page's address, then press Record." |
| Lost | "This device has no room to keep the loop. It is gone when you close the page, unless you free some space." |
| Done | The state itself. No notice. |
| Undone | "Undo" for a layer, and "Put it back" for an undo and for a clear. |

"Undo", "Put it back", "Stop" and "Clear" have the same lines. Each changes the ring at once, and none asks "are you sure".

### Two simplicities

*Behavior.* Simpler than the Linux panel: four buttons and a gain become one button and two places. One verb brings back
what an undo or a clear took. The person has to learn one more thing than on a pedal: only the last layer can be undone.

*Code.* One writer in place of two threads that agree. More code in one place: the map from a microphone's sample to a
place in the loop has a window and a shift, where it was one addition.

## Who works on this, and what each asks

**Conal Elliott**: `out` is a function of the session and the microphone, so say that, and derive the tapes. **Edward
Kmett**: a driver is an action of blocks; the port is a map between buffers; test the two equations. **Justin Le**: the
window makes intervals add, so use that one homomorphism for the seam, the start and the end. **Alexis King**: a press with
no sample is not a press; a stopped loop has no place. **Evan Czaplicki**: one button; the setting of the time is in a
fold; no gain. **Ge Wang and Miller Puckette**: stamp by what is heard; never copy a loop in one block. **Bret Victor**: the
ring while recording is the loop you would have. **The Rust maintainers**: the core has no Linux and no browser in it; the
drivers are crates beside it. **The person with the guitar**: the button is under the thumb and "Stop" is always on the
right.

## The order of the work

1. **The crate runs from here**, unchanged, with its laws, against both libraries by revision.
2. **The browser as a driver.** The core is split from the Linux program, and the worklet is a small module of its own. The
   port. A plain page that records and plays. The law that the worklet and `Stepped` give the same samples.
3. **The page a person uses.** The stamp and the one writer, the window, `late`, every state above, drawn from the built
   page.
4. **Layers, undo, and the loop kept on the device.** The three tapes; the log and the samples in the browser's storage.
5. **`what-was-missing.md`, finished**, in the order of what each entry cost.
