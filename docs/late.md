# What arrives late

A press reaches the audio thread after the sample it was made at. A note from a keyboard does too. This note says what that means, which law holds,
where the program deals with it, and whether the piece that does it belongs in a library. **It does not: one place takes something back, and the shared type would be longer
than what it replaces.**

## The meaning

A decision has its own time, `at`. When it arrives, `r ≥ at`, is not part of its meaning. For the decisions `S`, the inputs and a time `now`, the machine holds
`f(S, now)`. An arrival at `r` takes it from `f(S, r)` to `f(S ∪ {e}, r)`. Three facts are separate:

- **the change**: what is different in `[at, r)`;
- **the horizon**: how far back the inputs are still there, and what is answered for a decision that is older;
- **what was heard**: the output of `[at, r)` has left the loudspeaker and stays as it was.

## What holds, and what does not

The laws are in `crates/flooper/src/tests.rs`.

- **Up to `PAST` late, the machine is the one that was told in time.** The tape and the phase are the same bit for bit, no sample is counted as lost, and the
  output differs only from the decision's sample to 256 samples after its arrival. `a_late_decision_leaves_the_same_tape` says it for every press, for several late ones at once, and for
  delays from none to `PAST`. `an_end_that_is_told_of_after_the_tape_filled_is_in_time` says it for a tape that filled meanwhile.
- **Later than that, only samples that are counted can differ, and for one decision they are counted exactly.** What "counted" means is the next section.

## What is counted

The tape is a sum over the inputs: the input sample `n` adds `x(n)` at some places of the loop, with some weight. Call that `c(n)`: which places, and what weight. It is a function of the decisions alone.
Take the machine that was told of a decision in time, and this one, which was told at `r`. For a sample that is still held, `n ≥ r − PAST`, this one takes the old `c(n)` back and adds the new, so
the two agree. An older sample keeps the `c(n)` it had. So a sample is **lost** to a decision when it is older than that and the decision changes its `c(n)`, as far as the loop reads it.
The sample itself is not looked at: a silent one, or one whose part is equal by chance, is lost all the same, because it could differ. **The count of a decision is the samples from the first
lost one to the last.** It is one range for one decision, so no sample is in it twice.

`tape.rs` derives the range. A layer keeps any part of `x(n)` for `n` in `(since + late, until + late + 256)`. A decision changes the tape in three ways:

| The decision | What it changes |
|---|---|
| Begins a recording | What the new layer keeps. |
| Ends a layer | What it takes from the layer is what a layer that began there would keep. |
| Ends the first turn | The loop gets its length, so what came in from the decision's sample on moves to its start, up to the end of the fade. After a full tape, also what had come in past it is taken out. |

"Overdub" over a first turn ends one and begins one, and counts from the first sample of either to the last of either.

**The fade.** Of the 256 samples of a fade from `at + late`, the first has no weight where a layer begins or ends, so 255 of them belong to the count. Where the first turn ends they also move, so all 256
belong, and before them the samples from `at` on that the turn keeps: `late` of them, or fewer on a loop shorter than the device's lateness.

The table is for one press that comes too late. In each row the count is also the number of places of the loop that differ.

| Microphone late by | Press | Late by | Counted |
|---|---|---|---|
| 0 | "Record", or either end of a layer | `PAST + 500` | 499 |
| 3,000 | "Record", or either end of a layer | `PAST + 500` | 0 |
| 3,000 | "Record", or either end of a layer | `PAST + 4,000` | 999 |
| 0 | "Play", which ends the first turn | `PAST + 500` | 256 |
| 3,000 | "Play", which ends the first turn | `PAST + 4,000` | 3,256 |
| 0 | "Overdub", which ends the first turn | `PAST + 500` | 500 |

Three laws check it. `a_decision_that_is_too_late_changes_exactly_what_is_counted` lets the microphone hear one sample alone: the first, the last or a middle one of the count makes another loop
than the machine that was told in time, and one beside the count does not. `decisions_that_are_too_late_change_only_what_is_counted` makes the microphone silent in the counted samples of many late
decisions, and the two machines are again the same. `what_is_too_late_is_silent_and_counted` is the first row.

**Where the count is more than what differs.** Each decision is counted for itself, so a sum over two that both came too late is more. They can count one sample twice. And a "Record" counts what it would have kept
up to where it arrived, also what a "Play" that is told of later, and too late, puts after the end. The third case is one decision: the end of a first turn that arrives more than `PAST` after the tape
filled changes two stretches, at the decision and a minute after the loop began. The range runs from one to the other, and the samples between differ in nothing.

Two things that one would want do not hold.

