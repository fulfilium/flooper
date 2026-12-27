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
- **Later than that, only samples that are counted can differ.** The test makes the microphone silent in the counted samples, and the two machines are again the same:
  `a_decision_that_is_too_late_changes_only_what_is_counted`.

Three things that one would want do not hold.

1. **Two presses that are told of in the wrong order are not put in the right one.** `Session::press` (`log.rs`) lets a decision stand no earlier than the one before it. So
   `f` is a function of the list of what was told, and not of the set. "Record" at 1,000, "Stop" at 7,000 and "Play" at 10,000 make a loop of 6,000 samples that plays. When "Play" is told of before "Stop", the loop has
   9,000 and stands still. When "Play" at 9,000 is told of before "Record" at 1,000, "Play" means nothing and is not logged, and the recording does not end. The audio thread agrees with the log in each case, which the first law
   checks with presses that change places. The window cannot do this: one thread makes the samples of its presses, and they never go back
   (`what_is_heard_never_goes_back`). The page can, in two ways.
   - **A button that acts when the finger leaves says when it came down.** "Undo", "Clear", "Put it back", "Earlier" and "Later" are `When::Release` in `view.rs`. Who holds "Undo", presses the disc with another finger to add a
     layer, and then lets go, made the "Undo" second and it says that it was first. The moment is wrong here, and not the order: a finger that slides off takes the press back, so the person decides when the finger
     leaves. The page should say that moment. Then the "Undo" stands after the layer began and means nothing, as it does today, and nothing is out of order. I read this in the code and did not play it in a browser.
   - **Two devices have two delays.** A key and a finger each reach the browser by a way of their own, and the page hears them in the order in which they arrive. A key that went down some milliseconds before a finger can be
     told of after it. No moment that the page chooses can mend that, and it stays when the first way is gone. The second one told of then stands at the sample of the first.
2. **More is counted than is lost.** `lost.forgotten` counts from the decision's sample. But a microphone that is `late` begins to be written `late` samples
   after it, so a layer has a horizon of `PAST + late`. The table is for one press that comes too late.

   | Microphone late by | Press | Late by | Counted | Places of the loop that differ |
   |---|---|---|---|---|
   | 0 | "Record", or either end of a layer | `PAST + 500` | 500 | 499 |
   | 3,000 | "Record", or either end of a layer | `PAST + 500` | 500 | 0 |
   | 3,000 | "Record", or either end of a layer | `PAST + 4,000` | 4,000 | 999 |
   | 0 | "Play", which ends the first turn | `PAST + 500` | 500 | 256 |
   | 3,000 | "Play", which ends the first turn | `PAST + 4,000` | 4,000 | 3,256 |
   | 0 | "Overdub", which ends the first turn | `PAST + 500` | 1,000 | 500 |

   In the second row the person reads "The sound fell behind, and a piece of what you played is missing. Record it again.", and nothing is missing. In the last row each sample is counted once for the end and once for the beginning.
3. **More that is late takes longer.** Each recording that a late press ends or begins writes up to `PAST` samples again, in the block in which the press arrives, and each that begins settles the pages that the one before
   left. On the machine that wrote this note, a block of 128 samples lasts 2.67 ms and is made in 0.005. With one layer that begins `PAST` late it takes 0.7 ms, with ten presses that begin and end layers a tenth of
   a second apart 5.3 ms, and with 64 times "Record", which is as many as the queue holds, 85 ms. No phone was measured.

