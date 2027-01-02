# Many circles

The looper has one circle. This note says what several are, what a person sees of them, and in which order they are built. It was written before the code. The page to try stands at `/circles/`; it is a trial, and the looper itself has one circle until the player has tried it.

## What it means

Time is the sample clock: one line of whole numbers. The microphone is a function of it, as in [`design.md`](design.md).

**A circle is a periodic function of the clock.** It has a length `len`, a start, a tape that gives a sample for each place below `len`, a loudness, and a switch that is on or off at each sample.

    circle(n) = loudness · switch(n) · tape((n − origin − start) mod len)
    what sounds at n = the sum of circle(n) over all circles

`origin` is the sample at which everything was last started together. No circle waits for another and none tells another anything, so there is nothing that could drift and nothing that corrects a drift.

**The first circle's length is the cycle.** Every other length is a whole number of cycles, or a half, a third or a quarter of one. "Together" is a statement about these lengths and nothing else: after one cycle each part of it is where it was, and after as many cycles as the least common multiple says, all of them are.

**A tape is a sum of takes.** A take is an interval of the microphone, and the place at which it began. The first recording is one, each layer is one, and "keep what I just played" is one whose interval lies in the past. They are one operation with three intervals.

**A press and what it does are two things.** The log has the press and its sample. When it takes effect is a function of that sample and the cycle:

| Press | Acts |
|---|---|
| New, Finish, add a layer, Stop, Play, louder, undo, clear | now |
| on or off, and a circle put back that was on | at the next turn of the cycle |
| keep what I just played | on the last cycle that is over, or is over within the tenth of a second after the press |

A switch is a value `{ before, at, after }`. It says what it is at every sample, so "waiting for the turn" is no state that somebody has to end. Nothing is told when the turn comes.

The next beat would be a third time to act. There is none, because the looper knows no beat: it has no tempo, and the first cut has no metronome. A quarter of the cycle would be a guess at one. With a tempo it is one more function of the press and the cycle, and nothing else changes.

A press up to a tenth of a second after a turn, or a quarter of the cycle where that is less, means that turn. A hand that aims at the downbeat is as often behind it as before it, and without this rule half of those presses would come a whole turn late.

### A third is exact for ever

The cycle is counted in grains of 48 samples. 48 is divided by 2, 3, 4, 6, 8, 12 and 16, so each part of a cycle is a whole number of samples. The type holds the number of grains, so a cycle that has no third cannot be written.

The press that ends the first circle moves by at most 24 samples, half a millisecond at 48 kHz. That is a tenth of what a hand can feel, and it happens once: the circle is half a millisecond longer or shorter than it was played, in every turn by the same, and the seam is blended as today. The ear gets a tempo, not an error that grows.

The other way was to keep the length as it was pressed and let the place in a third be a fraction. Then a sample lies between two samples of the tape, and what sounds is computed from several. The samples would no longer be those that were recorded, and the law "bit for bit" would be lost for a third that nobody may ever record.

### What a length snaps to

The lengths are a ladder: ¼, ⅓, ½, 1, 2, 3, … cycles. None is shorter than a tenth of a second and none longer than a minute, which is today's rule, or than the room that is left.

A recording of `r` samples gets the shortest length with `r ≤ len + slack`, where the slack is the least of an eighth of the length, an eighth of the cycle, and a quarter of a second.

- **A late press** is within the slack. What was played after the end is not in the circle.
- **An early press** finishes the recording later: the circle goes on recording until it is full, and sounds from then on. It is the same microphone, so nothing has to be kept ready for it.

To the nearest length would be the other rule. It throws away up to half of what was played, where this one throws away a quarter of a second at most. A musician who stops early has silence to record, and one who stops late has played into the next turn.

A recording may begin anywhere in the cycle. It comes round where it was played, because its start is part of it.

### What acts on what

