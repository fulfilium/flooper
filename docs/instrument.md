# The instrument in the looper

How the strings of [`strings.md`](strings.md) get into the loop, and what a person sees of them. This note was written before the code. It comes in two pull requests: first the sound's way into the loop, then the page.

## What the person sees

One choice stands under the disc: **Microphone** or **Strings**. It says what the person plays, so it says both what they hear of themselves and what the next recording is made of. The page opens on "Microphone", and is then the page of before.
A press on "Strings" starts the sound, and asks for nothing. Under the choice stand the keys that a finger can touch, one line that says what plays, and a button for a keyboard.
Everything above the choice stays: the disc, "Undo", "Stop" and "Clear" do to a layer of strings what they do to any layer.

| State | What the person reads |
|---|---|
| Nothing plugged in | "Touch the keys, or play the letters A to L." On a device without a keyboard of letters: "Touch the keys." And the button "Use a MIDI keyboard" |
| Asked for permission | "The browser asks for your MIDI keyboards." The button is gone until it is answered; the keys play meanwhile |
| Allowed, and none is there | "Plug a MIDI keyboard in, and it plays." |
| Refused | "The browser does not let this page use MIDI keyboards." "Allow them beside the page’s address, then press again." The button stands |
| No way to a keyboard here | "This browser has no way to a MIDI keyboard." "The keys here play, and another browser may have one." There is no button, for a press could change nothing |
| Playing | The key under the finger lights at once. With a keyboard: "Osmose plays.", by the name that the system gives it |
| Recorded into the loop | "Recording" and "Adding" as before; the ring grows with what the strings give. When it comes round, it is what was heard |
| Undone | The layer is gone from the ring and from the loop, and "Put it back" stands. What the fingers hold still sounds: it is not in the loop |
| The microphone is refused | As before, and "Strings" can still be chosen. The strings need no microphone |
| Back to "Microphone" | The fingers let go, and the strings die away as strings do. The first time, the browser asks for the microphone |

While something is recorded, the choice is not there: a recording is made of one thing.

**Which behaviour gets simpler:** the instrument works with no permission at all, and there is no volume, no mix and no "monitor" to set. **Which gets more complicated:** there is one more choice, and the page is longer when it is made.

**The window on Linux** draws the page's picture. It does not get the choice in these two pull requests: it records the microphone, as before. The third brings it there, with the keyboards that ALSA already gives.

## What it means

```text
strings  : ℕ → ℝ       what the instrument gives at each sample of the audio clock, both ears together
mic      : ℕ → ℝ       as before
came s   : ℕ → ℝ       came (Microphone late) n = mic (n + late)      came Strings n = strings n
layer s a b (p)        = Σ over n ≡ p (mod len) of  w[a,b)(n) · came s (from + n)
out (n)                = loop ((n − from) mod len)  +  strings n
```

A layer has a **source**. That is the whole change: `late` was a number that every layer had, and it is now what a microphone has. The strings are made on the clock that plays the loop, so what is heard with the sample `n` of the loop *is* the sample `n` of the strings, and nothing has to be measured.

- **What was heard is in the loop.** While strings are recorded, the tape holds at each place the sample that the strings gave to the loudspeaker with that place, rounded to the tape's steps of 2⁻²³. The 256 samples at each end are faded, as every layer's are. Where the browser leaves out a block, the strings ring on through it, in the loop too. *Law*, for any decisions that come up to a second late.
- **Undo takes it out bit for bit**, by the law that was there: a layer of strings is whole numbers on the same tape.
- **A layer of strings is never moved.** "Earlier" and "Later" are about a microphone, so `Move` means nothing on it, by the fold of the log.

**One thing at a time, and not both.** I weighed recording the sum of the two. A microphone beside a loudspeaker hears the strings again, later, so a layer of both has every note twice; and with headphones it adds the noise of the room to an instrument that has none. Who wants a voice and strings together records two layers, and can undo one.

