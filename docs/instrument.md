# The instrument in the looper

How the strings of [`strings.md`](strings.md) get into the loop, and what a person sees of them. This note was written before the code. The sound's way into the loop came first, then the page, and then the window on Linux.

## What the person sees

One choice stands under the disc: **Microphone** or **Strings**. It says what the person plays, so it says both what they hear of themselves and what the next recording is made of. The page opens on "Microphone", and is then the page of before with the choice in it.
A press on "Strings" starts the sound, and asks for nothing. Then the page has, from the top: the disc, one line that says what plays, "Undo" and "Stop", the choice, and at the bottom the keys, with "Lower" and "Higher" over them. In a low window a warning takes the place of the words in that line, and on the smallest phones that of the whole line. In the upper right corner "One string in equations" leads to the page of one string, which this instrument does not play ([`strings.md`](strings.md)).
The disc, "Undo", "Stop" and "Clear" do to a layer of strings what they do to any layer.

| State | What the person reads |
|---|---|
| Nothing plugged in | "Touch the keys, or play the letters A to L." On a device without a mouse, which has no letters either: "Touch the keys." And the button "Use a MIDI keyboard" |
| Asked for permission | "The browser asks for your MIDI keyboards." The button is gone until it is answered; the keys play meanwhile |
| Allowed, and none is there | "Plug a MIDI keyboard in, and it plays." |
| Refused | "The browser does not let this page use MIDI keyboards." "Allow them beside the page’s address, then press again." The button stands |
| No way to a keyboard here | "This browser has no way to a MIDI keyboard." "The keys here play, and another browser may have one." There is no button, for a press could change nothing |
| Playing | The key under the finger lights at once. With a keyboard: "Osmose plays.", by the name that the system gives it |
| Recorded into the loop | "Recording" and "Adding" as before; the ring grows with what the strings give. When it comes round, it is what was heard |
| Undone | The layer is gone from the ring and from the loop, and "Put it back" stands. What the fingers hold still sounds: it is not in the loop |
| The microphone is refused | As before, and "Strings" can still be chosen. The strings need no microphone. Refused while they are chosen, it says to choose "Microphone" again |
| The browser holds the sound | "The sound sleeps. Touch a key to wake it." |
| Back to "Microphone" | The fingers let go, and the strings die away as strings do. The first time, the browser asks for the microphone; the strings play until it is allowed, and stay when it is not. When strings are recorded at that moment they stay too, and "Microphone" is chosen by one more press |

**The choice is not there** while something is recorded, for a recording is made of one thing; while the clicks are played, for the strings would be heard among them; and while a press on the disc waits for the microphone that the browser asks for, which is answered first. Its room stays, so that nothing moves.

**A keyboard that is plugged in while "Microphone" is chosen** does nothing. The audio thread is told what is chosen, and the strings hear no hand then. What a keyboard sets counts all the same, before and meanwhile: its zones, how far its bends reach, and a pedal that is down when "Strings" is chosen. A key that was struck meanwhile sounds when it is struck again.

**While the browser holds the sound**, as a phone does when it is locked, all fingers let go and nothing is told. When it runs again, what is pressed from then on sounds. A key that is touched wakes it, and is not heard itself.

**The warning that the microphone hears the loop** does not stand while the strings are chosen: no layer brings the old ones with it then. When "Microphone" is chosen again and it still hears the loop, the warning comes.

**Under a finger that plays**, the page does not scroll, zoom or select, and a finger that slides off the keys still holds its own. The keys and the buttons are pinned to the bottom of the window. The words that come and go, a warning too, stand under the ring and take their room from it, so nothing that is pressed moves. An upright window lower than 568 points has no room for all of it beside a warning, and scrolls then. Beside the keys are "Lower" and "Higher" alone.
A finger that slides to a side bends its note, and one that slides up bows it. The nearer to the bottom of a key it lands, the harder it strikes.

**The letters** are places and not signs: the row that begins with A on an English keyboard has the white keys, and the row above it the black ones. On a French keyboard the first of them is the letter Q.