| What a person does | What it does to the function | |
|---|---|---|
| louder | multiplies the values | commutes with all below |
| on, off | multiplies by 0 or 1 at each sample | commutes with all below |
| add a layer | adds a tape | commutes with another layer. Louder is done to the sum, and not to each layer: the division to whole numbers would round each by itself |
| move in time | adds to the start | commutes with louder and with a circle on all the time, not with a switch: the switch lies on the clock and not on the circle |
| undo | takes the last take away | only with what is not a take |

So a circle has a normal form: the sum of its takes, moved, then switched, then made louder. It is what the type holds, and it is why the order of these presses does not matter to the sound.

**Is it an existing idea?** The circles are periodic functions on the integers, and adding them gives one whose period is the least common multiple. That is a ring of functions with an action of ℤ on it. A rotation by the cycle leaves each part where it is, so what is "in time" is what the cycle fixes. The layers of one circle are the same sum with equal periods.

**Does it compose with itself?** Yes: a sum of circles is a circle. That is how putting two together will follow (below).

### The cycle belongs to all of them

Clearing the first circle does not clear the cycle while another circle stands. The others are measured by it and the person still plays to it. When no circle is left, the next recording is a first one and gives a new cycle. Until then "Put it back" brings back the last one and its cycle.

### Putting two together, later

The sum of two circles has the least common multiple of their lengths. In cycles, `lcm(a/b, c/d) = lcm(a, c) / gcd(b, d)` in lowest terms: a half and a third give 1, 2 and 3 give 6. So the result is on the ladder except where it is longer than a minute, and there it is refused before the press, in words. Loudness is multiplied into the samples first. Nothing else is new.

## The types

    Cycle(NonZero grains)                       no cycle without a third, and none of length 0
    Length = Quarter | Third | Half | Turns(NonZero)
    Take { since, until, place }
    Circle { length, first: Take, under: [Take], last: Nothing | Layer(Take) | Undone(Take), loudness, switch }
    Cell = Circle(Circle) | Cleared(Circle)
    Hands = Free { since } | New { from, longest } | Layer { cell, since }
    Clock = Stopped | Going { origin, hands }
    Set = Blank | First { from } | Together { cycle, clock, cells }

The `start` of the formula is the `place` of a take: the place in the circle of its first sample. `Free` says since when nothing is recorded, which is what "keep" asks. `New` has the longest length that had room when it began.

One thing is recorded at a time, because `Hands` is one value. Nothing is recorded while all is stopped, because `Hands` is inside `Going`. A circle without a cycle cannot be written.

**What can still be written and is wrong:** a cell number that no cell has, in `Hands::Layer` and in a press; a press on such a cell does nothing. A take that ends before it begins. A length that is longer than a minute or shorter than a tenth of a second, because the limits depend on the cycle. A switch whose two sides are equal, which is how a switch says that nothing is to come. More tape than there is room, which the law in `laws.rs` rules out for every order of presses. And `Together` with every cell cleared says almost what `Blank` says; the two differ in what can be put back, so both stay.

**What goes away in step 2:** `Phase` with its five cases and the two lengths inside them. It becomes `Set`, and `Back::Cleared` becomes `Cell::Cleared`.

## Laws

In step 2 each is a test on the looper's own tapes. The trial has the first five on its own fold, in `crates/circles/src/laws.rs`. Of the second and the fourth it has one test: any press leaves the circles alone that it is not about. Of the third it has two: the cells in another order give the same sum, and what is done to several circles at one sample gives the same circles in any order. The fifth is also a test of the audio thread's side: with presses that arrive up to a fifth of a second late it plays what the log says.

1. Circles of a cycle and of its parts are in the same places after ten hours as after one turn.
2. Adding, switching or clearing one circle leaves the samples of every other as they were, bit for bit.
3. The order in which circles were made does not matter to the sum.
4. Undo on one circle touches that one.
5. A press acts where the function says, whenever it arrives: two hosts with the same log give the same samples.
6. With one circle, the looper gives the samples that it gives today for the same log with the end of its first recording moved to the grain. Not "the same log": the end moves by up to 24 samples, and this is the one place where today's sound changes.

