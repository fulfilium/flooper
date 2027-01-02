# flooper

An audio looper that you play in the browser. Press the button and play a few seconds. Press it again, and what you
played comes round and round while you add more on top.

## Play it

With [Nix](https://nixos.org) installed:

```
nix run .
```

serves the page at `http://127.0.0.1:8788`, on this machine alone. `nix run . 9000` takes another port. Wear headphones, so
that the loop does not come back in through the microphone. A loop is at most a minute long.

The first time, Nix asks whether it may use this project's cache. Say yes, and on x86-64 Linux it downloads what `main` last built.
Otherwise it compiles the program, which takes some minutes.

Press the disc to record, and again when the loop should come round; again to add to it, and again when the layer is done. A press counts
when your finger comes down. The space bar and Enter press the disc too. "Undo" takes the last layer
away. "Stop" stops the loop, and then "Clear" throws it away. "Put it back" brings back what either of them took, until you record again.

Under the disc you choose what you play: "Microphone" or "Strings". The strings are an instrument that is computed, and need no permission. Touch the keys on the
page, or play the letters A to L. "Use a MIDI keyboard" asks the browser for the keyboards that are plugged in. A finger that slides to a side bends its note, and one that
slides up bows it. An MPE keyboard does the same with its own fingers. What you play goes into the loop as you hear it.

"One key", beside the strings, leads to another page. There you strike the three strings of one key with a hammer, hear it, and read the equations that
make that sound, with a diagram of them and the signals of the stroke you just heard. One of the equations, `hit`, has
two forms: choose "Rings on" or "Dies sooner" at the foot, also while the strings sound. They sound on, and the page shows the equation
that changed. It is one key of its own and not the instrument that the looper plays.

If your layers come round late, open "Do layers sound late?". While a layer plays, "Earlier" and "Later" move it until it is in time. When the
loop is stopped, the page can also play five clicks and hear when they come back in through the microphone. Either way every later layer is
set the same. It is done once for a device.

Your loop is there again when you open the page the next time: the browser keeps it on this device, one loop for all tabs. The line at the foot of
the page says when it is kept. A new recording or "Clear" takes its place.

Only the last layer can be undone. It is tried in Chromium 154 only.
[`docs/design.md`](docs/design.md) says what a looper means, shows each state of the page and gives the order of the work.

## Try it on Linux

```
nix run .#linux
```

opens a window with the page's picture, and a press in it does what the same press does on the page. Choose "Strings" to play them from the MIDI keyboards that are plugged in, or will be; the window has no keys of its own. It is dark when the desktop is.
The space bar and Enter press the disc, `S` presses "Stop", `U` the button at the left and `C` the one in the corner, and the arrows to the left and to the right choose what you play; escape quits. A loop
is at most a minute long, and is gone when the window closes. When it closes, it prints how many decisions its log has and the blocks that missed their deadline.

The sound goes through JACK when a server answers at 48 kHz, and on most desktops PipeWire does. The server says how late your sound card is, so a layer lies where you played it, as far as the server knows the card. The program joins itself to the first microphone and the
first pair of loudspeakers; join another program's sound to its port `microphone`, with `qpwgraph` or `pw-link`, and that goes into the loop. When none answers as the program starts, or it runs at another rate, the sound goes through ALSA to the default sound card,
which must give 32-bit floats at 48 kHz. ALSA does not say how late the card is, so a layer comes round late by as much. The terminal says which of the two it is. This build speaks to PipeWire alone, and beside a jackd it tries ALSA.

Without a microphone the window says so, and the strings still play. When the card or the server goes away, the window says it, keeps your loop, and goes on when it is back. It waits for a server that was quit, so that the server finds the card free; to go on without one, close the window and start again, and the loop is gone then.

From a checkout, `cargo run --release -p flooper-linux` takes the JACK library that the system has. Where that is jackd's and PipeWire runs, `pw-jack cargo run --release -p flooper-linux` takes PipeWire's.

## Measure it

On the page, stop the loop and open "Do layers sound late?". It says how long the last press took to its sound, the longest that one took, how late a press may come and surely lose nothing, how often the browser
had no sound ready in time, and, after the clicks, how long a sound takes to come back in through your microphone. The first is by the browser's own account of its delay, and leaves out what it does not know of your loudspeaker.

```
nix develop --command scripts/scene.sh minute
```

plays for a minute in a browser with a file as its microphone and prints the same, and the time between two frames.

```
nix develop --command scripts/scene.sh late
```

prints how long the longest audio block takes when presses arrive a second late. The page `measure.html`, beside the looper's, measures the same on a phone ([`late.md`](docs/late.md)).

```
nix develop --command scripts/scene.sh keys
```

takes about twenty minutes, and prints how long a block takes on the browser's audio thread when all 88 keys are one circuit, beside the looper's strings and body, and how many blocks were slow ([`strings.md`](docs/strings.md#what-it-takes)).

```
nix develop --command cargo run --release -p flooper-linux --example measure 60
```

runs a minute of play on the Linux program's driver, with no sound card, and prints the blocks that missed their deadline, the delay from a
press to its sound, how long the frames took, and what the audio blocks allocated. Then it says how long a block takes while a layer is recorded over a full tape, of the microphone and of all 88 strings. `-p flooper --example log_cost` prints what the log costs.

```
nix develop --command cargo run --release -p flooper --example wav target/strings
```

writes four files to listen to: single notes, a slow chord, what fingers do to a string, and the performance that the strings are measured with. `-p strings --example measure`
prints what it costs, `--example sound docs/strings` measures how it sounds, and `scripts/scene.sh strings` plays it in Chromium.

## Check it

```
nix run .#check
```

runs what CI runs: format, clippy, the tests with the looper's laws, the build of the Linux program, the build of the page, and
the scenes in a browser.

```
FLOOPER_SHOTS="$PWD/pictures" nix develop --command cargo test -p flooper-linux each_state
```

draws twenty states of the Linux window into `pictures`, without a display, by day and by night. `FLOOPER_WIDE=780` draws them for a screen with two pixels for
a point.

## What it does not do, and will not

No metronome, no effects, no tempo and no library of loops. It has no export yet; [`docs/circles.md`](docs/circles.md) says how sound files and projects are meant to be.

## What comes next

The looper has one loop with layers. It gets as many circles as you want, which stay together. `/circles/` is a page to try them before they are built: you play strings or your
microphone into as many circles as you like, and nothing is kept. [`docs/circles.md`](docs/circles.md) says what they mean.

## The parts of this repository

| | |
|---|---|
| `crates/flooper` | The log of what the player decided, the audio thread's circuits, the ring, and what the looper says and offers in each state. No driver is in it. |
| `crates/flooper-page` | The page's program: what stands, what it does with the browser, and the looper's picture as HTML. |
| `crates/flooper-worklet` | The looper as the module of the browser's audio thread. |
| `crates/strings` | Struck strings, computed: events in, two channels of samples out. The looper's audio thread plays them and records them. `written.rs` is the strings and hammers of one key or of all as a circuit that can be read. The page of one key plays it. |
| `crates/mpe` | What the hands on a MIDI keyboard do, with MPE: bytes in, events out. |
| `web/page` | The page's script: the audio clock and the worklet, and what the device keeps. |
| `crates/hands`, `web/hands` | What two pages have of the hands: the keys as they are drawn, the hands on them and on MIDI keyboards, and the way to the microphone. |
| `crates/string-page` | The page of one key: the reading of a circuit as a diagram, what a person sees of it, and the pictures of its signals. |
| `web/string` | That page's script: the player of a circuit's module, on the audio thread and on the page. |
| `crates/circles` | The circles of the page to try: what each press does to them, the band that plays there, and their laws. |
| `crates/circles-page`, `crates/circles-worklet`, `web/circles` | That page: its program and what a person sees, its audio thread, and its script. |
| `web/e2e` | The scenes that a browser plays; `scripts/scene.sh` runs them. |
| `crates/flooper-linux` | The Linux program: the window, which shows the page's picture, the sound card through JACK or ALSA, and the MIDI keyboards. |
| `nix run .#check` | Runs what CI runs. |
| [`docs/design.md`](docs/design.md) | What a looper means, and what a person sees. |
| [`docs/circles.md`](docs/circles.md) | What many circles mean, what a person sees of them, and in which order they are built. |
| [`docs/late.md`](docs/late.md) | What a press that arrives late means, how late it may come, and what is lost after that. |
| [`docs/wiring.md`](docs/wiring.md) | How the parts of the sound are joined, what the root says of itself, and what that showed. |
| [`docs/strings.md`](docs/strings.md) | What the strings mean, why they are a bank of modes, what was measured, and what is missing before they could be equations. |
| [`docs/keyboards.md`](docs/keyboards.md) | How a MIDI keyboard plays the strings, in the browser and on Linux. |
| [`docs/instrument.md`](docs/instrument.md) | How the strings get into the loop, and what a person sees of them, on the page and in the Linux window. |
| [`docs/what-was-missing.md`](docs/what-was-missing.md) | What the two libraries did not serve. |

It is the third application on [Prosopon](https://github.com/fulfilium/prosopon), the page framework, and the
[Prodrome](https://github.com/fulfilium/prodrome), the event store. It is there to be played, and to find out what the two
libraries lack when a program has to be on time: sound 48,000 times a second, a picture at the screen's own rate, and what
a person decides, all in one program.

No sound leaves your device.

## Licence

MIT or Apache-2.0, as you prefer.
