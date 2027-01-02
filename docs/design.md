# Design: a looper that is played in the browser

This note was written before the page, and it is corrected in the pull request that builds each part. It says what a looper means, what we found when we ran the audio circuit in a
browser, how a page and an audio thread meet, what a person sees in each state, and in which order the work is done.
"The circuits note" is Prosopon's
[`design-circuits.md`](https://github.com/fulfilium/prosopon/blob/main/docs/design-circuits.md). What the libraries did
not serve is in [`what-was-missing.md`](what-was-missing.md).

## What a looper means

Time is counted in samples of the audio clock. The microphone is a function of time, `mic : ℕ → ℝ`.

```text
w[a,b)  : ℕ → [0,1]      rises from 0 to 1 over the fade that starts at a, and falls to 0 over the fade that starts at b
layer a b (p)          = Σ over n ≡ p (mod len) of  w[a,b)(n) · mic(from + n + late)
loop (p)               = the first recording + each layer that is not undone, added in the order they were played
out (n)                = loop ((n − from) mod len)   while it sounds, and 0 while it does not
run                    = a clock (its rate, and the wall time of its sample 0), and the decisions made on it, each at a sample
session                = the list of the runs
```

**From when the third line holds.** `loop (p)` is a sum over the microphone, and a part of the microphone that has not been
heard yet cannot sound. At the seam of a first recording that ends at `b`, the place `p` holds `mic(b + late + …)`. A
decision also has to reach the audio thread, at some sample `r(d) ≥ at(d)`. So `out(n)` is the third line for every `n` where

- each decision with `at(d) ≤ n` has arrived, `r(d) ≤ n`, and
- each sample of the microphone that `loop ((n − from) mod len)` adds up is before `n`.

Before the first of these, what sounds is what the decisions that have arrived say: after "Record", nothing; after
"Stop" was pressed and not yet heard of, the loop. Before the second, a place gives the sum of the parts that have arrived. So
two runs with the same decisions and different delays have **the same tapes**, bit for bit, and their outputs may differ
**only between `at(d)` and `r(d)`** of a decision, and in the 256 samples after `r(d)` in which the output fades to what the
decision says. A loop that starts or stops in its middle would click without that fade.

`from` is the sample where the loop began, `len` its length, and `late` the samples between a sound leaving the program
and the same sound coming back in. Four things follow, and each is a law to test.

- **The length cannot drift.** `len` is the difference of two samples in the log. The place in the loop is computed from
  the clock and not counted, so there is no counter to go wrong.
- **The first recording is a layer too.** It is the layer whose interval is one turn of the loop.
- **The seam makes no click.** The fades of two intervals that touch add up to one: `w[a,b) + w[b,c) = w[a,c)`. The end
  of a recording therefore fades into its own beginning, by the same rule as any layer. No separate crossfade is written.
- **Undo is exact.** The samples of a layer are whole numbers, and whole numbers add in any order and take back what they added.
  Floats do not: `(a + b) − b` is not `a`.

**Undo needs no memory that grows.** Two sums are kept, `base` and the last layer. When a new layer begins, the one before it goes into
`base`, some samples at a time, and nobody can hear when. "What part 4 settles" says how.

**A sample number says nothing without its clock.** A reload makes a new audio context, which counts from 0 again, and it
may count at another rate: a microphone and a context of different rates cannot be joined in every browser. Firefox
[refuses it](https://bugzilla.mozilla.org/show_bug.cgi?id=1725336), so the page takes the rate that the context comes with
and does not ask for one. The log is therefore a list of runs. A run opens with what its clock is, an `at` stands only
inside a run, and opening a run leaves a loop stopped. A recording that was open when its clock ended has no end, so it is
gone. The interval of a layer is counted from the loop's own start, and so has a meaning in every run (part 4).

**The longest loop is one minute.** A recording that reaches it loops by itself, as if the button had been pressed. This
is not an event: the fold of the log says it from the clock. The minute is 2,880,000 samples, which is less than a minute on a
clock that is faster than 48,000 a second.

## The hypothesis

> The browser's audio thread is one more driver beside `Card` and `Stepped`, and `sound.rs` runs in it unchanged. The
> picture is one more `Canvas`.

**For the sound it is true, and we ran it.** We compiled `sound.rs`, `log.rs` and `clocks.rs` as they are for
`wasm32-unknown-unknown` and stepped them in an `AudioWorklet`, 128 samples at a time. Chromium 159 rendered 20 seconds of
a synthetic microphone with 13 presses, and the same Rust did so as a Linux program. All 960,000 samples had the same bits.
The module had 28 KB, imported nothing, and allocated nothing in its blocks. That was a trial outside this repository.
Inside it, `web/e2e/stepped.test.ts` compares the page's own worklet with `Stepped`, sample by sample, with 13 decisions
that arrive up to a second late, and with what a keyboard says.

A driver is a way of cutting the stream of samples into blocks, and nothing else. Two drivers are one when
`run (xs ++ ys) = run xs, then run ys`: the cut does not reach the output. `Sound` has this law for its samples. It fails
in one place, below.

**Where it stops**, and which type or law stops it:

| Place | What stops |
|---|---|
| `Queue<Press, 64>` carries no time | "The same presses" is not yet a value. `Sound` stamps a press with the tick at which it takes it out, so the output depends on when a message arrived, and therefore on the driver. The trial gave each press at the same block on both sides. The entry must hold the sample: `Queue<(Sample, Press)>`. |
| `Write<A, K>` and `Read<B, K>` share an `Arc` | The two ends of a buffer must be in one memory. The page and the worklet are two instances of a module with a memory each. Shared memory would need two response headers that `serve.mjs` does not send, and a standard library built with atomics: the linker refuses the stable one ("`--shared-memory` is disallowed by std"). |
| `Deadlines::timed` calls `Instant::now` | It is the driver's own code, and that call panics in a browser. The worklet has no `performance` either, so a block cannot time itself there. The browser counts for us, in `AudioContext.playbackStats`, where it exists. |
| `scene::Time` named no clock, until Prosopon #163 | A frame's time and the audio clock's time were one type. The Linux window mixed them: it sampled a reading stamped from the start of the sound with a time counted from the start of the window. |
| `Item` is a rectangle, a layer or a group | The canvas fits as one more `Canvas`. A ring did not: a bar at an angle was a `Group`, which is a box on the heap for each bar and each frame. "The window", below, gives a fill a place of its own. |
| `hear` adds the microphone to the output | On a phone's speaker this howls. In the browser the output is the loop, and the strings that the looper makes itself. This is the one change of meaning in `sound.rs`, and a person hears their own guitar without us. |

## How a page and a sound meet

This is the part that anyone who writes a page with sound, a game or a moving drawing needs.

```text
event clock                                            audio clock
the page's Program: a fold of decisions                Sound: a function of (decisions, microphone, keyboards)
     │  an effect: a decision, at a sample  ── Queue ──▶  applied when it arrives, as of its sample
     ◀── Queue ── samples of a recording, in pieces
frame clock
the ring: a behaviour, sampled at each frame  ◀── Latest ── a reading, with the sample it was read at
```

1. **One writer.** The page decides, stamps and writes the log. The audio thread writes nothing: its state is the fold of
   the entries that have reached it. The Linux crate did it the other way round, where the audio thread decided and told
   a writer. Turning it round removed `Told::Decided`, the count `unlogged` and the question of which of two states is
   true.
2. **A press is stamped with the sample the person was hearing.** The browser says which sample left the speaker at which
   moment (`getOutputTimestamp`), and an event carries its own moment on the same clock. In the trial the thread that makes
   the sound was 31 to 42 ms ahead of that sample, and the difference changed from press to press. A stamp by arrival
   puts this change into the length of the loop.
3. **When a message arrives does not matter.** The audio thread keeps the last second of the microphone and of the strings. When a decision comes 40 ms late,
   what was written since its sample is taken back, bit for bit, and written again as the decision says. The law: for any delay up to that second, the tapes are the same.
   A decision that comes before its sample waits for it. The second is 48,000 samples.
   **Above that second**, and on a late microphone that much later, the start of what was played is lost, and no rule can bring it back. The tape goes back as far as it
   can, the log keeps the true sample, and the audio thread counts the samples that the decision would have changed and could not ([`late.md`](late.md)). The person sees one line:
   "The sound fell behind, and a piece of what you played is missing. Record it again."
4. **The loop enters where it should be by now.** `(n − from) mod len` is already right when `from` is in the past. The
   first turn begins some milliseconds inside the loop, and every later one is whole.
5. **The program is not told of each frame.** It hears of decisions, a few in a minute. What moves (the hand, the level)
   is a function of time from the last reading, and the canvas samples it. The canvas is a foreign part of the view.
6. **One map from the page's clock to samples, used twice.** The stamp of a press asks which sample was heard at a moment. The
   hand asks the same at each frame. Both ask one map, so `hand (t) = (heard (t) − from) mod len`, and at a press the hand
   points at the stamp of the press. The reading carries no place; it carries the level and what went wrong. The browser may
   move the map, when a person puts on wireless headphones for example. The map never goes back: a later moment never gets an
   earlier sample. If it did, a "Stop" could stand before its "Record". And no sample is heard before it is made: when a phone
   holds the sound, the page's clock goes on, and a map without this bound puts the next press that much in the future. The
   samples are the looper's own: its sample 0 is the browser's at the moment when the worklet made it, and the browser's clock runs for some 40 ms before
   that. The worklet says at which of the browser's samples it began, and the map takes that off. Chromium may leave out
   some blocks just after, and its clock goes on. The worklet says the browser's sample before each block too, and `Runner::catch_up` makes the blocks between for nobody, with a silent microphone, so the looper's samples stay the browser's. Where a browser gives no
   `getOutputTimestamp`, the sample is the context's `currentTime` less its `outputLatency`, asked at the moment of the press.

**The one general piece is a buffer across a port.** `clocked` has the buffers and a browser has message ports. A port keeps
the order and loses nothing, but it has no capacity and tells nobody that it is full. While a phone holds the audio context
still, messages pile up on it. So one rule holds for every decision and reading that crosses: **a message is sent on a permission, and the
permission comes back when the reader has taken the message out.** A writer starts with as many permissions as the queue has
places. With none left, the queue is full, and the writer learns it at its own end, as it does with the direct one. Then a
queue, a port and a queue make a queue, with no exception, and only the moment of reading moves, which is what a buffer leaves
open. A latest has one permission: the audio thread sends its reading once for each time that the page asks. It names
nothing of a looper. It was built here in part 2, and is `clocked::Sends` now. What the keyboards say crosses without a permission; [`instrument.md`](instrument.md) says why.

**On the page, the program is the writing end.** `update` answers with a list of effects, which is a queue already, and the host
posts them in that order. What the program has to hold is the count of its permissions. The answer to the effect is
the permission. When there is none, the press is not decided: nothing on the page changes, and one line says why.

**What allocates in the worklet.** The Rust side: nothing, and a test counts it. The script side: the browser makes an
object for each message. There are only as many messages as permissions: a few for a press, and from part 3 one for each
frame. A keyboard adds one for each thing that a hand does. When a recording goes to the page to be kept, in part 4, it goes in pieces by the same rule.

### What part 3 settles

**A microphone's sample belongs `late` before it was heard**, and a sample of the strings is never late ([`instrument.md`](instrument.md)). The audio thread writes the sample `n` of the microphone at the place
of `n − late`. A decision at `a` therefore changes the tape only from the thread's sample `a + late` on, and most decisions
arrive before that: what comes late for the output is early for the tape. One rule serves both. What is written is
`weight (n − late) · mic (n)`, where `weight` adds the edges of the intervals: a ramp up at each start and a ramp down at each end.
A ramp has 256 steps, and each weight is a multiple of 1/256, so two ramps add up to one exactly. Each decision carries what the person played, and how
late that was, so that the tapes are a function of the log, the microphone and the strings, and of nothing else.

**The shortest interval is 4,800 samples**, a tenth of a second. A press that would end a recording or a layer sooner is a
bounce of the switch or a slip, and means nothing: what was begun goes on. One rule for a loop and for a layer, and for "Play" and
for "Stop". A loop that short is a buzz and not a loop. It also bounds how many edges can be waiting.

**A button acts when the finger comes down.** A person who plays in time presses in time, and the framework's click comes when the
finger leaves. The framework has a press for this since Prosopon #117, which acts at the touch, says its moment, and drops the click that
follows, wherever it lands. So a press has one moment, and nothing that moved under the finger is pressed. This is so for the disc, for
"Stop", and for "Lower" and "Higher". The rest acts when the finger leaves, and so does the disc where the browser has to open the microphone or give back the
sound: a browser takes only a whole press as the person's leave.

**The disc is one button, also while it waits.** While the browser asks for the microphone, or the sound is about to begin, the disc
takes no press. It is the same element all along, so the press that comes right after the wait is taken: the framework drops a press
on what has only just come. It shows what it showed before it was a button there, with no wheel over it.

**What ends something never becomes what throws something away.** "Stop" is at the right under the disc. When it goes, its
place stays empty. "Clear" is in the upper corner, across the disc from the thumb, and only when the loop is stopped. "Put it back"
takes the place of "Clear", so a slip is mended where it was made. The rows keep their height in every state, so no button moves.

**"Stop" while recording keeps the recording** and makes no sound: "Stopped", and the disc plays it. To throw it away is a second
press, on "Clear".

**The sign in the disc shows what a press will do; the word says what is.** Both ways were drawn and looked at small, as from two
metres: see "What the person sees".

**One question from the page for each frame.** The page asks for a reading, and has one question out at a time. The answer has
the level for the ring, and what the audio thread found out: the result of the clicks, and whether the microphone hears the
loop. The program is told only of news.

**The clicks and the leak are two matches.** *The clicks:* five, of alternating sign, added up over the half second after each, so
that what is not a click cancels. The place of the best match is `late`; a match that does not stand out eight times over the rest
is "not heard". *The leak:* each second, what the loop gave in the last half second against the microphone, at every shift. The strings are not in it, which [`wiring.md`](wiring.md) shows. When three
seconds in a row match at one shift, the microphone hears the loop. A person who plays the same note as the
loop matches too, but not at one shift. Sixteen samples are averaged into one before the match, which leaves it 94 products for a sample.

**Going away.** When the browser holds the sound (its context is suspended), the page presses "Stop" at the sample at which it stood,
and says so. A tab in the background that still sounds is left alone.

### What part 4 settles

**The samples of a tape are whole numbers.** The note before the build kept every layer in the order of a left fold of floats. That order has a
price: a layer cannot go into `base` before its last sample has been heard, and a decision may come a second late, so two
layers in quick succession would have had to be one. Whole numbers have no order to keep. A sample is an `i32` in steps of 2⁻²³,
which is what a microphone of 24 bits gives, and there is room for 256 layers at full loudness. What went: the third tape, the
rule that a quick layer continues the one before it, and the memory of what each write replaced.

**Two tapes, `base` and `last`.** What sounds is their sum, or `base` alone when the last layer is undone. An undo changes the log
and no sample. When a new layer begins, `last` goes into `base`, or away if it was undone. That is done by pages of 256 samples: a page is
settled before the first write on it, and three more for each sample of the clock. The longest loop is settled within 3,750
samples, and no layer is shorter than 4,800. When decisions come in a heap, after the thread stood still, the rest is settled at
once: the tapes are the same.

**A layer keeps how late it is, and is read by it.** `last` holds a sample at the place where the thread was when it came in, and `late` is
taken off when it is read. "Earlier" and "Later" are one press, `Move`, which carries the lateness it chose, as every press does. They change
that number and no sample, so back is exact. Each step is five milliseconds. The lateness that sounds right is the
device's, so the next layers take it and the device keeps it, as it keeps the number of the clicks.

**Each change of what sounds is one fade.** Undo, a move and "Put it back" change the loop in its middle, as "Stop" does. The gate keeps the
256 samples that would have come, and fades from them to what comes now. Before, it could only open and close.

**The laws**, in `crates/flooper/src/tests.rs`. A layer that is undone leaves the loop as if it had never been played, and put back, as if it
had never been undone: for decisions that come up to a second late, while the layer's end still comes in, and with another layer after it. A
layer that is moved lies as many samples further as the number is less, and the loop under it stays.

### What is kept on the device

**What is kept is the loop as it stands, and not its history.** A looper makes up to 23 MB with each layer and throws most of it away. So the page keeps
one *root* in one set of Prosopon's `device`: the *head*, on the pieces of the two tapes that it names, 14,400 samples each, of which a tape has a
whole number. The head is the decisions of the log from the last "Record" on, the names of the pieces, and a number that is greater than that of every
loop before. The device holds a thing while a root names it.

**A loop is there whole or not at all.** A keep replaces the root in one write: the old loop is taken away and the new one added, or neither. So a
page that is closed in the middle comes back with the loop before, and no rule about a write that did not end is needed.

**When.** A recording or a layer is kept when the last of it has come in. The page asks for one piece after another, and the audio thread gives
one only while its tapes lie still. With each it says how many recordings have begun, which is the name of what is on the tapes: if another one
began meanwhile, that copy is given up, and the next one has all of it. "Undo", "Put it back", "Clear", "Earlier" and "Later" change no sample, so
they replace the head alone, on the pieces that the device already has.

**Coming back.** The first picture has the ring and "Stopped", because the program opens with the log that the device held. Any press asks for the
microphone as always, opens the clock at the rate of the loop, gives the tapes to the audio thread, and then does what it says: it plays, undoes or
clears. A recording at one rate cannot sound right at another, so the loop says the rate and not the browser. The log opens a new run, and
the fold of it is the loop, stopped. A loop that was cleared is forgotten when the page opens again: a head with no decisions and no pieces takes its place, a
few bytes that say that it is over. A page forgets it at no other time, for an open page can still put it back.

**A loop that was kept before there were roots.** Such a device has the loop in one of two sets, `flooper 0` and `flooper 1`, each thing by itself.
When the page opens, the head that holds is the greatest of everything that the device has, in the old sets and in the new one. It is kept as the root,
its bytes unchanged, and only when the device has it is what was read taken from the old sets. Keeping a root twice is keeping it once, so a page that ends at any
point does it all again. The old sets are read as they lie, with no write (`web/page/carry.ts`): a device that is full still gives its loop, and keeps it
where it was until there is room. The page does not wait for any of this.

**"Clear" beside another tab.** Who clears the loop in front of them does not mean the loop of another tab. So "Clear" in a tab whose loop is not the
kept one asks nothing of the device. "Put it back" does, as any other press: the loop in front of the person is then the one to keep.

**A tape that is full ends its recording with a press of its own.** Nobody pressed, and the state was a function of the time. But a clock that is gone
has no time, so without the press the log of a full tape would fold to nothing.

**What can go wrong**, a line for each. *No room*, *the browser keeps nothing*, and *another tab took the place*: the words are in the table
of the states below. In each, the next press tries again. Two tabs take the place from each other, and the last one to keep has it. Where two keep at
once, both roots are there, and the greater head holds.

**An answer names the ask that it answers.** An undo while the layer is on its way asks again, and the device answers both. The place is what it
said to the last one (`the_place_is_what_the_last_ask_was_answered`).

**The laws.** A session that is closed and opened gives the samples and the loop that it had, and goes on from them
(`a_session_opens_again_on_the_loop_it_had`). Whatever is beside a whole loop, the one that is found is whole, the greater or the one before
(`a_loop_is_held_whole_or_the_one_before_is`). The scene "a loop is there again after the page was closed" compares every sample of a turn, and
"a loop in a set of before is heard, becomes the root once, and nothing of it is lost" does the same for a loop that was kept the old way.

**The five questions.** *Meaning:* a value that outlives the page, the loop of one root. *Already there:* `device`, for the roots, the bytes and the
answer; the log, for the state. *Law:* open after close is the identity. *By construction:* a root and its pieces are written together.
*What goes:* the second set, the order of forgetting and the set without a head.
The number of the device, how late it is, stays in `localStorage`. It belongs to the device and not to a loop: it is there before the first loop,
and a "Clear" leaves it. Among the roots, each change of it would be a root of its own to replace.

**What was planned otherwise.** The note before the build gave a permission for each piece. The page asks for one at a time and waits, which is the same
with less. It had the number in the set too.

## In time

There is one unknown, `late`: how many samples after its making a sound comes back in through the microphone. It is a
property of the device and not of the person, and it is one number.

- **At first** it is what the browser says: `outputLatency` and the `latency` of the microphone's track.
- **On Linux it is what a JACK server says** of the program's two ports: the longest way in to the one and the longest way out of the other, added. It is asked again ten times a second, and a layer takes the number of the decision that began it. ALSA says nothing, and there it is 0.
- **Set once, by a measurement.** The page plays five clicks and finds the shift at which the microphone matches them best.
  It is a circuit over the same clock, so a test can give it a microphone that is late by a known number.
- **Or by ear.** Where the clicks are not heard, "Earlier" and "Later" move the last layer while it plays. The shift that
  sounds right is the number, and it is kept as the measured one is.
- **The same match finds the speaker that leaks into the microphone**: the microphone looks like our own output, `late`
  samples ago.

The measured number is kept on the device, in seconds, and holds for the next visit. Where the browser keeps nothing, it holds until the page is
closed, and the page says that.

Echo cancelling, noise suppression and automatic gain are turned off in the request for the microphone.

## The types

- `Log`: a list of `Run { opened: Opened, presses: Vec<Pressed> }`, with `Opened { rate, began }` and
  `Pressed { at: Sample, press: Press, source: Source }`, with `Source::{Microphone(Late), Strings}`. Outside its run, a `Pressed` cannot be read out of the log.
  `Press::{Record, Stop, Overdub, Play, Clear, Undo, PutBack, Move}`. `Gain` goes in part 2: a device has a volume.
- `Phase::{Empty(Back), Recording { from, source }, Stopped(Loop), Playing { from, looped }, Overdubbing { from, len, since, source }}`.
  A recording has no length, and a stopped loop has no place, so neither can be written.
- `Loop { len, last: Last, source }`, with `Last::{First, Layer, Undone}`. Only the last layer can be undone or moved, so only the last one is named.
- `Back::{Nothing, Cleared(Loop)}`. "Put it back" after a clear and after an undo is one press and one verb.
- `Stage::{Silent(Log, Quiet), Sounding, Broken}`, with `Quiet::{Ready, Asked(Press), Without(Lack)}`, and `Trouble`, closed sums, for the page and its lines.
- `Place::{Here, Leaving, Kept, NoRoom, Barred, Elsewhere}`: where the loop is, as it stands now.
- `Order::{Decided(Pressed), Click}`, and what the keyboards say, is all that the audio thread is told, and `Reading` is all that it tells.

What goes from the crate that was brought here: `Told`, `Trouble::unlogged`, `Press::Gain`, the copy of a whole loop
inside one block (`Sound::seal`), the writer's thread and its named loops, which nothing read back, and the assumption that a
loop is four seconds. Part 4 names the samples again, by the Prodrome's own name of bytes.

### Five questions for each new concept

**The stamp of a press.** *Meaning:* the sample that the person heard when they pressed. *Already there:* yes. The event
has its moment and the browser has the map to samples; the crate lost it by stamping at arrival. *Law:* any delay of the
messages gives the same tapes. *By construction:* a `Press` cannot cross without an `at`. *What goes:* the stamp in
`Sound::decide`, and jitter in the length of a loop.

**A run.** *Meaning:* one life of an audio clock. *Already there:* it was assumed: one rate as a constant, and instants
counted from 1970. *Law:* the fold of a list of runs is the fold of the last one from where the ones before it left the loop,
stopped. *By construction:* the log gives a `Pressed` only inside its `Run`. *What goes:* instants of 1970 in the store, and
`RATE` in the core. This is entry 7 of the list, "a time does not say whose it is", found again in a log.

**The past.** *Meaning:* the last second of the microphone, and of the strings. *Already there:* no.
*Law:* a decision that comes late leaves the tape that it would have left on time. *By construction:* one function
writes the tape, and one takes it back; a decision that is on time is the case where there is nothing to take back.
*What goes:* a special case for each kind of press that is late.

**The map to what is heard.** *Meaning:* a function from the page's moments to samples that never goes back. *Already there:*
the browser has it, and lets it jump. *Law:* `t ≤ u` gives `heard t ≤ heard u ≤ made`, whatever the browser says in between. *By
construction:* the stamp and the hand have no other way to a sample. *What goes:* a second clock in the reading.

**The last layer.** *Meaning:* the second operand of the outermost addition. *Already there:* the log names its interval.
*Law:* undo and then put back is the identity, on samples; adding the last layer into `base` changes no sample.
*By construction:* the type holds one layer, so a stack cannot grow. *What goes:* a history of tapes.

**The window of an interval.** *Meaning:* `w[a,b)`. *Already there:* no. The crate cuts hard. *Law:* two intervals that
touch add up to their union. *By construction:* every recording passes through one function. *What goes:* a crossfade at the
seam, and a fade at each end of a layer.

**A buffer across a port.** *Meaning:* a buffer. *Already there:* `Queue` and `Latest` mean it, and their types ask for one
memory. *Law:* it reads as the direct buffer would, later, and it is never overrun: a value that does not fit is refused at the
writer's end. *By construction:* bytes to send come only out of a permission. *What goes:* a protocol of our own for each kind of message.

**`late`.** *Meaning:* the shift between the output and the microphone. *Already there:* in part, in what the browser says.
*Law:* with a microphone that is the output, late by any number, the measurement finds the number. *By construction:* it is
in the one function that maps a sample of the microphone to a place in the loop. *What goes:* nothing.

## What the person sees

At the left are drawings at 390 points of width, made before the page. At the right are pictures of the built page, which the
scenes take (`scripts/scene.sh`). A **filled disc means that what you play is being
kept**; an outlined one means that it is not. The word, the sign and the filling each say the state alone, so colour is not
needed. The word is what is; the line under it and the sign above it are what a press does.

The ring is the loop. It begins at the top and goes round as a clock does, and the hand is what sounds now. The last layer
is the outer row of bars, so an undo is seen as it is heard. While recording, the ring is the loop that you would have if
you pressed now: it closes up as you play, and at the press nothing jumps.

| | Drawn before | The page |
|---|---|---|
| **First open.** One button and one sentence. The foot says why the browser will ask. | <img src="drawings/first-open.png" width="220"> | <img src="page/first-open.png" width="220"> |
| **The browser asks.** Recording starts at the yes, so nobody has to press twice. | <img src="drawings/asking.png" width="220"> | <img src="page/asking.png" width="220"> |
| **Recording.** "Stop" keeps the recording and makes no sound. | <img src="drawings/recording.png" width="220"> | <img src="page/recording.png" width="220"> |
| **Playing.**  | <img src="drawings/playing.png" width="220"> | <img src="page/playing.png" width="220"> |
| **Adding.**  | <img src="drawings/adding.png" width="220"> | <img src="page/adding.png" width="220"> |
| **Playing, with a layer.** "Undo" is at the left, in the place that was empty. "Stop" has not moved. | <img src="drawings/playing-with-a-layer.png" width="220"> | <img src="page/playing-with-a-layer.png" width="220"> |
| **The layer is undone.** "Put it back" stands where "Undo" was, until the next layer. The outer bars are gone. | <img src="drawings/layer-undone.png" width="220"> | <img src="page/layer-undone.png" width="220"> |
| **Moved by ear.** While the loop plays: the outer bars move as the layer does, and the line says the number. |  | <img src="page/moved-by-ear.png" width="220"> |
| **Stopped.** The ring is pale and has no hand. "Clear" is in the corner, away from where "Stop" was. | <img src="drawings/stopped.png" width="220"> | <img src="page/stopped.png" width="220"> |
| **Cleared.** The first page, with the way back where "Clear" was. | <img src="drawings/cleared.png" width="220"> | <img src="page/cleared.png" width="220"> |
| **Back after closing.** The loop is there, stopped, because a browser lets no page sound before a press. | <img src="drawings/come-back.png" width="220"> | <img src="page/back-after-closing.png" width="220"> |
| **Setting the time.** In a fold, because most people set it once or never. | <img src="drawings/timing.png" width="220"> | <img src="page/timing.png" width="220"> |
| **The clicks were heard.** The number, and what it is for. |  | <img src="page/timing-heard.png" width="220"> |
| **The clicks were not heard.** What to try, and the way by ear. | <img src="drawings/timing-not-heard.png" width="220"> | <img src="page/timing-not-heard.png" width="220"> |
| **No microphone.**  | <img src="drawings/no-microphone.png" width="220"> | <img src="page/no-microphone.png" width="220"> |
| **The person said no.**  | <img src="drawings/refused.png" width="220"> | <img src="page/refused.png" width="220"> |
| **The speaker leaks into the microphone.**  | <img src="drawings/speaker-leaks.png" width="220"> | <img src="page/speaker-leaks.png" width="220"> |
| **A deadline was missed.**  | <img src="drawings/missed.png" width="220"> | <img src="page/missed.png" width="220"> |
| **The phone put the page away.** Going away is a "Stop", so the loop waits. Where nothing sounded and nothing was recorded, nothing was stopped, and no line says so. | <img src="drawings/was-away.png" width="220"> | <img src="page/was-away.png" width="220"> |
| **The sound takes no more presses.** The press changed nothing, and the line says so. |  | <img src="page/held-up.png" width="220"> |
| **A press came more than a second late.**  |  | <img src="page/behind.png" width="220"> |
| **The sound broke.** What was kept is there when the page is opened again. |  | <img src="page/broken.png" width="220"> |
| **Kept.** The line at the foot says it, and nothing else changes. Until then it says only that no sound leaves this device. |  | <img src="page/kept.png" width="220"> |
| **No room on the device.** The loop plays on. | <img src="drawings/not-kept.png" width="220"> | <img src="page/no-room.png" width="220"> |
| **The browser keeps nothing**, as in some private windows. |  | <img src="page/not-kept.png" width="220"> |
| **Forgotten.** Opened again after "Clear": the first page, and nothing of the loop is on the device. |  | <img src="page/forgotten.png" width="220"> |
| **Another tab took the place.** |  | <img src="page/another-tab.png" width="220"> |
| **Cleared beside a tab that keeps its own.** The loop of the other tab stays. |  | <img src="page/cleared-beside-another-tab.png" width="220"> |
| **At night.** | <img src="drawings/dark-adding.png" width="220"> | <img src="page/dark.png" width="220"> |
| **Wide.** | <img src="drawings/wide-playing.png" width="360"> | <img src="page/wide.png" width="360"> |
| **On its side, and on a small phone.** | | <img src="page/side.png" width="360"> <img src="page/small.png" width="180"> |

**A microphone that goes away while the sound runs** costs no loop, and the page need not be opened anew. The press that records asks for it again, and is done when it is there. What records nothing, "Press to play", "Stop" or "Undo", needs none. Who does something else while the browser asks, as a "Stop", no longer waits to record.

| | By day | By night |
|---|---|---|
| **It went away.** The loop plays on. | <img src="page/lost-playing-light.png" width="220"> | <img src="page/lost-playing-dark.png" width="220"> |
| **A press on the disc, and the browser asks.** It is the same picture from the press until the answer. A browser that was told to remember does not ask, and then it stands for a moment. The loop plays on, and "Stop" stands. | <img src="page/lost-asked-light.png" width="220"> | <img src="page/lost-asked-dark.png" width="220"> |
| **Given again.** The press is done now, as if it was made at this moment. | <img src="page/lost-given-light.png" width="220"> | <img src="page/lost-given-dark.png" width="220"> |
| **The person said no.** Each press asks again. | <img src="page/lost-refused-light.png" width="220"> | <img src="page/lost-refused-dark.png" width="220"> |
| **There is none.** | <img src="page/lost-missing-light.png" width="220"> | <img src="page/lost-missing-dark.png" width="220"> |
| **It went away while it records**, the first time or again. The press still ends the recording. | <img src="page/lost-recording-light.png" width="220"> | <img src="page/lost-recording-dark.png" width="220"> |

**The sign: what is, or what a press does?** The upper row is the drawings, where the sign shows what is. The lower is the page, where it shows
what a press does. Seen this small, the upper row has a triangle over "Press to add" and a square on a loop
that is stopped already: a triangle and a square are what everybody has learned as buttons, so they read as what a press does, and it
does something else. The lower row needs no explanation. The word, which is larger, says what is.

<img src="page/signs.png" width="402">

What changed between the first drawings and these: the line of trouble stood above the buttons and pushed them down, and
now it stands below them. "Stop" was in the middle when it was alone and moved when "Undo" came, and now each of the two
has its own side. The disc of the waiting state said "Say yes", which reads as something to press; now it says "Waiting".
The disc and its word grew, because the word is what is read from a distance.

What changed between the drawings and the page: the sign, as above. "Clear" went from the place of "Stop" to the corner. The first page
says "Ready" and "Press to record" where it said "Record", so that the word is what is in every state. The fold got the numbers that the
plain page of part 2 had under "More". That page is gone.

Since then the choice of what is played stands under the buttons. The states of the strings are in [`instrument.md`](instrument.md).

### The states of pressing the one button

| State | What the person sees |
|---|---|
| Before | The word of the state, and what a press does. |
| Just tapped | The disc fills or empties, and the word changes. No picture waits for the audio thread, because the page decides. |
| On its way | Nothing more. The sound follows within the time that the device needs. |
| Kept on the device, no network | The same. There is no network in this program after the page is open. |
| Refused | Only the microphone can be refused: "The browser does not let this page use the microphone. Allow it beside the page's address, then press again." |
| On its way to the device | Nothing. The loop plays, and the foot changes when the device has it. |
| Kept | "This device keeps your loop. No sound leaves it." |
| No room | "This device has no room to keep your loop. Free some space and press again, or your last recording is gone when you close the page." |
| Barred | "Your browser does not keep your loop. It is gone when you close the page. A window that is not private may keep it." |
| Another tab | "Another tab changed what this device keeps, and your loop is not kept now. Press again to keep this one instead." |
| Back after closing | "Stopped", "Your loop is still here.", and the ring as it was. |
| Done | The state itself. No notice. |
| Undone | "Undo" for a layer, and "Put it back" for an undo and for a clear. |
| Pressed twice by a slip | A second press within a tenth of a second means nothing. What was begun goes on. |
| "Undo" while a layer is being added | The place is empty. A layer is finished first, and then "Undo" takes it away. |
| "Put it back" after a new layer or a new recording began | It is gone. The new one is written where the old one was. |

"Undo", "Put it back", "Stop" and "Clear" have the same lines. Each changes the ring at once, and none asks "are you sure".

### Two simplicities

*Behavior.* Simpler than the panel of the crate that was brought here: four buttons and a gain become one button and two places. One verb brings back
what an undo or a clear took. The person has to learn one more thing than on a pedal: only the last layer can be undone.

*Code.* One writer in place of two threads that agree. More code in one place: the map from a microphone's sample to a
place in the loop has a window and a shift, where it was one addition.

## The window

The Linux window shows the page's picture. This part was written before its code; the end of it says what came out otherwise.

**What it means.** A looper is seen as two functions, and neither knows its host.

```text
face  : (Phase, Instrument) → Face    the word, the sign, the look, and what stands in each of the four places to press
ring  : (decisions, readings) → bars and a hand, at a sample
page   = HTML   ∘ (face, ring)        window = Scene ∘ (face, ring)
press  = face at a place              so one place gives one press in both
```

**The types**, all in `crates/flooper`, which knows no browser and no window:

- `Face { look: Look, sign: Sign, word, say: Option<…>, disc: Act, choice: Option<Instrument>, corner, layer, stop: Option<Act> }` and `Act { words, press }`. `Face::of(phase, plays)` is the one match
  on the phase that says the state and what a press does. The places are fields, so a place cannot be given twice; `None` is a place with nothing in it, which the page draws too.
- `Spot::{Disc, Corner, Layer, Stop}` names a place, and `Face::at(spot)` is what stands there. A finger, the mouse and a key all name a spot.
- `Fault::{HeldUp, Behind, Gap, Leaks}`: what can go wrong with the sound on any host, with its words. What only a browser can say stays in the page.
- `Ring` moves as it is, and with it `Watch`: the map to what is heard, the ring and the last reading, from which it follows what went wrong. The page's `Watch` keeps
  what is the port's: bytes in, news out.

**The hypothesis, tested on paper.** Before the sound begins, the page has a stage of its own (`Stage::Silent`), with words for a loop that the device kept. Those words are
`Face::of(phase.reopened(), Microphone)`, so that is no second list. Three things stop a complete union, and each is a type:

| What | What stops it |
|---|---|
| "Waiting" and its microphone, "Silent" | They are no function of the phase: the browser is asked, or the sound broke. They stay in the page. |
| The fold "Do layers sound late?" | It is a function of the phase and of measurements that the window does not make. It stays in the page. |
| Where a thing stands, and its shape | The page says it in CSS, the window in points and Typst. The words and the ring are one. Of what both draw, the signs' outlines are written twice, and so is the red of what is kept; the other colours are the look's. The piano's keys, which only the page draws, are white and black of their own. |

**How the window draws.** What stands still is typeset: the dotted line, the disc with its sign and words, the three buttons, the choice, the lines under it and the foot, eight places. A layer
is named by what it says, the theme and the width of the window in pixels, so a night or another screen is a new name and nothing is marked dirty. Typst runs on a thread of its own, which
a frame wakes and never waits for. The bars and the hand are fills at an angle. The canvas writes the pixels of the window itself and has no path, no mask and no
second buffer, so a frame allocates nothing.

**What belongs in Prosopon**, and what does not:

- *A fill with a frame of its own belongs in `scene`.* The law says why: a fill placed by `f` is a group placed by `f` that holds the plain fill. It is the case of a group that needs no heap, and every canvas and
  every painter has it. It takes an `Affine` and not a `Frame`: a `Frame` keeps its inverse for the hit test, and a fill holds no point. It also has round corners, because the hand has a round end
  and a knob, and nothing that is a union of rectangles has.
- *Pages as pixels belong in `typeset`*, as a feature, beside pages as SVG. The compiler, its fonts and its files are there and private, so an application would have to write the whole world again.
- *The `scene::Typeset` over it stays here.* What a content's document is, and what to do with one that does not compile, are the application's. That is twenty lines, and `typeset` does not have to know `scene`.

**The five questions.** *`Face`.* Meaning: a function of the phase and of what the person plays. Already there: yes, inside `looping`, mixed with HTML. Law: `page = HTML ∘ face`; the page's pictures do not change. By construction: the window has no word of its own to get wrong, but for what is missing on Linux alone: a sequencer, or a microphone when it starts.
Goes: `STOPPED` and the match in `silent`, `label`, `name` and `BUTTONS` in `panel.rs`. *`Spot`.* Meaning: a place where one can press. Already there: as the page's `corner`, `layer` and `stop`.
Law: a key and a pointer on one spot are one press. By construction: a press comes only out of `Face::at`, so what does not stand there cannot be pressed. Goes: seven letters that each named a decision, whether or not it was offered.
*`Fault`.* Already there: as four of the page's `Trouble`. Goes: a line on the standard error that nobody read.

### What the person sees in the window

The window is the page at 390 by 680 points, without what is the browser's. The ring and the buttons stand 20 points higher than there, which makes room for the choice and one thing under it. The states of the strings are in [`instrument.md`](instrument.md).

| | By day | By night |
|---|---|---|
| **First open** | <img src="window/day-first-open.png" width="180"> | <img src="window/night-first-open.png" width="180"> |
| **Recording** | <img src="window/day-recording.png" width="180"> | <img src="window/night-recording.png" width="180"> |
| **Playing** | <img src="window/day-playing.png" width="180"> | <img src="window/night-playing.png" width="180"> |
| **Adding** | <img src="window/day-adding.png" width="180"> | <img src="window/night-adding.png" width="180"> |
| **Playing, with a layer** | <img src="window/day-playing-with-a-layer.png" width="180"> | <img src="window/night-playing-with-a-layer.png" width="180"> |
| **The layer is undone** | <img src="window/day-layer-undone.png" width="180"> | <img src="window/night-layer-undone.png" width="180"> |
| **Stopped** | <img src="window/day-stopped.png" width="180"> | <img src="window/night-stopped.png" width="180"> |
| **Cleared** | <img src="window/day-cleared.png" width="180"> | <img src="window/night-cleared.png" width="180"> |
| **The sound takes no more presses** | <img src="window/day-held-up.png" width="180"> | <img src="window/night-held-up.png" width="180"> |
| **A deadline was missed** | <img src="window/day-missed.png" width="180"> | <img src="window/night-missed.png" width="180"> |

| State | What the person sees |
|---|---|
| First open | "Ready", "Press to record", and "Press, play something, and press again to hear it come round." No sentence on a permission. The foot says "No sound leaves this device." |
| Before | The word of the state, and what a press does. |
| Just tapped | The ring and the hand in the frame of the press; the disc and its word a frame or two later, when they are typeset: `--example measure` prints how long that takes, about 3 ms. The old disc stands until then. |
| On its way | Nothing more. |
| Kept on the device, no network | There is no such state: the window keeps no loop, and has no network. It says nothing of it. |
| Refused | "The sound is held up, and this press was not taken. Wait until it plays, then press again." Nothing else changes. |
| Something went wrong with the sound | The page's words, until the next press: the gap, the loop in the microphone, the piece that is missing. |
| Done | The state itself. |
| Undone | "Undo" and "Put it back", where the page has them. |
| At night | The dark colours, when the desktop says so, also while the window is open. |

Keys: the space bar and Enter press the disc, as on the page. `S` presses "Stop", `U` the place at the left and `C` the corner. The arrows to the left and to the right choose what is played. A key presses what stands in its place, and nothing where nothing stands. Escape quits.

**Two simplicities.** *Behaviour:* one large button in the place of four, and one meaning for a press, wherever it is made. "Record" can no longer throw away a loop that plays. *Code:* one match with words
where there were three. More code in one place: the canvas draws a round corner at an angle by itself, where it called a library that allocates.

### The same scene on a canvas

The page's ring is this scene too, painted on a canvas of the browser. `Ring::draw` in `crates/flooper/src/ring.rs` is the one description of it: the 180 to 360 bars and the three fills of the hand, in a measure
of its own. The window places it among its other fills, and the page gives it a canvas.

The view names the ring as a part of the page's own, and `canvas.parts` of Prosopon keeps the canvas, its size and the frames. In each frame the script asks the module for the ring at the sample that is heard now, with the
four colours that the style gives, and paints the numbers that come back: twelve for each fill. So a fill's colour is a number in both hosts, and the names of the colours stay in the page's style.

The hand says where the loop is and the bars grow with what is heard, so the ring goes on also for a person who asked for less motion: the page says that it is a reading, in `web/page/main.ts`.

*What it costs in each frame.* The script of one frame took 0.4 ms in the middle and 0.5 ms for the slowest twentieth when `ring.ts` drew it. It takes 0.6 ms and 0.8 to 0.9 ms now. That is headless Chromium without a
graphics card, over 12 seconds of play with a layer, twice each. A frame has 16.7 ms, and 720 were drawn in the 12 seconds both times. On a phone nobody has measured it.

### What came out otherwise

- **A press on the place, not on the words.** For as long as a button's new words are typeset, a frame or two, it shows the old ones. What it does is already what the face says.
- **A region is not what was drawn.** The disc is a region for each point of its height, and a button's region is the size of its layer.
- **`Trouble` of the page holds a `Fault`.** The note left the page's own sum alone, and then the four faults stood in two lists.
- **The map of what is heard and the ring have fixed room.** Both grew while a loop was recorded, and a frame of the window allocated. A test found the first.
- **A touch screen presses too**, and a key that was down when the window came to the front does not.

*What the window still does not do.* The card does not say which sample is heard, so a press is stamped with the last one that was made. And the window does not measure how late the device is: it believes a JACK server, and through ALSA a layer comes round late by as much.

**Who asks what.** Conal Elliott: say both hosts as a composition, and test the equation on the page's pictures. Edward Kmett: a fill with a frame is a group's image; give the law, not the feature. Alexis King: a press is taken out of what
stands, never out of a key. Justin Le: `Face` is a record of places, so both hosts are maps over it. The Rust maintainers: the core gets no dependency. The person with the guitar: the button is as large as on the phone.

**The order.** 1. This note. 2. `ring` and `watch` to the core. 3. `Face`, and the page draws it. 4. The library's diff, posted. 5. The canvas, the panel, the typeset parts; `font.rs` goes. 6. The night. 7. The pictures, the measurements, the documents.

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
   port, the runs, the stamp and the one writer. A plain page that records and plays. The law that the worklet and `Stepped`
   give the same samples.
3. **The page a person uses.** The window, `late`, the hand, every state above but those of a layer's undo, drawn from the built
   page. "What part 3 settles" says what the drawings had left open.
4. **Layers, undo, and the loop kept on the device.** First undo and the moves by ear, on two tapes; then the loop in the browser's storage.
5. **`what-was-missing.md`, finished**, in the order of what each entry cost.

Beside the looper stands a second page, at `/string/`, which the choice "Strings" links to. It plays the strings of one key from their equations, on an audio thread and with a sound of its own, and it shares with the looper the build, the
server and the crate `strings`. The looper does not play what it shows: [`strings.md`](strings.md) says what is missing for that.
