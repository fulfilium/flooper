# flooper

An audio looper that you play in the browser. Press the button and play a few seconds. Press it again, and what you
played comes round and round while you add more on top.

**The page is not built yet.** What works today is the looper as a program for Linux, with a window and a sound card. The
page's audio thread is next. [`docs/design.md`](docs/design.md) says what a looper means, shows each state of the page and
gives the order of the work.

## Try it on Linux

With [Nix](https://nixos.org) installed:

```
nix run .#linux
```

It takes the default sound card, which must give 32-bit floats at 48 kHz in and out. Wear headphones, so that
the loop does not come back in through the microphone. `r` records, `s` stops, `o` adds on top, `p` plays; escape quits. A loop
is at most a minute long. When it closes, it prints how many decisions its log has and the blocks that missed their deadline.

## Measure it

```
nix develop --command cargo run --release -p flooper-linux --example measure 60
```

runs a minute of play on a driver with no sound card, and prints the blocks that missed their deadline, the delay from a
press to its sound, and what the audio blocks allocated. `-p flooper --example log_cost` prints what the log costs.

## Check it

```
scripts/check.sh
```

runs what CI runs: format, clippy, the tests with the looper's laws, and the build of the Linux program.

## What it does not do, and will not

No metronome, no effects, no several tracks, no tempo, no sharing, no export and no library of loops. One loop with layers.

## The parts of this repository

| | |
|---|---|
| `crates/flooper` | The log of what the player decided, and the audio thread's machines. No driver is in it. |
| `crates/flooper-linux` | The Linux program: the window with its panel, and the sound card. |
| `scripts/check.sh` | Runs what CI runs. |
| [`docs/design.md`](docs/design.md) | What a looper means, and what a person sees. |
| [`docs/what-was-missing.md`](docs/what-was-missing.md) | What the two libraries did not serve. |

It is the third application on [Prosopon](https://github.com/fulfilium/prosopon), the page framework, and the
[Prodrome](https://github.com/fulfilium/prodrome), the event store. It is there to be played, and to find out what the two
libraries lack when a program has to be on time: sound 48,000 times a second, a picture at the screen's own rate, and what
a person decides, all in one program.

No sound leaves your device.

## Licence

MIT or Apache-2.0, as you prefer.