1. **Two presses that are told of in the wrong order are not put in the right one.** `Session::press` (`log.rs`) lets a decision stand no earlier than the one before it. So
   `f` is a function of the list of what was told, and not of the set. "Record" at 1,000, "Stop" at 7,000 and "Play" at 10,000 make a loop of 6,000 samples that plays. When "Play" is told of before "Stop", the loop has
   9,000 and stands still. When "Play" at 9,000 is told of before "Record" at 1,000, "Play" means nothing and is not logged, and the recording does not end. The audio thread agrees with the log in each case, which the first law
   checks with presses that change places. The window cannot do this: one thread makes the samples of its presses, and they never go back
   (`what_is_heard_never_goes_back`). The page can, in two ways.
   - **A button that acts when the finger leaves says when it came down** ([`what-was-missing.md`](what-was-missing.md), 51). "Undo", "Clear", "Put it back", "Earlier" and "Later" are `When::Release` in `view.rs`. Who holds "Undo", presses the disc with another finger to add a
     layer, and then lets go, made the "Undo" second and it says that it was first. The moment is wrong here, and not the order: a finger that slides off takes the press back, so the person decides when the finger
     leaves. The page should say that moment. Then the "Undo" stands after the layer began and means nothing, as it does today, and nothing is out of order. I read this in the code and did not play it in a browser.
   - **Two devices have two delays.** A key and a finger each reach the browser by a way of their own, and the page hears them in the order in which they arrive. A key that went down some milliseconds before a finger can be
     told of after it. No moment that the page chooses can mend that, and it stays when the first way is gone. The second one told of then stands at the sample of the first.
2. **More that is late takes longer.** Each recording that a late press ends or begins writes up to `PAST` samples again, in the block in which the press arrives, and each that begins settles the pages that the one before
   left. On the machine that wrote this note, a block of 128 samples lasts 2.67 ms and is made in 0.005. With one layer that begins `PAST` late it takes 0.7 ms, with ten presses that begin and end layers a tenth of
   a second apart 5.3 ms, and with 64 times "Record", which is as many as the queue holds, 85 ms. That was the machine of the looper run on its own. The next section has a browser's numbers. No phone was measured.

