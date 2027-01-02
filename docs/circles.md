# Many circles

The looper has one circle. This note says what several are, what a person sees of them, and in which order they are built. The page to try stands at `/circles/`; it is a trial, and the looper itself has one circle until the player has tried it.

This is the second trial. The player found the first one confusing. [What the first trial taught](#what-the-first-trial-taught) says what was changed. The arithmetic stayed.

## What it means

Time is the sample clock: one line of whole numbers. What the person plays is a function of it, as in [`design.md`](design.md).

**A circle is a periodic function of the clock.** It has a length `len`, a start, a tape that gives a sample for each place below `len`, a loudness, and a switch that is on or off at each sample.

    circle(n) = loudness · switch(n) · tape((n − origin − start) mod len)
    what sounds at n = the sum of circle(n) over all circles

`origin` is the sample at which everything was last started together. No circle waits for another and none tells another anything, so there is nothing that could drift and nothing that corrects a drift.

**The first circle's length is the cycle.** Every other length is a whole number of cycles, or a half, a third or a quarter of one. "Together" is a statement about these lengths and nothing else: after one cycle each part of it is where it was, and after as many cycles as the least common multiple says, all of them are.

**A tape is a sum of takes.** A take is an interval of what was played, and the place at which it began. The first recording is one and each layer is one.

**Every press acts at once.** A switch or a loudness that changes does so over 256 samples, five thousandths of a second, so that nobody hears a click. The circles turn whether they are heard or not, so one that comes back is in time without waiting for anything.

### A third is exact for ever

The cycle is counted in grains of 48 samples. 48 is divided by 2, 3, 4, 6, 8, 12 and 16, so each part of a cycle is a whole number of samples. The type holds the number of grains, so a cycle that has no third cannot be written.

The press that ends the first circle moves by at most 24 samples, half a millisecond at 48 kHz. It happens once: the circle is half a millisecond longer or shorter than it was played, in every turn by the same, and the seam is blended as today. The ear gets a tempo, not an error that grows.

The other way was to keep the length as it was pressed and let the place in a third be a fraction. Then a sample lies between two samples of the tape, and what sounds is computed from several. The samples would no longer be those that were recorded, and the law "bit for bit" would be lost for a third that nobody may ever record.

### What a length snaps to

The lengths are a ladder: ¼, ⅓, ½, 1, 2, 3, … cycles. None is shorter than a tenth of a second and none longer than a minute, which is today's rule, or than the room that is left.

A recording of `r` samples gets the shortest length with `r ≤ len + slack`, where the slack is the least of an eighth of the length, an eighth of the cycle, and a quarter of a second.

- **A late press** is within the slack. What was played after the end is not in the circle.
- **An early press** ends the recording where it is. The circle plays at once, in its full length, and is silent from the place where it was ended.
- **A press that is early by less than the slack** was meant for the end. The circle plays at once, and the little that is missing is still recorded, so that the seam has no hole.

To the nearest length would be the other rule. It throws away up to half of what was played, where this one throws away a quarter of a second at most.

A recording may begin anywhere in the cycle. It comes round where it was played, because its start is part of it.

### What acts on what

| What a person does | What it does to the function | |
|---|---|---|
| louder | multiplies the values | commutes with all below |
| silence, play | multiplies by 0 or 1 at each sample | commutes with all below |
| add a layer | adds a tape | commutes with another layer. Louder is done to the sum, and not to each layer: the division to whole numbers would round each by itself |
| undo | takes the last take away | only with what is not a take |

So a circle has a normal form: the sum of its takes, then switched, then made louder. It is what the type holds, and it is why the order of these presses does not matter to the sound.

**Is it an existing idea?** The circles are periodic functions on the integers, and adding them gives one whose period is the least common multiple. That is a ring of functions with an action of ℤ on it. A rotation by the cycle leaves each part where it is, so what is "in time" is what the cycle fixes.

**Does it compose with itself?** Yes: a sum of circles, each switched on and off by its own periodic function, is a circle. [A circle made of circles](#a-circle-made-of-circles) is built on that.

### The cycle belongs to all of them

Clearing the first circle does not clear the cycle while another circle stands. The others are measured by it and the person still plays to it. When no circle is left, the next recording is a first one and gives a new cycle. Until then "Bring back" gives back what was cleared, with the cycle.

## The types

What the trial has, in `crates/circles/src/`:

    Cycle(NonZero grains)                       no cycle without a third, and none of length 0
    Length = Quarter | Third | Half | Turns(NonZero)
    Take { since, until, place }
    Circle { made: Made, loudness }             circle.rs
    Made   { length, first: Take, under: [Part], last: Last }
    Part   = Played(Take) | Circles(Take, [Inner])
    Last   = Nothing | Kept(Part) | Undone(Part) | Tapped(Old | New, the taps before, the taps after)
    Inner  { nth, made: Made, phase, steps: Steps, mute, was: Level }
    Steps  { first: Level, then: [(since, Level)] }          Level = Silent | At(Loudness)
    Cell   = Circle(Circle, Switch) | Cleared(Circle, Switch, when) | Free        set.rs
    Switch = On | Off | Until(sample)
    Hands  = Free | New { nth, from, longest, pressed, changes } | Layer { nth, since, room } | Taps { nth, since, began, now, changes }
    Clock  = Stopped | Going { origin, hands }
    Set    = Blank | First { from } | Together { cycle, clock, cells }

The `start` of the formula is the `place` of a take: the place in the circle of its first sample. `New` has the longest length that had room when it began. A cell is `Free` while its circle is recorded, and when the tape of a cleared one was needed. A switch is not a function of time, but for `Until`: the audio thread keeps what was so a few moments ago, for the 256 samples of a change and for a press that arrives late.

One thing is recorded at a time, because `Hands` is one value. Nothing is recorded while all is stopped, because `Hands` is inside `Going`. A circle without a cycle cannot be written.

**What can still be written and is wrong:** a number that no circle has, in `Hands` and in a press; a press on such a circle does nothing. A take that ends before it begins. A length longer than a minute or shorter than a tenth of a second, because the limits depend on the cycle. More tape than there is room, which the law `there_is_room_for_all_that_is_kept` rules out for every order of presses. And `Together` with every cell cleared says almost what `Blank` says; the two differ in what can be brought back, so both stay.

**What goes away in step 2:** `Phase` with its five cases and the two lengths inside them. It becomes `Set`, and `Back::Cleared` becomes `Cell::Cleared`.

## Laws

In step 2 each is a test on the looper's own tapes. The trial has the first five on its own fold, in `crates/circles/src/laws.rs`.

1. Circles of a cycle and of its parts are in the same places after ten hours as at the start.
2. A press on one circle leaves the samples of every other as they were, bit for bit. Undo is one of these presses.
3. The order in which circles were made does not matter to the sum, and presses on different circles at one sample can come in any order.
4. A press acts at its sample, whenever it arrives: with presses that come late the audio thread plays what the log says, and two hosts with the same log give the same samples.
5. What is taken away comes back as it was.
6. With one circle, the looper gives the samples that it gives today for the same log with the end of its first recording moved to the grain. Not "the same log": the end moves by up to 24 samples, and this is the one place where today's sound changes.

Beside these, `what_is_cleared_makes_room` and `a_full_recording_ends_in_the_middle_of_a_block` hold what the sections on room and on lengths say.

The sum is of whole numbers, as the tapes are today. A sum of floats depends on its order in the last bit, and law 3 would be false.

## A circle made of circles

To silence one circle and bring in another is to play an instrument. What one plays there can be a circle too.

### The types

A circle is a length, its parts and a loudness. A part is a take of what the hands played, or the circles that were pressed while it was recorded, with the time of that recording. On the page a circle has a switch, and inside another circle it has steps. The types are [above](#the-types).

**A take stays a take.** One shape for a tape and a circle, a part with steps over the place, does not do. A layer that goes round three times sums three samples of the tape at one place, and the tail of each round lies over the head of the next, so one step for each place cannot say it without a part for each round. A take says from when to when, which is its steps, and the place where it began, which is its phase. It stays as it is.

**A circle inside another is a take whose tape is a circle.** The tape is read at the samples of the clock from `since` on. An inner circle is read at the same samples: what it was then, at the level that its steps have then. The loop over the samples, and the 256 samples that blend the seam, are one piece of code for both.

    circle(p) = loudness · Σ over its parts: level(p) · of(p + phase)        of a circle: of its own parts, before its loudness

The loudness that the circle had when it was pressed is in its steps, so `Made` has none.

### How it is played

**With the press that is there.** Press the empty circle, silence and play circles, press again. It records both what the hands play and what they press, because while it records the person does either or both, and a page that asked which would be asking a question with one answer.

**Which circles go in: those that were pressed while it recorded**, by Silence, Play, Softer or Louder. A drum that sounds all the time under it was not played by anybody in that time, so it stays outside and stays heard. A pressed circle goes in with all of its steps, also from before the first press.

**What happens to those on the page.** The new circle has its first whole turn behind it at one sample, `since + len`, or at the press that ends it where that is later. At that sample the circles in it fall silent on the page (`Switch::Until`), and it sounds instead: each is heard once. A press can play them again. Where all is stopped before that sample, they are silent from then on, and "Play again" begins the new one alone.

**What can be done while it records.** A press on a circle silences it or plays it, and that is a step. The line has only "Done" and "Throw away", so Softer and Louder come after. A layer, Undo, Clear, Bring back and "Record the taps again" change what a circle is, so they are not offered until the recording is done. "Throw away" takes the recording away and leaves the circles as the person has them.

**When somebody silences a circle only because it disturbs**, it goes in too, for the part in which it was heard. What sounds is still what was played. "Take out" takes the circles out of the new one and gives them back to the page, heard where they were heard. What was done to one since stays, and one that was cleared since comes back. What the hands played stays in the new one. "Put in" puts them back. I expect this to be the thing that a player meets first. A reader who got only pictures of it, and was told that circle 1 was silenced because it disturbed, saw from "in 3" and the small disc that circle 1 would be heard in circle 3, and guessed that "Take out" would undo that, but not what it would take out. So the button names it: "Take 1 out", and "Take them out" for more than one.

**Undo takes away the last thing that was added**: the circles of the recording, or a layer, or the new taps. One press, not a history.

### The circles in it are as they were

A part holds the circle that was there, not a name for it. What is done later to the small one, louder or a layer or "Clear", does not reach into the big one. The other answer, that the big one follows, would change what was recorded by a press somewhere else, and law 2 would be false.

**The number is the part's.** While a circle is held inside another, no new circle gets its number, so "with 1 and 3 in it" stays true and "Take out" has a place to put each back.

**It costs little memory.** Pieces of tape are written once. Two circles that hold the same take hold the same pieces, which are counted once. A piece is given back when no circle holds it. What is new for a part is its steps.

### A part of 3 cycles in a circle of 4

The part begins where it was when the recording began, goes round once and a third, and at the seam begins again at that same place. It does not run on into its second third. So the part jumps at the seam, and that is what was asked for: what comes round is what was played. To let it run on would give a circle whose true length is 12 cycles while its edge says 4. Whoever wants the 12 records 12.

### How deep, and what a block costs

As deep as the player goes. It is a tree, and it cannot hold itself, because a part was finished before the circle that has it. A block costs one look into a tape for each take that a circle has, also where its steps hold it silent, and each part walks its steps for every sample. A circle that is in two parts is read twice. A circle with many takes could be written down as one tape. Nothing does that: by [the measurement below](#how-long-a-block-takes) a block does not come near its time with the takes that a person records. The measurement is of layers; it has no parts with steps in it.

### To see into it, and to change a tap

A circle made of circles has small discs in it, one for each circle, and "Open" in the line. The page then shows its parts as circles: each edge has bars where the part is heard and none where it is silent, and what the hands played is one more disc, which has no press. "‹ All circles" where the title stands, or Escape, leads out.

Inside, a press silences or plays a part, and it is heard at once: a press in a silent circle plays the circle too. That is a switch over the part's steps: a second press gives the steps back as they were. Softer and Louder are not offered inside, because a part's loudness is in its taps.

"Record the taps again" goes round once. The parts are then like the circles on the page: each begins as it is heard at that sample, the presses are the new steps, and after one turn they stand in place of the old ones. "Old taps" gives the old ones back, and "New taps" the new ones. "Throw away", or leaving, keeps the old ones. While it goes round the parts are red, as a circle that records is, and "Throw away" stands where "Old taps" comes afterwards, so a press just after the end does what was meant.

What is heard while changes are under way is the first value, and for each change its difference times its ramp. That is linear in the samples, so the fade of a sum is the sum of the fades, and the page, which changes the sum of a circle, agrees with the steps, which change each part of it. What is left is rounding: at most one step for each change under way and each part. When the ramps are full the two are equal, bit for bit. Of presses at one sample the steps keep the last, as the page does.

Inside a part that is itself made of circles is not opened: the trial goes one level deep. To move one tap by hand would need a drag, and is left out.

### Laws

Each is a test in `crates/circles/src/laws.rs`.

1. The big circle equals what was heard from its parts at that place: recorded from sample `s` over `len`, its sample at `s + k·len + p`, for every turn `k ≥ 1` and place `p`, is the sum of the circles and the hands as they were heard at `s + p`, bit for bit but for the 256 samples of the seam (`the_big_circle_is_what_was_heard`).
2. A press on a small circle afterwards leaves the big one's samples as they were (`a_press_on_a_small_circle_leaves_the_big_one`).
3. "Take out" after such a recording gives the page's circles back as they were, and "Put in" gives the big one back (`taking_out_gives_the_circles_back`).
4. A circle inside a circle inside a circle is in the same places after ten hours (`circles_inside_circles_stay_in_their_places`).
5. There is room for all that is kept, also when circles share pieces (`what_is_held_twice_takes_room_once`).

Taps that are recorded again sound as they were tapped (`taps_are_what_was_heard`). Law 1 asks that the crossfade of a press is made for each circle by itself, and not for the sum, and where a circle does not change there is none. Otherwise a press on one circle moves the last bit of the others for 256 samples.

### Questions before a new concept of a circle made of circles

| | `Circles` part and `Inner` | `Steps` | `Switch::Until` | taps again |
|---|---|---|---|---|
| Meaning | a circle, read at the samples of a recording | a level for each sample since the recording began | heard up to a sample | steps recorded a second time |
| There already | `Take` reads a tape at the same samples | `heard` and `loudness`, which hold one value | `heard`, which has no time | the `New` recording, which records steps |
| Law | 1, 2, 4 | 1 | 1: no sample is heard twice | `Old taps` gives the samples of before |
| By construction | no circle holds itself; a part has no loudness beside its steps | a level is silent or a loudness | a circle cannot wait to fall and be off | one thing is recorded at a time, in `Hands` |
| What goes | `heard` | | | |
| Language | the tree | none: a list of changes | none | none |

A closed sum that a list mirrors: `Press` as bytes, in `crossing.rs`, has a row for each constructor. The lack is entry 79 of [`what-was-missing.md`](what-was-missing.md).

### Two simplicities

*Behaviour.* Simpler: nothing is new before a circle is pressed while another records, and what comes round is what was done, whether the hands played or pressed it. More complicated: a circle can now go silent without a press, once, when it is taken into another; there is a second place, inside a circle; and after the taps are recorded again, "Take out" is gone, because Undo is one press and not a history.

*Code.* Simpler: one loop reads tapes and circles; the crossfade is the circle's own. More complicated: a circle is a tree, so what is needed, what room is taken and what is drawn are walks; the switch has a third state; there are two new presses.

## Keeping the circles, and taking them out

Three needs, and one value. **A project is the program, and a sound file is one reading of it.** Both come from the `Set` and its pieces of tape. There is no second description of the circles.

### The page opens tomorrow as it was

Nobody presses "Save". After each press the device holds the new `Set`, and after each recording its pieces of tape, which are written once. It is what the looper does today with one circle, in the browser's database, by the same script. What the circle cleared last needs is kept too, because it can be brought back.

When the browser refuses for want of space, the circles go on sounding, and a line stands that says so, as today: what is new is gone when the page is closed. Beside it stands "Save a project", which puts it into a file where there is space.

A browser can also throw such data away. By [MDN's page on it](https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria), all of a site's data goes at once when a disk is full, the longest unused site first, and Safari deletes it after seven days of use without a visit. A page may ask to be spared the first. The looper asks when the first circle is recorded. I did not find that it helps against the second. So the file is not a luxury, and it is offered from the first circle on.

### A sound file

What a browser can write, and what opens:

| | Who can write it | Size of a minute, mono | What opens it |
|---|---|---|---|
| WAV | we, in a few lines: a header and the samples | 5.8 MB | Android has [mp3, 16-bit WAV, and AAC in `.m4a` from version 10](https://developer.android.com/media/platform/supported-formats) |
| mp3 | an encoder that the page brings | 1 MB at 128 kbit/s | the same list; every browser of [MDN's table](https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Audio_codecs) |
| AAC | the browser's `AudioEncoder`, [not in Firefox on Android](https://raw.githubusercontent.com/mdn/browser-compat-data/main/api/AudioEncoder.json), and [no browser has to have any codec](https://www.w3.org/TR/webcodecs-codec-registry/) | 1 MB | see above |
| what `MediaRecorder` writes | every browser, but WebM, Ogg or MP4, as the browser likes | less than 1 MB | not one type for all |

`MediaRecorder` listens to a sound that plays, so a minute takes a minute.

**The button is mp3.** It is the one that the same page can write in every browser and that the most things open. WAV needs no encoder, but a song of three minutes is 17 MB, which is much for a chat.

- *What it adds:* `wasm-media-encoders` 0.7.0 has a module of 133 kB, 66 kB when it is sent packed. It is fetched at the first press of the button, and not with the page. `lamejs` is about as large (58 kB packed), and the whole of it is under the LGPL. `@mediabunny/mp3-encoder` is 118 kB packed.
- *The licence:* all three contain LAME, which is under the LGPL. The package says MIT for its own part. So the module stays a file of its own that somebody can replace, and LAME's licence and where its source is stand beside it. The patents on mp3 have ended, by the page of MDN above.

**WAV is beside it**, as "WAV, for a music program". It has each sample as it is heard, and one turn of a circle in it repeats without a gap. An encoder of mp3 adds silence at both ends, so an mp3 does not.

I have not sent files through chats, and the search found no list for them. That is to be tried on two phones before the button is built, and if a chat refuses mp3 the decision falls.

**How long is the file.**

- *Of one circle:* WAV has one turn of it. mp3 has as many whole turns as make half a minute, because two seconds are nothing to send.
- *Of all that is heard:* until all circles are at their start together, which is the least common multiple of their lengths, and then the file ends where it began. 4, 6 and 3 cycles of two seconds are 24 seconds. 7, 11 and 13 would be more than half an hour. So where it is longer than five minutes the file ends after the last whole turn of the longest circle before that, over a fade of two seconds.
- The button says it before the press: "mp3, 0:24" or "mp3, 4:46 of 33:22".

### A project

One file with the `Set` as it is stored on the device and the pieces of tape that it needs, as whole numbers and not compressed by loss. `open(save(set))` is `set`, so it gives the same sound, sample for sample. A minute of tape is 11.5 MB at today's four bytes a sample; the same pieces in a circle of circles are in the file once.

The file is read at the border: what is not a project, or one from a later looper, is refused in words and changes nothing. To open one puts the circles that were there aside, and "Bring back" gives them back until something is recorded.

### Where they are met

"Save a project", "Open a project" and "A sound file" are for all circles, so they stand where "Stop all" stands. "A sound file" of one circle is in its line.

## Room

A tape costs four bytes a sample, 192 kB for a second. Today's looper has two tapes of a minute from the start, which is 23 MB. Thirty circles like that would be 690 MB, and almost all of it silence.

So a circle has no tape of its own size from the start. **There is one pool of pieces.** A circle is a list of pieces. The audio thread allocates nothing: whoever is beside it keeps some free pieces ready in a queue, as orders are sent today, and gives another when one is taken. On Linux that is the window's thread. In a browser it is the message between two blocks, in which the memory may grow.

The trial has the pool, without the queue: `crates/circles/src/tape.rs` takes all its memory at the start, in pieces of 4,096 samples, writes down all that is played, and gives a piece back when no circle and no late press can ask for it.

A cleared circle keeps its pieces, because it can be brought back: until a recording takes its place, until a recording has too little room without them, or until a new first circle is begun because none is left. So clearing always makes room.

**The limit is minutes of sound.** It is stated once, as 20 minutes for all tapes together (230 MB). The trial has five. A browser tab on a phone is ended somewhere above that, and it does not say where. The time of a block is not the limit, by the measurement below.

**What the person sees:** nothing while there is room. The longest length is the longest that fits, so a recording that reaches it ends by itself, as it does today at a minute. Without room there is no empty circle, and the line says "No room for another circle. Clear one to make room."

### How long a block takes

`cargo run --release -p flooper --example circles` reads and adds that many of today's tapes, each of its own length with a layer on it, in blocks of 128 samples.

| Circles | A block takes | 999 of 1,000 blocks take less than |
|---|---|---|
| 1 | 0.7 µs | 7 µs |
| 8 | 5.6 µs | 34 µs |
| 32 | 22 µs | 54 µs |

A block lasts 2,667 µs. That was one core of a server on 2 January 2027, compiled for it and not as a browser's module. A phone that needs ten times as
long spends a tenth of each block on 32 circles. The pool adds one look into a list of pieces for each circle, and is not in this measurement.

A circle made of circles has more than one take to read. `cargo run --release -p circles --example takes` plays one circle of so many takes of a tape, on the same server:

| Takes | A block takes | 999 of 1,000 blocks take less than |
|---|---|---|
| 1 | 2 µs | 19 µs |
| 16 | 16 µs | 58 µs |
| 64 | 59 µs | 103 µs |
| 256 | 242 µs | 860 µs |
| 1,024 | 945 µs | 1,983 µs |

Each take is about 0.9 µs. A phone that needs ten times as long spends its whole block on some 270 takes that are heard at once. A take is a recording that somebody made, so the trial writes none down.

## What the person sees

One screen, from the top: the title with "Stop all"; the circles; the line with its buttons; what the person plays. At 390 by 844 pixels also 30 circles do not scroll. On a lower screen, where a circle would be less than 56 pixels wide, the circles scroll and the rest stays. Pictures of the states are in [`circles/`](circles/) and [below](#each-state-as-the-page-draws-it).

**The person makes the sound.** Strings under a row of keys are there at once. The microphone is the other choice, and the page says to use headphones, for otherwise the circles are recorded too.

**There is one kind of circle, and the page is full of them.** They share the room: one is large, thirty are small. Each says what a press does by a sign: a red dot records, a square ends, two bars silence, a triangle plays. A press acts at once.

**One circle is always empty.** It has the dot. A press records into it, a press ends that, it plays, and a new empty one comes. It is the only way to make a circle.

**The edge is the length.** The small bars on it are what was recorded, how loud at each place. A hand goes round where the sound is. While a circle is recorded its edge is the length that it would get if it were ended now, and the hand fills it. Where the recording becomes longer than that, the edge becomes the next length, and what was filled is a smaller part of it. So one sees where it will end. Ended early, it plays at once, and the rest of its edge has no bars.

All hands have one top, the moment at which all began. Hands of circles of the same length go together.

**The page does not jump.** When a circle comes, the others move to their new places in one movement. It begins a quarter of a second after the press and takes less than half a second, so nothing moves under a finger that is still there.

### The line: where you are, and what you can do

One circle has the focus, and is filled blue. The line names it, says whether it is heard and how loud, and has a button for each thing that can be done with it now. On a computer each button has its key on it. What cannot be done is not there, and each button has its own place of six, so the others do not move.

| | Here |
|---|---|
| a circle that plays | Silence, Add a layer, the Undo of what was added last, Softer, Louder, Clear |
| a circle that is silent | Play, the Undo of what was added last, Softer, Louder, Clear |
| inside a circle | Record the taps again, Old taps or New taps |
| while the taps are recorded | Throw away, in the place of Old taps |
| the empty circle | Record; Bring back, after something was cleared |
| while it records | Done, Throw away |

At its sides stand the ways to the next circles, and they say which: "‹ 1", "3 ›", and "New ›" to the empty one. They move the focus and change no sound. A press on a circle moves the focus to it too, and does what its sign says.

| Key | Does | Key | Does |
|---|---|---|---|
| Space, Enter | what a press on the circle does; inside a circle, Record the taps again | `1` … `9` | the focus to that circle; inside a circle, a press on that part |
| arrows | the focus to the circle beside, above or below | `r` | Add a layer; inside a circle, Record the taps again |
| `-`, `+` | Softer, Louder | `b` | the Undo or Redo of what was added last, Bring back |
| `x` | Clear | `p` | Stop all, Play again |
| Escape | while it records: Throw away; inside a circle: All circles | `o` | Open |

The keys of the strings are letters by their place on the keyboard, and these are letters by their name. None of them is on a string on a German or a French keyboard.

### Each action, state by state

Everything happens on this device, so no action waits for an answer.

**Record.** *Before:* a red dot. *Tapped:* the circle is red and has a square. Until the sound of the page has begun, which is at the first press, the line says "The sound begins" and nothing can be pressed. *Done:* it plays and has two bars. *Ended early:* the same, and it is silent from where it was ended. *At the longest length:* it ends by itself. *Refused:* there is no dot, and the line says what makes room. *Undone:* "Throw away" while it records, "Clear" after, and "Bring back" after either.

**Silence, Play.** *Before:* two bars, or a triangle. *Tapped, done:* the circle is pale or dark at once, and the sign is the other one. Its hand goes on, because its place does. *Undone:* the same press.

**Add a layer.** *Before:* on a circle that is heard, for one plays along with it. *Tapped:* the circle is red, what is played is drawn outside its bars, and it goes on sounding. It can go round several times. *Done:* "Undo layer" is there. *Undone:* that, or "Throw away" before; then "Redo layer" stands in its place. *Refused:* without room the button is not there.

**Softer, Louder.** *Before:* "100 %" in the line. *Tapped, done:* the number, and the height of the bars on the edge. *At the end of the scale:* the button is not there. *Undone:* the other button.

**Clear.** *Tapped, done:* the place is an empty circle, with the focus. *Undone:* "Bring back" gives back what was cleared last, and then what was cleared before it. A cleared circle is gone when a new recording takes its place or needs its room, or when a new first circle is begun. No question is asked before, because nothing is gone at the press.

**Stop all, Play again.** *Tapped:* all are silent at once. "Play again" starts from the top those that were heard. A press on one circle while all is stopped plays that one alone, and a recording begins alone too. The others are off then, and come back one by one.

**The microphone.** *Before:* "Strings" and "Microphone". *Tapped:* the browser asks. *Done:* the keys give way to one line about headphones. *Refused, without one, or unplugged later:* the strings are there again and one line says why. *Undone:* "Strings". Nothing above moves in any of these.

**The sound ends by itself.** "The sound ended. Open this page again." No circle has a sign and nothing else is offered.

The Undo of what was added last is named after it: "Undo layer" and "Redo layer", "Take 1 out" and "Put 1 in" for circles, "Old taps" and "New taps".

### A circle made of circles, state by state

- **Before:** nothing on the page is new.
- **Tapped:** a new circle records, and the others can still be silenced, played, made softer and louder.
- **On its way:** a circle that was pressed says "into 3", and the line says "with 1". It sounds as it is pressed.
- **Ended early:** the new circle goes on to its end, and the marked ones sound until then.
- **Done:** they turn pale and say "in 3"; circle 3 has a small disc for each, and the line says "Circle 3 plays · 100 %" over "Open · 1 ›".
- **A pale one:** the line says "Circle 1 is silent · 100 %" over "in circle 3". A press plays it again.
- **Opened:** the parts of circle 3, "‹ All circles", and "Record the taps again".
- **Kept on the device:** nothing is; the trial keeps no circles.
- **Refused:** without room there is no empty circle, and the line says "No room for another circle. Clear one to make room." "Open" is never refused.
- **Undone:** "Take 1 out" gives the circles back to the page, and "Put in" takes them again.

### How a person meets each thing

With no circle there is only the empty one, and the page is that one dot and the keys.

| | What makes it appear | What says what it does |
|---|---|---|
| to record | it is there | the dot; the word "Record" in the line |
| to end it, to throw it away | the first press | the square; "Done" and "Throw away" are the only buttons |
| another circle | the end of the first | the same dot once more |
| to silence | the first circle plays | the two bars, and "Silence" with the same sign |
| layer, loudness, clear | the first circle plays: it has the focus | the words on the buttons |
| the focus | the second circle | the blue, the name in the line, and the ways with their numbers |
| a length | the second circle is recorded | its edge |
| to bring back | something was cleared or thrown away | "Bring back", where the focus now is |
| a circle made of circles | a circle is pressed while another records | the small discs in it, "in 4" on those that went in, and the line |
| to open it | the focus is on such a circle | "Open" in the line, with the numbers of the circles |
| *later:* to keep and to take out | the first circle plays | words beside "Stop all" |

What the fresh readers did not find by themselves is [below](#what-fresh-readers-said).

### Layout at 2, 5, 12 and 30 circles

The circles are laid in as many columns as make them largest. The empty circle counts. At 390 by 844 pixels that is one column for one circle and the empty one, two for two to five circles, four for 12 and six for 30, where each is still 58 pixels wide to the finger. At 1280 pixels they are larger and the line is one row. The line, the buttons and the keys keep their places at any number. The pictures at 1280 pixels are of a computer with a mouse, so they have the keys on the buttons.

## Each state, as the page draws it

The scenes in `web/e2e/circles.test.ts` take these pictures. The first seven, at 390 by 844 pixels, are somebody who comes for the first time.

| | |
|---|---|
| **1. Nothing yet.** One thing to press, and it records. | <img src="circles/1-empty.png" width="220"> |
| **2. It records.** The next press ends it. | <img src="circles/2-records.png" width="220"> |
| **3. It plays.** A press silences it. The dot is a new circle. | <img src="circles/3-plays.png" width="220"> |
| **4. The second records.** Its edge is the length that it gets if it is ended now. | <img src="circles/4-records-second.png" width="220"> |
| **5. Ended.** The second plays as well, at once. The next empty circle is about to come. | <img src="circles/5-fills.png" width="220"> |
| **6. Two circles**, and the next empty one. | <img src="circles/6-two.png" width="220"> |
| **7. The first is silent.** It is pale, and a press plays it again. | <img src="circles/7-silent.png" width="220"> |

All the rest:

| | |
|---|---|
| **The focus is on a circle that plays.** All that can be done with it is in the line. | <img src="circles/line.png" width="220"> |
| **A layer is recorded.** Only two things can be done. The empty circle waits, for one thing is recorded at a time. | <img src="circles/layer.png" width="220"> |
| **The layer is done.** "Undo layer" takes it away. | <img src="circles/layered.png" width="220"> |
| **Undone.** "Redo layer" stands where "Undo layer" stood. | <img src="circles/undone.png" width="220"> |
| **Cleared.** The place is an empty circle, and "Bring back" undoes it. | <img src="circles/cleared.png" width="220"> |
| **All is stopped.** "Play again" stands where "Stop all" stood. | <img src="circles/stopped.png" width="220"> |
| **No room.** There is no empty circle, and the line says what to do. | <img src="circles/full.png" width="220"> |
| **The microphone.** | <img src="circles/microphone.png" width="220"> |
| **The browser gave none.** The strings are there again, and the page says what helps. | <img src="circles/refused.png" width="220"> |
| **The sound ended.** | <img src="circles/broke.png" width="220"> |
| **12 circles.** | <img src="circles/12.png" width="220"> |
| **30 circles.** | <img src="circles/30.png" width="220"> |
| **In the dark.** | <img src="circles/dark.png" width="220"> |

At 1280 pixels:

| Light | Dark |
|---|---|
| <img src="circles/wide-0.png" width="440"> | <img src="circles/wide-0-dark.png" width="440"> |
| <img src="circles/wide-5.png" width="440"> | <img src="circles/wide-5-dark.png" width="440"> |
| <img src="circles/wide-30.png" width="440"> | <img src="circles/wide-30-dark.png" width="440"> |

A circle made of circles, in the scene `a circle made of circles`:

| | |
|---|---|
| **Circle 1 is pressed while 3 records.** It says where it goes. | <img src="circles/in-1-records.png" width="220"> |
| **Done.** Circle 1 is pale and says "in 3"; circle 3 has its disc. | <img src="circles/in-3-done.png" width="220"> |
| **Opened.** The parts, and what was played. | <img src="circles/in-4-open.png" width="220"> |
| **The taps are recorded again.** | <img src="circles/in-6-taps.png" width="220"> |
| **Done again.** "Old taps" gives back what was. | <img src="circles/in-7-tapped.png" width="220"> |
| **Taken out.** Circle 1 is back on the page as it was. | <img src="circles/in-8-taken-out.png" width="220"> |
| **Opened, at 1280 pixels.** | <img src="circles/in-4-open-wide.png" width="440"> |

## What the first trial taught

The player said: "It's quite confusing." What was wrong, and what is there now:

| The first trial | Now |
|---|---|
| A made band played, and the person recorded somebody else's sound without hearing what came from whom | The person plays. The band only made the circles that the trial can begin with |
| A circle was drawn twice, large and in a shelf, and a press on the two did different things | One kind of circle |
| Three ways to record: the disc, "New", "Keep" | The empty circle |
| The circles looked alike | Each has its number and the bars of its own sound |
| On and off waited for the turn, and a small arc said so | At once |
| "Turn", "turn it off to clear", "until the turn is full" | None of these words. The page shows the length and says "Done" |

**Left out on purpose:** to keep what was just played. It was a third way to record, and it asked the person to have understood the cycle. Its arithmetic is a take whose interval is in the past, and it can come back as that. To turn a circle on or off at the next turn is also gone, and so is a recording that goes on after the press that ends it; a circle made of circles repeats a tap where it was made, which serves more.

**What costs something.** At once means that a circle can be silenced in the middle of a sound. A player who wants it on the beat presses on the beat.

### Three ways to choose a circle on a phone

A press on a circle silences it. To make it softer one has to reach it without that. Three answers were drawn, and each was shown to a reader who had seen only its pictures and was asked to make circle 2 softer while circle 1 had the focus.

- **Ways at the sides of the line.** The reader knew: press "›", see the line say "Circle 2 plays", then "Softer". "My first impulse was to press circle 2, and that would be the mistake."
- **A tab with the number at each circle.** "Press the small 2. That is a guess." The reader could not tell whether the number was a button, and the hand of the circle ran into it.
- **Three dots at each circle.** "A guess: I expected a menu there." The reader named the dots as what confused most.

**The first one won.** It was the only one that was known and not guessed. It also is the only one that works with 30 circles: a circle there is 58 pixels wide, and a second place on it that a finger can hit needs 44 of them.

It has a cost, which two readers named: the first wish is still to touch the circle. That silences it, and a second touch plays it again; and the focus is then on it, so nothing is lost but a moment of sound.

### What fresh readers said

Four readers, one after another, each got six pictures in order (empty; the first records; it plays; the second records; both play; the first is silent) and nothing else. They were language models and not people. After each picture they said what a press would do. Between them the page was changed.

**Right, by all four:** the dot records; a press on the red circle ends it and it plays round; a press on a circle that plays silences it; a press on a pale one plays it again; the next dot is another circle; the blue one is the one that the buttons are for.

**Wrong, or not known, and what came of it:**

| They said | What I did |
|---|---|
| A triangle in a circle that records is odd: would it play? | A square |
| "Silence" and two bars are perhaps two things | The button has the sign of the circle |
| How loud is it? Nothing says | The line always says it |
| The hands point in different ways. Are they in time? | All have one top. The fourth reader still could not tell for circles of different lengths. The ear can; the picture does not prove it |
| A red dot in the way "›" is perhaps "record" and perhaps "next" | "New ›". No reader has seen this since |
| What is "Add a layer", beside a new circle? | Nothing. One press and "Undo layer" answer it |
| "Stop all" is gone while it records, and "Add a layer" for a silent circle, without a reason | Nothing. What cannot be done is not there, and this is the rule of the line |
| "Silent · 100 %" contradicts itself | Nothing. The loudness can be changed while it is silent |
| "Many circles" above one circle | Nothing. It is the name of the page |
| The circle and "Record" do the same | Nothing. The line has all that can be done |

The fourth reader was "about 95 %" sure of the fifth picture and "about 85 %" of the sixth.

None of them heard anything or pressed anything. The judge is a person who has never seen it and makes two circles and silences one within half a minute.

## How others would go at it

- **Conal Elliott** asks for the function first. It is the formula at the top, and the trial evaluates exactly that, sample by sample.
- **Edward Kmett** asks what acts on what, and finds the normal form and the least common multiple. He would say that a circle made of circles is the free thing over tapes, and that writing it down is a map that keeps sums.
- **Alexis King** asks which wrong value the type admits. It is why the cycle counts grains and why `Hands` is inside `Going`.
- **Justin Le** would write the fold as one function from a state and a press to a state. It is `press`, as in the looper.
- **The Rust maintainers** would not put a list that grows on the audio thread. The pool and its queue are theirs.
- **Bret Victor** asks to see what will happen before it does. The edge shows the length before the second press, and each circle shows its press.
- **A musician with both hands full** has half a second. A circle is pressed anywhere on it, it acts at once, and with 30 circles it is as easy to miss as any pad of that size. The keys are better then.

## Questions before a new concept

**Circle.** *Meaning:* a periodic function of the clock. *There already:* `Loop` in `log.rs` is one, without a start and a loudness; it becomes this. *Law:* 1 to 3. *By construction:* its length is a part or a multiple of the cycle. *What goes:* `Phase`, `Back`. *Language:* none; the deeds on one circle are too few for one.

**Cycle.** *Meaning:* the unit of length. *There already:* nothing; `clocked` has ticks, and a tick has no half. *Law:* `3 · third = cycle`. *By construction:* it is a number of grains. *What goes:* nothing.

**Part.** The table [above](#questions-before-a-new-concept-of-a-circle-made-of-circles) answers for it and for what it brought.

**Focus.** *Meaning:* which circle the keys and the buttons are for. *There already:* `Offers` and `Keys` of the library give the keys and the list of what can be done; the focus of its lists is for one column of rows. What is missing stands in [`what-was-missing.md`](what-was-missing.md), entry 78. *Law:* to move it changes no sound. *By construction:* it is no part of the `Set`, so the audio thread does not know of it.

**Pool.** *There already:* `clocked::pool::Pool` is a fixed number of equal circuits with ids, which is right for voices and wrong for memory. What is missing is entry 76 there.

**Is there a list of steps with a walker in two places?** In the looper, yes: the log is folded by the program, by the ring and by the audio thread, and all three call one `press`. The trial keeps to that: the page and the audio thread run one crate.

## Two simplicities

*Behaviour.* Simpler than the first trial: a circle is one thing with one press, every press acts at once, and there is one way to record. More complicated: there is a focus, which the looper does not have, because six things can be done with each of many circles.

*Code.* Simpler: first recording and layer are one `Take`; a switch is on or off and not a function with a step to come; cleared is a cell and not a phase. More complicated: the trial has tapes, because a person plays now; and the page has the line, the focus and its ways. The keys with their hands moved from the looper's page into `crates/hands`, which both pages use.

## The stored form

A browser keeps a loop today: its `Loop`, and the pieces of two tapes. In step 2 it becomes a set with one circle. Its length is moved to the nearest grain: up to 24 samples are left out or added at the end, and the 256 before them are blended as a seam is. The old form is read once, when the page is opened, and written in the new one. The reader of the old form is a step in the database's own upgrade and nothing else can call it.

Step 2 stores a circle with its parts from the start, so the form does not change twice: a length, a loudness and parts; a take as `since`, `until` and `place` into the pieces of tape; an inner circle as its number, its length and parts, its phase, its steps, its mute and how it was on the page. A part's circle is written inside it, so the same circle in two places is written twice and its pieces once.

## Order

1. This note and the page to try, with a circle made of circles. Saving and sound files are tried next.
2. The log, the pool and the laws in `flooper`, with one circle on the page as before.
3. The page, then the Linux window.

Not in it: a metronome, tapping a tempo, stretching time, effects, groups.

## What the trial is, and is not

`nix run .`, then `http://127.0.0.1:8788/circles/`.

It keeps nothing: the circles are gone when the page is closed. "For the trial", at the bottom, begins with 2, 5, 12 or 30 circles that a made band has recorded, or with almost no room left. The band does not play after that.

The sound tells the page ten times a second where it is, so the words can be a tenth of a second behind; the hands and the edges are drawn from the audio clock.

A press with a finger on a button of the line that came to stand there less than half a second ago does nothing: the library takes it as meant for what stood there before. Keys always count.

It leaves out moving a layer by ear, which is as today.

## What others do

I read the chapters of [Loopy Pro's manual](https://loopypro.com/manual/) on the first loop, the clock, recording what was just played, and gestures. I had them as summaries, for the pages are long. The same here: the first loop gives the length, and the others are whole turns. Different here: it has a gesture for each thing (two fingers add a layer, a turn of two fingers moves, a swipe clears), and here each thing is a button in the line. It rounds a free recording to the nearest bar by default, and here only a late press is cut. I did not find in it when a loop that is turned off falls silent, or what clearing the first loop does to the length of the others.

The line is from programs for a terminal that are all keys: they always say where you are and what you can do from there.