**Which behaviour gets simpler:** the instrument works with no permission at all, and there is no volume, no mix and no "monitor" to set. **Which gets more complicated:** there is one more choice, and the page is another one when it is made.

**The window on Linux** has the choice too, with the same words: "The window", below.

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
- `Session::choose(Instrument)` says what the next recording is made of, beside `set_late`. `Order::Plays` tells the audio thread, by the queue of the presses, and so by the same permission.
- `Face::of(phase, plays)` says in each state whether the choice is there, for the page and for the window.

**Rates.** A browser counts at the rate of its loudspeaker: 16,000 samples a second in some headsets, and 384,000 in some cards. The strings refused all below 32,000 and above 192,000. The law that needs a bound is that the bridge gives no energy, `|u|² ≤ 2`; at 8,000 it is 0.23. So the strings take 8,000 to 768,000, and the page needs no state "no strings on this device". Two limits stay: at 8,000 the highest keys are silent, since none of their partials fits, and at 384,000 a block of the hard performance takes longer than it lasts.

**When a note acts.** At the first sample that is made after it has arrived. The loop holds what was heard, so nothing is late against it; what a hand feels is the time from the key to the sound, and every wait would add to that. *The price:* notes are uneven by as much as the browser makes at once: a block, 2.7 ms at 48,000 samples a second, or more where a device asks for several.
On Linux `Beat` spends one block to make them even.

*From the key to the speaker*, for the 879 notes of the hard performance on the built page, in milliseconds. In each cell are the median and then the time that one note in twenty goes over, each from the lowest to the highest of three runs. The parts do not add up to the whole, since each has its own median.

| Chromium 154 | key to page | page to audio thread | audio thread to speaker | all | times the sound was not ready |
|---|---|---|---|---|---|
| `"interactive"`, as the page asks | 0.2–0.5, 0.5–0.8 | 5.4–5.7, 10.4–10.7 | 28–35, 30–39 | 33–41, 39–48 | 0, 0, 0 |
| The same, while a layer is recorded | 0.3, 0.5–0.6 | 4.2–5.6, 9.4–10.2 | 31, 32 | 36–37, 41–42 | 0, 0, 0 |
| `0`, the least | 0.2–0.3, 0.6–1.0 | 1.4–1.6, 5.3–6.0 | 28–32, 32–41 | 30–35, 36–43 | 21, 11, 34 |
| The same, while a layer is recorded | 0.3–0.5, 0.6–2.3 | 1.4–2.1, 5.6–6.6 | 25–27, 28–32 | 27–30, 30–34 | 31, 21, 11 |

- **The page is not what takes the time.** It hands a note on in half a millisecond in the median, also while it draws the ring and records a layer. With `"interactive"`, the slowest note took 7 ms. The second part is the wait until the browser makes sound again. It makes 512 samples at once here, 10.7 ms, so notes are uneven by that much, and not by one block.
- **The page goes on asking for `"interactive"`.** `0` makes 128 samples at once. The second part, which is timed and not told by the browser, gets 3 to 4 ms shorter. But the sound was not ready in each of the six runs, and in all three with a layer the page said "This device was too slow for a moment". `0.005` and `0.01` also make 512 samples here, so they win nothing. After the strings had come to the Linux window, two runs of each row gave the same picture: with `0` the sound was not ready once or twice in each, and never with `"interactive"`. A machine that is not shared may do it, and that was not tried.
- **In Firefox 157**, with two runs for each setting, the first two parts are the same with `"interactive"` and with `0`: 0.3 ms, and 9 to 12 ms with 18 to 19 in the slowest twentieth. It does not count how often the sound was not ready. The time that it gives for the speaker cannot be right: some notes were heard before they were made. So its last part is not known.
- **What this machine cannot say.** It is the one of `strings.md`, and has no sound card. The browsers played into a PulseAudio that throws the sound away. So the last part is the browser's word, and nothing of a card, a cable or a radio is in it. The notes came from a worker of the page in the place of a MIDI keyboard, so the keyboard's cable and driver are not in the first part. The scripts are not kept.
- **The page does not say when the way to the speaker is long**, as it is with wireless headphones. Such a line was drawn and dropped. The page has room for it only where the warnings stand, or in the place of the words that say how to play. And who plays with such headphones hears that they are late.