The sum is of whole numbers, as the tapes are today. A sum of floats depends on its order in the last bit, and law 3 would be false.

## Room

A tape costs four bytes a sample, 192 kB for a second. Today's looper has two tapes of a minute from the start, which is 23 MB. Thirty circles like that would be 690 MB, and almost all of it silence.

So a circle has no tape of its own size from the start. **There is one pool of pieces**, each of 16,384 samples (a third of a second, one page of a browser's memory). A circle is a list of pieces. The audio thread allocates nothing: whoever is beside it keeps some free pieces ready in a queue, as orders are sent today, and gives another when one is taken. On Linux that is the window's thread. In a browser it is the message between two blocks, in which the memory may grow. The second tape of a circle, which undo needs, is taken with its first layer.

Clearing a circle keeps its pieces until a new recording takes its place, because it can be put back.

**The limit is minutes of sound.** It is stated once, as 20 minutes for all tapes together (230 MB). A browser tab on a phone is ended somewhere above that, and it does not say where. The time of a block is not the limit, by the measurement below.

**What the person sees:** nothing while there is more than a minute left. Then a line says "Room for 40 seconds more". The longest length is the longest that fits, so a recording that reaches it loops by itself, as it does today at a minute. Without room, "New" says "No room" and the line says "There is no more room. Clear a circle to make some."

### How long a block takes

`cargo run --release -p flooper --example circles` reads and adds that many of today's tapes, each of its own length with a layer on it, in blocks of 128 samples.

| Circles | A block takes | 999 of 1,000 blocks take less than |
|---|---|---|
| 1 | 0.7 µs | 7 µs |
| 8 | 5.6 µs | 34 µs |
| 32 | 22 µs | 54 µs |

A block lasts 2,667 µs. That was one core of a server on 2 January 2027, compiled for it and not as a browser's module. A phone that needs ten times as
long spends a tenth of each block on 32 circles. The pool adds one look into a list of pieces for each circle, and is not in this measurement.

## What the person sees

A phone at 390 pixels first. Pictures of the states are in [`circles/`](circles/). One screen, from the top: the corner; the big circle with its disc; "Undo" and "Stop"; a line about the open circle; the shelf.

**The big circle is the circle that is open.** With one circle it is that one. The page is then today's, with two differences from the start: the circle is smaller, so that nothing moves when the shelf comes, and louder and softer are there once it plays. With several, the person opens one by its name under it, and everything that concerns one circle is there: a layer, undo, louder, softer, clear.

**The shelf** holds small circles in fixed cells. At its left, always in the same place, stand "New" and "Keep". A cell never moves: a new circle takes the first cleared cell, or the next one after the last.

**A small circle shows** its turn by a hand; its length by a name (¼, ⅓, ½, 1, 2 …) and, over one cycle, by as many arcs as it has cycles; a part of a cycle is a smaller circle; that it is on by a filled middle; how loud it is by the size of that middle. A short one beside a long one goes round more often, because the hand is its own place.

**Gestures: one, the press.** No hold, no swipe, no second finger, so there is nothing to guess. A press on a small circle turns it on or off. A press on its name opens it.

| Key | Does | Key | Does |
|---|---|---|---|
| Space, Enter | the disc | `1` … `9` | that circle on or off |
| `n` | New, and Finish | `←` `→` | opens the circle before, after |
| `k` | Keep | `-` `=` | softer, louder |
| `s` | Stop, Play | `u`, `c` | undo or put back; clear |

### Each action, state by state

There is no box that the page needs: everything happens on this device. So "on its way" means until the turn.

**The first circle.** *Before:* "Ready, Press to record", as today. Below it stand a line that says what is played and "For the trial", which are not in the looper. *Tapped:* the disc is filled. Until the sound has begun it says "Soon, The sound begins" and takes no press. Then it says "Recording, Press to finish". *Done:* "Playing, Press to add a layer". The shelf appears below with this circle in its first cell, and nothing above it has moved. *Undone:* Stop, then Clear, then "Put it back".

**New.** *Before:* a red dot in a circle, "New". While a layer is recorded, this press ends the layer first. *Tapped:* the same place is filled and says "Finish"; the big circle shows the recording, and under "Recording" the length it will get: "Press for ½ turn", then "Press for 1 turn". The ring is that length, and it fills. *Not yet begun* (pressed while the last one is not full): "Soon, The turn fills first". *On its way* (pressed early): "Recording, until the turn is full", and the small circle is in its cell with an arc that runs out. *Done:* it sounds and is open. *Refused:* "There is no more room. Clear a circle to make some." *Undone:* turn it off, then Clear.

**On and off.** *Before:* filled is on, a ring is off. *Tapped:* the middle is at once a small blue dot in a ring, and a blue arc round it runs out until the turn. If it is the open circle, the disc says "Playing, Off at the turn" or "Off, On at the turn". Its name for a screen reader says "turns off at the turn". *Done:* filled or not. *Undone:* a second press before the turn takes it back, and after the turn it is the same press again.

**Louder, softer.** *Before:* "100%". *Tapped, done:* the number and the size of the middle, at once. *At the end of the scale:* the button says "Loudest" and cannot be pressed. *Undone:* the other button.

**Undo.** As today, on the open circle alone: "Undo" becomes "Put back".

**Clear.** Offered while the circle does not sound: it is off, or all is stopped. Otherwise "Turn it off to clear" stands in its place, or "Finish first to clear" while something is recorded. *Done:* the cell is a dotted ghost with its number, and the big circle says "Cleared, Press to put it back". It can be put back until a new circle takes the cell. If it was on, which it can be when all was stopped, it comes in at the turn.

**Keep.** *Before:* "Keep", with "last turn" under it: a red ring when a turn is over and was not recorded, a dotted one when there is none. Not there before there is a cycle. *Done:* a new circle in its cell, of one turn, which sounds at once. Pressed up to a tenth of a second before the turn, it is full at the turn and sounds from there. *Refused:* as New.

**Stop all, play all.** In today's place. *Tapped:* all are silent at once, and each keeps whether it is on. While all is stopped a press on a small circle acts at once, so the person chooses what will play. *Play:* all that are on begin together, from the start of the cycle.

**The sound ends by itself.** "No sound, Open this page again". Of the circles nothing is offered; "For the trial" stays, because another number of circles there begins a new sound. This is the trial's; the looper keeps what it has for it.

### Layout at 2, 5, 12 and 30 circles

At 390 pixels a row of the shelf has four circles beside "New" and "Keep". Two circles are half a row and five are two rows. With 12 and 30 the shelf scrolls by itself under the big circle, the third row is seen in part so that one knows of it, and "New", "Keep" and "Stop all" stay under the thumb. At 1280 pixels the big circle stands at the left and the shelf at the right with all 30 in view.

Nothing above the shelf depends on how many there are.

## Each state, as the page draws it

The scenes in `web/e2e/circles.test.ts` take these pictures, at 390 by 844 pixels. What the person knows and can do next stands beside each.

| | |
|---|---|
| **Nothing yet.** There is one thing to press, and it records. | <img src="circles/nothing.png" width="220"> |
| **Pressed before the sound has begun.** It was heard, and it records from the first moment of the sound. Nothing can end it before. | <img src="circles/begins.png" width="220"> |
| **The first circle is recorded.** It is being heard. The next press ends it, and its length is the turn. | <img src="circles/first.png" width="220"> |
| **One circle.** It plays. "New" has come below, and nothing above it has moved. The disc adds a layer, as today. | <img src="circles/one.png" width="220"> |
| **A new one, a short while in.** Ending it now gives a third of a turn. The ring is that third, and the press is the disc or "Finish". | <img src="circles/new.png" width="220"> |
| **The same, past one turn.** Ending it now gives two turns. The dotted part is what is still to come. | <img src="circles/new-longer.png" width="220"> |
| **Ended early.** The press was heard. It records on until the two turns are full, and the blue arc says how long that is. The disc has nothing to press until then. | <img src="circles/filling.png" width="220"> |
| **New, while the last one fills.** One thing is recorded at a time. This one begins when the blue arc of the other has run out. A press takes it back. | <img src="circles/soon.png" width="220"> |
| **Two circles.** The second plays and is open. Its ring has two arcs, for two turns. | <img src="circles/two.png" width="220"> |
| **Five circles, one off.** Filled is on, pale is off. The half turn is smaller and its hand goes round twice. | <img src="circles/five.png" width="220"> |
| **The third was pressed.** It was heard: it is blue, and it falls silent when the arc has run out. A second press takes it back. | <img src="circles/off-soon.png" width="220"> |
| **The turn has come.** It is off. The same press turns it on again. | <img src="circles/off.png" width="220"> |
| **Pressed again.** It was heard, and it plays from the turn on. A second press takes it back. | <img src="circles/on-soon.png" width="220"> |
| **The third is open.** Its name was pressed. It is off, so "Clear" is there. | <img src="circles/open-off.png" width="220"> |
| **Cleared.** Its place is kept, and the disc puts it back. | <img src="circles/cleared.png" width="220"> |
| **Put back.** It is as it was before "Clear", and off. | <img src="circles/put-back.png" width="220"> |
| **Louder, to the end.** 150% is the loudest. The middle of the small circle has grown. | <img src="circles/loudest.png" width="220"> |
| **Softer, to the end.** 10% is the softest. The middle is small, and it is still on. | <img src="circles/softest.png" width="220"> |
| **A layer is added.** What is played now is blue, and goes into this circle alone. | <img src="circles/adding.png" width="220"> |
| **The layer is done.** "Undo layer" takes it away again. | <img src="circles/layered.png" width="220"> |
| **Undone.** The layer is gone from this circle, and "Put back" brings it back. | <img src="circles/undone.png" width="220"> |
| **All stopped.** All are pale and no hand moves. A press on a small circle chooses what will play. | <img src="circles/stopped.png" width="220"> |
| **A turn can be kept.** "Keep" has its red ring: the last turn was played and not recorded. | <img src="circles/keep-before.png" width="220"> |
| **Kept.** The last turn is a circle now, and it sounds at once. | <img src="circles/kept.png" width="220"> |
| **Nobody plays.** For the trial: a circle that is recorded now has silence in it. | <img src="circles/nobody.png" width="220"> |
| **Almost full.** The line says for how long there is room. | <img src="circles/almost-full.png" width="220"> |
| **Full.** "New" says "No room", and the line says what to do. | <img src="circles/full.png" width="220"> |
| **12 circles.** The third row is seen in part, so there is more to scroll to. | <img src="circles/12.png" width="220"> |
| **30 circles.** "New", "Keep" and "Stop all" are where they were. | <img src="circles/30.png" width="220"> |
| **The sound ended.** No circle can be pressed. Opening the page again helps. | <img src="circles/broke.png" width="220"> |

At 1280 pixels:

| | |
|---|---|
| Nothing yet <img src="circles/wide-0.png" width="440"> | Five circles <img src="circles/wide-5.png" width="440"> |
| 12 circles <img src="circles/wide-12.png" width="440"> | 30 circles <img src="circles/wide-30.png" width="440"> |

## How others would go at it

- **Conal Elliott** asks for the function first. It is the formula at the top, and the trial evaluates exactly that: it has no tapes, and a circle's sample is looked up in the microphone, which is a function.
- **Edward Kmett** asks what acts on what, and finds the normal form and the least common multiple.
- **Alexis King** asks which wrong value the type admits. It is why the cycle counts grains, why `Hands` is inside `Going`, and why there is no `waiting: bool`.
- **Justin Le** would write the fold as one function from a state and a press to a state, and the clock's own changes as a second function of a sample. They are `press` and `by`, as in the looper.
- **The Rust maintainers** would not put a list that grows on the audio thread. The pool and its queue are theirs.
- **Bret Victor** asks to see what will happen before it does. The length stands in the ring before the second press, and the arc runs out before the turn.
- **A musician with both hands full** has half a second. "New" and "Stop" never move, and a filled middle is seen from the corner of an eye.

## Questions before a new concept

**Circle.** *Meaning:* a periodic function of the clock. *There already:* `Loop` in `log.rs` is one, without a start and a loudness; it becomes this. *Law:* 1 to 4. *By construction:* its length is a part or a multiple of the cycle. *What goes:* `Phase`, `Back`. *Language:* none; five presses for one circle are not enough for one.

**Cycle.** *Meaning:* the unit of length. *There already:* nothing; `clocked` has ticks, and a tick has no half. *Law:* `3 · third = cycle`. *By construction:* it is a number of grains. *What goes:* nothing.

**Switch.** *Meaning:* a step function of the clock with at most one step to come. *There already:* `clocked::timed` has a list of events at ticks for a circuit to be run offline; `clocked::log` is a bounded log of late events. A switch keeps one step, so it needs neither. *Law:* a press and a second one before the turn leave the function as it was. *What goes:* any "waiting" state.

**Pool.** *There already:* `clocked::pool::Pool` is a fixed number of equal circuits with ids, which is right for voices and wrong for memory: its parts all exist from the start. What is missing stands in [`what-was-missing.md`](what-was-missing.md).

**Is there a list of steps with a walker in two places?** In the looper, yes: the log is folded by the program, by the ring and by the audio thread, and all three call one `press`. The trial keeps to that: the page and the audio thread run one crate.

**What the libraries have for the screen.** `button`, `button_waiting`, `button_unavailable`, `choice`, `Disclosure`, `Offers` for the keys, and `foreign` with `scene` for the pictures. There is no control for a quantity (softer, louder); two buttons and a number serve, and nothing is missing.

## Two simplicities

*Behaviour.* Simpler: one rule for when a circle turns on or off, and the same place for "begin" and "finish". More complicated: a person meets lengths, and "off" is not at once. The stop button is there for "at once".

*Code.* Simpler: first recording, layer and keep are one `Take`, and cleared is a cell and not a phase. More complicated: the memory, which is a pool and not two tapes.

## The stored form

A browser keeps a loop today: its `Loop`, and the pieces of two tapes. In step 2 it becomes a set with one circle. Its length is moved to the nearest grain: up to 24 samples are left out or added at the end, and the 256 before them are blended as a seam is. The old form is read once, when the page is opened, and written in the new one. The reader of the old form is a step in the database's own upgrade and nothing else can call it.

## Order

1. This note and the page to try.
2. The log, the pool and the laws in `flooper`, with one circle on the page as before.
3. The page, then the Linux window.

Not in it: a metronome, tapping a tempo, stretching time, effects, export, groups, and putting circles together.

## What the trial is, and is not

Nobody hears a microphone there. **A band plays for the person:** drums, a bass, chords and a tune, each computed from the clock. While the person records, one of them plays; when the recording is finished the next one goes on over it. So there is always something to record and something to keep. The band follows the cycle that the person made.

A layer there ends by itself after a minute. The sound tells the page ten times a second where it is, so the words follow a turn by a tenth of a second; the hands and arcs are drawn from the audio clock and do not.

It has no tapes, so it costs no memory, and it says nothing about how a pool of pieces runs. The room is counted as the looper will count it, and "Almost full" starts with little of it.

It leaves out the microphone with its lateness, and moving a layer by ear; both are as today.

## What others do

I read the chapters of [Loopy Pro's manual](https://loopypro.com/manual/) on the first loop, the clock, recording what was just played, and gestures. I had them as summaries, for the pages are long. The same here: the first loop gives the length; the others are whole turns; what was just played can be kept by whole turns. Different here: it has a gesture for each thing (two fingers add a layer, a turn of two fingers moves, a swipe clears), and here each thing is a button on the open circle. It rounds a free recording to the nearest bar by default, and here only a late press is cut. I did not find in it when a loop that is turned off falls silent, or what clearing the first loop does to the length of the others.