The programs that printed these numbers are in a comment of the pull request that adds this note, [#21](https://github.com/fulfilium/flooper/pull/21).

## In the page's own audio worklet

`web/page/measure.html` plays the page's `worklet.js` and `worklet.wasm` with silence for a microphone, lets a loop of six seconds play, and then gives it late presses, twenty times each. The audio thread of a browser has no clock finer than
a millisecond, so the longest block is right to a millisecond, and the mean of twenty is finer. `scripts/scene.sh late` runs it in the browser of the scenes, headless Chromium 154 on the four cores of a cloud machine, at 44,100 samples a second, where a block of 128 lasts 2.90 ms.

| The processor slowed | One press that is as late as the limit | Ten presses that begin and end layers, 4,800 samples apart |
|---|---|---|
| not at all | longest 1 ms, mean 0.45 ms | longest 7 ms, mean 5.10 ms |
| 4 times | longest 1 ms, mean 0.35 ms | longest 6 ms, mean 4.90 ms |
| 6 times | longest 2 ms, mean 0.70 ms | longest 6 ms, mean 4.90 ms |

**Chromium does not slow the audio thread.** A fixed loop took 52, 68 and 68 ms there at the three settings, while on the page's own thread it took 74, 212 and 435 ms. So the second and third rows are the first one measured again, and their differences are the noise of the measurement.

Ten late presses at once miss the time of a block on this machine. **These are not a phone's numbers.** To read a phone's: run `nix run` on a computer, `adb reverse tcp:8788 tcp:8788`, open `http://localhost:8788/measure.html` on the phone and press "Measure".

## Where the program deals with something late

| Place | The change | The horizon | What was heard |
|---|---|---|---|
| The phase: `Looped::turn`, `Phase::by` | None to make. The phase is a function of time, kept as its last decision, and a decision never comes before the last one. So `f(S ∪ {e})` is one more step from `f(S)`, and nothing is folded again. | No limit | |
| The order of the log: `Session::press` | None. A press that was made before the last one stands at the last one's sample. | None: it is 0 | |
| The two tapes: `Tape::change` | By hand: the new contribution less the old one, for each sample of `[at, r)`. | By hand: `past`, `PAST`, and the range of lost samples that `change` answers | |
| The layers that end: `Tape::ending` | None. They wait for the microphone's samples that are still to come, which is the device's `late` and not a decision's. | | |
| The pages still to settle: `Tape::settle` | None. It is work put off, and it does not ask when anything arrived. | | |
| The gate: `Gate::fade` | | | By hand: from `r` on, a fade from what would have sounded to what sounds |
| The keyboards and the strings: `Played` | None. A note that comes after its sample acts at once, and the loop holds what was heard of it. | None: it is 0, and nobody counts | By having no change |
| The clicks: `Order::Click` | None. They have no sample of their own, and they measure `Late`. | | |
| The map from moments to samples: `Heard::at` | None. An older moment is read off the line between two that were asked before. | By hand: `KEPT`, a second. An older moment than that is read off the line that the driver's clock makes through the first one kept. | |
| The picture: `Ring::follow` | None. A bar that rose before an end was told of stays. | | |
| Blocks that the browser left out: `Driver::catch_up` | None. They are made for nobody, with a silent microphone, and a decision that waits is taken in them. | | |

`Order::Plays` says from its arrival on whose hands are heard. It has no sample, as the clicks have none. The window gives a note the sample one block after its moment (`Beat::sample`), so that a note seldom comes late.

## Is it one operation?

As a sentence, yes: work out `[at, r)` again. As code, no.

- **The tape is a group action.** Its samples add and wrap, and each decision adds its own part. An arrival adds the new part and takes the old one away, in any order, for as long as no new recording begins.
- **The phase would be folded again**, but what would be folded again is always empty, because the log is written in the order in which it is told.
- **The store of a log** inserts an event and folds what came after. Here that happens nowhere.

So one place has a change to make, and it stays a plain function, `Tape::change`. Two places have a horizon, and they share no code: `Heard` keeps the moments that were asked, at any distance from each other, and has an answer for each time between them. What could be general in the tape is its horizon: a ring of the last inputs that gives the ticks since one that it still has, and says how many are gone. In `clocked` a `Tick` would stand where our `Sample` stands.

```rust
pub struct Past<T> { last: Box<[T]> }
pub struct Since<I> { pub kept: I, pub forgotten: u64 }
// Law: `kept` and the ticks `from..from + forgotten` are together `from..now`, and `kept` has at most as many as the ring.
fn since(&self, from: Sample, now: Sample) -> Since<impl Iterator<Item = Sample>>
```

I built it and the laws of the late presses passed. `tape.rs` loses 13 lines and gains 8, and the type has 47. A library would have the type in our place, and this program would then be 5 lines shorter. That is not worth a name in `clocked` for one user. A
second machine that keeps its last inputs to correct itself would change the answer. Then this is the shape to start from.

## The limit, as a machine should state it

| Limit | Where it is stated | What the person sees |
|---|---|---|
| A press may be 48,000 samples late | `PAST` in `tape.rs`, `Lateness::limit` in a reading, and `design.md` | How late the last press was, how late the latest was, and the limit, in seconds, under "Do layers sound late?". The window has no place for this line, and shows none of it. |
| A device may be 24,000 samples late | `Late::MOST` in `log.rs`. `Late::clamped` takes a greater number down to it and tells nobody. | How late the device is taken to be, and no "Earlier" at the end of it. The window takes every device to be on time. |
| Samples lost | `lost.forgotten` in a reading | One line when it grows, and no number |
| How many may be late at once | 64 places, `PRESSES`. The time that they take is stated nowhere. | When there is no place: "The sound is held up, and this press was not taken." |
| A keyboard's note | Nowhere | Nothing |

The limit is in samples, as the reading is, and the page turns it into seconds by the sample rate: `PAST` is a second at 48,000 samples a second, 1.088 s at 44,100, half of one at 96,000, and an eighth at
384,000, which a browser may count at ([`instrument.md`](instrument.md)). A test on a device compares `late.most` with `late.limit`: up to the limit nothing is lost. Above it a late microphone, or a press that changes no tape, may still lose nothing, and `lost.forgotten` says whether anything was.

"Late" is the time from the moment that a press says to the sample that takes it. A button that acts when the finger leaves says when it came down (below), so a finger that rests on "Undo" is counted
as lateness. Such a button changes nothing on the tapes, so it loses nothing.

One thing is missing: **a bound on the work of one block.** Ten late presses take longer than one (above).

## What is done, and what is left

1. Done: the count above. The words about a loss are no longer said of a press that lost nothing.
2. Done: `Reading` gives the limit and the greatest lateness, and the line of the page shows them.
3. Measure on a phone one press that is `PAST` late, and ten, with `measure.html`. If a block misses its time there, decide between a shorter `PAST` and a `change` that is spread over some blocks.

4. Written, for the library: a press that acts when the finger leaves should carry that moment ([`what-was-missing.md`](what-was-missing.md), 51). The time that a finger rests on "Undo" is then no longer shown as the lateness of
   the press either. This program takes it with a later pin.

What two devices still bring out of order stays as it is, and `log.rs` says why at `Session::press`.