**What the audio thread cannot take at once.** A page that was held up sends all that waited. The script of the audio thread keeps what is over the 256 that fit, in order, and gives it before the next block: a lost release would be a note that never ends. A decision waits for a permission (`clocked::Sends`), and a note does not: with none left the page would have to hold it, and the wait would only move.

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

## The page

- `web/page/hands.ts` hears the fingers, the letters and the MIDI keyboards, and tells the audio thread. The page's own keys are one keyboard more, so there is no second way into the instrument. The audio thread, and not this script, keeps the strings quiet while "Microphone" is chosen.
- `web/page/sound.ts` opens with or without a microphone. One that is allowed later, or that comes back after it went away, joins the sound that runs, and no loop is lost.
- The program in `crates/flooper-page` knows what is chosen, what was answered and which octave is shown. It does not know which finger is down: a key lights in the script, at once.

`scripts/scene.sh hands` plays the states on the built page of a phone. It takes the pictures below, and asserts that nothing that is pressed stands elsewhere from one to the next. It judges the sound by its samples.
The scene of the warning that the microphone hears the loop is in `web/e2e/play.test.ts`.

| | By day | By night |
|---|---|---|
| **Nothing plugged in** | <img src="page/strings-nothing-plugged-in-light.png" width="220"> | <img src="page/strings-nothing-plugged-in-dark.png" width="220"> |
| **Asked for permission** | <img src="page/strings-midi-asked-light.png" width="220"> | <img src="page/strings-midi-asked-dark.png" width="220"> |
| **Allowed, and none is there** | <img src="page/strings-midi-allowed-light.png" width="220"> | <img src="page/strings-midi-allowed-dark.png" width="220"> |
| **Refused** | <img src="page/strings-midi-refused-light.png" width="220"> | <img src="page/strings-midi-refused-dark.png" width="220"> |
| **No way to a keyboard here** | <img src="page/strings-midi-missing-light.png" width="220"> | <img src="page/strings-midi-missing-dark.png" width="220"> |
| **Playing** | <img src="page/strings-playing-light.png" width="220"> | <img src="page/strings-playing-dark.png" width="220"> |
| **With a keyboard** | <img src="page/strings-midi-plays-light.png" width="220"> | <img src="page/strings-midi-plays-dark.png" width="220"> |
| **Recorded into the loop** | <img src="page/strings-recording-light.png" width="220"> | <img src="page/strings-recording-dark.png" width="220"> |
| **A layer of strings on it** | <img src="page/strings-adding-light.png" width="220"> | <img src="page/strings-adding-dark.png" width="220"> |
| **It comes round** | <img src="page/strings-with-a-layer-light.png" width="220"> | <img src="page/strings-with-a-layer-dark.png" width="220"> |
| **Undone** | <img src="page/strings-undone-light.png" width="220"> | <img src="page/strings-undone-dark.png" width="220"> |
| **The browser holds the sound** | <img src="page/strings-held-light.png" width="220"> | <img src="page/strings-held-dark.png" width="220"> |
| **The microphone is refused** | <img src="page/strings-microphone-refused-light.png" width="220"> | <img src="page/strings-microphone-refused-dark.png" width="220"> |
| **Back to "Microphone", asked** | <img src="page/strings-microphone-asked-light.png" width="220"> | <img src="page/strings-microphone-asked-dark.png" width="220"> |
| **Refused there** | <img src="page/strings-microphone-refused-beside-light.png" width="220"> | <img src="page/strings-microphone-refused-beside-dark.png" width="220"> |
| **Allowed** | <img src="page/strings-microphone-again-light.png" width="220"> | <img src="page/strings-microphone-again-dark.png" width="220"> |
| **In a low window, on a small phone, and on its side** | <img src="page/strings-low.png" width="180"> <img src="page/strings-small.png" width="150"> | <img src="page/strings-side.png" width="360"> |

## The window