**One ear.** The tape is mono, and the strings have two ears. The two are averaged before the loop, so that the loop gives back what was heard: with stereo beside a mono loop, the instrument would jump to the middle each time it comes round.
A tape with two ears is 23 MB more and doubles what a device keeps. That is a change of its own, for the microphone too.

## The types

- `Source::{Microphone(Late), Strings}` stands in `Pressed`, `Phase`, `Loop` and `Layer` where `Late` stood. Its lateness is a function: none for the strings.
- **Stored:** the field `late` of a press is the number, or `None` for the strings. Every print that a device holds still reads as what it was, and nothing is migrated.
- `Both<T> { microphone, strings }`: the two things that can be recorded. The tape keeps the last second of both, since a decision that says which one comes late; and a reading says how loud both are, since the ring draws the one that is recorded.
- `Sound` has the instrument in it: `Played`, then `Loud`, as they were built. It adds the strings to its output and hands both samples to the tape.
- `Session::choose(Instrument)` says what the next recording is made of, beside `set_late`.

**Rates.** A browser counts at the rate of its loudspeaker: 16,000 samples a second in some headsets, and 384,000 in some cards. The strings refused all below 32,000 and above 192,000. The law that needs a bound is that the bridge gives no energy, `|u|² ≤ 2`; at 8,000 it is 0.23. So the strings take 8,000 to 768,000, and the page needs no state "no strings on this device". Two limits stay: at 8,000 the highest keys are silent, since none of their partials fits, and at 384,000 a block of the hard performance takes longer than it lasts.

**When a note acts.** At the first sample that is made after it has arrived. The loop holds what was heard, so nothing is late against it; what a hand feels is the time from the key to the sound, and every wait would add to that. *The price:* notes are uneven by as much as the browser makes at once: a block, 2.7 ms at 48,000 samples a second, or more where a device asks for several.
On Linux `Beat` spends one block to make them even.

**What the audio thread cannot take at once.** A page that was held up sends all that waited. The script of the audio thread keeps what is over the 256 that fit, in order, and gives it before the next block: a lost release would be a note that never ends. A decision waits for a permission (`clocked::Sends`), and a note does not: with none left the page would have to hold it, and the wait would only move.

**For the page, from the sound's side.** While the browser holds the sound, the page tells nothing of the keyboards, and all fingers let go when that begins; else all that was pressed meanwhile would strike at once. And the warning that the microphone hears the loop is about layers of the microphone, so it does not stand while the strings are chosen.

**What goes:** the field `late` in four types.

## What was measured

`scripts/scene.sh strings` prints it, on the machine of `strings.md`, which others share. The hard performance goes through the module of the audio thread as an MPE keyboard says it, while a loop of two seconds is recorded and a layer goes over it to the end. The table is from the page's thread, for a page cannot time the other. The strings run 9,505 modes, and a block has 2,667 µs.

| µs for a block, in Chromium | median | 99.9th | worst |
|---|---|---|---|
| The first run, while it still compiles | 1000 | 3600 | 19100 |
| Three runs after it | 900, 900, 1400 | 2400, 2400, 2900 | 3700, 3400, 4600 |
| Each block at its best of those three | 800 | 1700 | 2200 |

- The strings alone take as much, within what the machine varies. In six other measurements of the last row, the worst was between 1600 and 3300 µs. The slowest blocks are those in which all dampers fall.
- **On the audio thread, in time**, with the same loop and layer, in four runs Chromium counted no sound that was not ready in the fourteen seconds. Before, without a loop, it had counted none in one run, and 19 in another. So the hard performance is at the edge of this machine. A phone was not tried.
- With silence, a meter fell to the smallest number that a float has and stayed there, and each block cost 7 µs more for ever (natively, with a program that is not kept). It now falls to zero.

## Files

The first pull request changes the looper's core, the browser's audio thread, their laws and the scenes that compare and time them. The second has the page: the choice, the keys, the letters, the keyboards' permission, and the pictures of the states above.