The programs that printed these numbers are in a comment of the pull request that adds this note, [#21](https://github.com/fulfilium/flooper/pull/21).

## Where the program deals with something late

| Place | The change | The horizon | What was heard |
|---|---|---|---|
| The phase: `Looped::turn`, `Phase::by` | None to make. The phase is a function of time, kept as its last decision, and a decision never comes before the last one. So `f(S ∪ {e})` is one more step from `f(S)`, and nothing is folded again. | No limit | |
| The order of the log: `Session::press` | None. A press that was made before the last one stands at the last one's sample. | None: it is 0 | |
| The two tapes: `Tape::change` | By hand: the new contribution less the old one, for each sample of `[at, r)`. | By hand: `past`, `PAST`, and the count that `change` answers | |
| The layers that end: `Tape::ending` | None. They wait for the microphone's samples that are still to come, which is the device's `late` and not a decision's. | | |
| The pages still to settle: `Tape::settle` | None. It is work put off, and it does not ask when anything arrived. | | |
| The gate: `Gate::fade` | | | By hand: from `r` on, a fade from what would have sounded to what sounds |
| The keyboards and the strings: `Played` | None. A note that comes after its sample acts at once, and the loop holds what was heard of it. | None: it is 0, and nobody counts | By having no change |
| The clicks: `Order::Click` | None. They have no sample of their own, and they measure `Late`. | | |
| The map from moments to samples: `Heard::at` | None. An older moment is read off the line between two that were asked before. | By hand: `KEPT`, a second. An older moment than that is read off the line that the driver's clock makes through the first one kept. | |
| The picture: `Ring::follow` | None. A bar that rose before an end was told of stays. | | |
| Blocks that the browser left out: `Driver::catch_up` | None. They are made for nobody, with a silent microphone, and a decision that waits is taken in them. | | |

The open pull requests 13 and 18 were read at `fa7d178` and `d4ef3a2`. Neither changes `tape.rs`, `Phase::by` or the gate. 18 adds `Order::Plays`, which says from its arrival on whose hands are heard. It has no sample, as the clicks have none. Its window gives a note the
sample one block after its moment (`Beat::sample`), so that a note seldom comes late.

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
| A press may be 48,000 samples late | `PAST` in `tape.rs`, and `design.md` | How late the last press was, under "Do layers sound late?". Not the limit. The window shows neither. |
| A device may be 24,000 samples late | `Late::MOST` in `log.rs`. `Late::clamped` takes a greater number down to it and tells nobody. | How late the device is taken to be, and no "Earlier" at the end of it. The window takes every device to be on time. |
| Samples lost | `lost.forgotten` in a reading | One line when it grows, and no number |
| How many may be late at once | 64 places, `PRESSES`. The time that they take is stated nowhere. | When there is no place: "The sound is held up, and this press was not taken." |
| A keyboard's note | Nowhere | Nothing |

Four things are missing:

- **The limit in seconds.** `PAST` is a second at 48,000 samples a second, half of one at 96,000, and an eighth at 384,000, which a browser may count at ([`instrument.md`](instrument.md)).
- **The limit in the reading**, beside the greatest lateness since the start. A reading has only the last one. A test on a device can ask that `lost.forgotten` stays 0. It cannot say how near to the limit the device came.
- **A count that is exact**: the samples between the first and the last that the decision would have changed, and each once.
- **A bound on the work of one block.**

## What to do, after 13 and 18

In this order, each by itself. The engine is not changed here, because 13 and 18 land first.

1. Count from the first sample that the decision would have changed to the last, and each once. The wrong words in the table's second row go, and the second law can say "exactly".
2. Give the limit and the greatest lateness in `Reading`, and show both in the line of the page that shows the last lateness.
3. Measure on a phone one press that is `PAST` late, and ten. If a block misses its time there, decide between a shorter `PAST` and a `change` that is spread over some blocks.

4. Let a press that acts when the finger leaves carry that moment. `view.rs` cannot choose it: Prosopon's `When` says that the time is that of the finger going down for `Release` as for `Down`, and `press.ts` takes it so. The shape I want is
   that `Release` carries the time of the click, which is when it acts. The time that a finger rests on "Undo" is then no longer shown as the lateness of the press either.

What two devices still bring out of order I would leave as it is, and say so in `log.rs`. A person presses what the picture offers, and the picture is that of the decisions told of so far. To put a press before one of them, the session would have to keep the presses that meant
nothing, and the tape would have to take back whole layers.