The Linux window has one size, that of a phone, and all its states have one layout. The choice stands under "Undo" and "Stop", and one thing at a time under the choice: the sentence of the first visit, or which keyboards play, or a warning.

| State | What the person reads |
|---|---|
| Opened | "Microphone" is chosen |
| "Strings", and nothing plugged in | "Plug a MIDI keyboard in, and it plays." |
| A keyboard, plugged in before or now | "Osmose MIDI 1 plays.", by the name that ALSA gives the port |
| Four of them | Their names, and "No more can play at once." |
| Recorded, added, come round, undone, stopped, cleared | As with the microphone. While something is recorded the choice is gone and its room stays, and the line of the keyboards stands |
| Back to "Microphone" | The hands let go, and the strings die away |
| The sound is held up | "The sound is held up, and this press was not taken." "Wait until it plays, then press again." What was chosen stays |
| The system has no sequencer | "No way to a MIDI keyboard here." "Load the module snd-seq and start again, or see the terminal." |
| No microphone answers | "No microphone answers." "Plug one in and start flooper again, or choose “Strings”." It stands while "Microphone" is chosen |

Linux asks for no permission, so there is no state for one, and `Midi` of the window has no case for it.

**The window has no keys to click, and no letters that play.** Letters would share the board with `S`, `U` and `C`, so one press would mean two things by what is chosen. A key to click plays one note at one strength. The window is for a person with a keyboard, and its line says the one thing to do. The arrows to the left and to the right choose, since every other thing in the window can be pressed from the board too.

**What it costs.** `--example measure` records a layer of ten seconds over a loop that fills the tape, in blocks of 256 samples, which last 5,333 µs. All 88 strings are struck in the first block and ring in the pedal. Fifteen fingers hold a key each, and after three seconds they bend and bow their strings, all of them in every block. Then they and the pedal come up. In µs for a block, each block at its best of three runs, in five such measurements:

| A layer of | middle | 99.9th | longest |
|---|---|---|---|
| the microphone, as before | 13 | 628 to 657 | 646 to 659 |
| the strings | 1946 to 2624 | 3393 to 3746 | 3653 to 5113 |

The longest is mostly the first, in which 88 hammers strike at one sample. In one run and not at the best of three, up to 21 of the 1,875 blocks took longer than they last, and the longest took 10,478. The machine is a virtual one that others share, and this is at its edge. It is harder than two hands can play. Nothing in a block allocates (`the_audio_thread_allocates_nothing`).

| | By day | By night |
|---|---|---|
| **Opened** | <img src="window/day-first-open.png" width="220"> | <img src="window/night-first-open.png" width="220"> |
| **Nothing plugged in** | <img src="window/day-strings-no-keyboard.png" width="220"> | <img src="window/night-strings-no-keyboard.png" width="220"> |
| **With a keyboard** | <img src="window/day-strings-with-a-keyboard.png" width="220"> | <img src="window/night-strings-with-a-keyboard.png" width="220"> |
| **Recorded into the loop** | <img src="window/day-strings-recording.png" width="220"> | <img src="window/night-strings-recording.png" width="220"> |
| **A layer of strings on it** | <img src="window/day-strings-adding.png" width="220"> | <img src="window/night-strings-adding.png" width="220"> |
| **It comes round** | <img src="window/day-strings-with-a-layer.png" width="220"> | <img src="window/night-strings-with-a-layer.png" width="220"> |
| **Undone** | <img src="window/day-strings-undone.png" width="220"> | <img src="window/night-strings-undone.png" width="220"> |
| **Four keyboards** | <img src="window/day-strings-as-many-as-can.png" width="220"> | <img src="window/night-strings-as-many-as-can.png" width="220"> |
| **Back to "Microphone"** | <img src="window/day-strings-microphone-again.png" width="220"> | <img src="window/night-strings-microphone-again.png" width="220"> |
| **The system has no sequencer** | <img src="window/day-strings-no-way.png" width="220"> | <img src="window/night-strings-no-way.png" width="220"> |
| **No microphone answers** | <img src="window/day-no-microphone.png" width="220"> | <img src="window/night-no-microphone.png" width="220"> |
