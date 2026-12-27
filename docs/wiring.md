# How the sound is wired

The looper's sound is one machine that steps many parts. Which part feeds which, on which clock and how many samples late, stood only in the code of `Sound::step`.
This note says what a wiring means, which joining pieces are enough to write the sound's root with, and what was tried. The first sections were written before the code, and the last ones after
it. **It stays: the root is read at a glance, the description showed a fault that nobody knew, and nine wrong wirings that were tried do not compile.**

## What a wiring means

**For the machine that runs.** A machine on a clock is a causal function from streams to streams. Its output at sample `n` depends on its inputs at the samples
`0..=n` and on nothing later:

```text
⟦m⟧ : (ℕ → I) → (ℕ → O)        ⟦m⟧ x n  is a function of  x 0, …, x n
```

A wiring is a set of equations between such streams, one for each part. In the sound's root they are these, where each name on the left is a stream:

```text
microphone = what the driver gave, or silence
chosen     = what the person plays, by the last order that said it
strings    = the instrument (chosen), limited, both ears together
looped     = ⟦loop⟧ (orders, microphone, strings)
leak       = ⟦leak⟧ (looped, microphone)
clicks     = ⟦clicks⟧ (orders, microphone)
out        = looped + strings + clicks
```

No name is used above its own line. So the equations have exactly one solution, and one pass from the top to the bottom computes it at each sample.

**For the description.** It is the same equations with each part's inside forgotten: the parts by name, in order, which wires each input of a part hears, which clock they
are on, and for each input of a small part how many samples pass before it can be heard in the part's output.

**How the two agree.** For an input `i` and the output, let `d(i)` be the smallest `k` for which a change of the input at some sample `n` can change the output at `n + k`,
and *never* where there is none. The description gives this number too, by arithmetic: along a path delays add, and where paths meet the smallest counts. *Never* is the
zero of that arithmetic and 0 is its one. This is the semiring (min, +), and the delay of a wiring is a product of matrices over it. The law is that the two numbers are
equal: the one computed from the description, and the one measured by changing one sample and looking for the first that differs.

They are equal where each small part says truly how late it answers, each function depends on all that it names, and each wire carries one number. A wire that carries several (an array, a record) is one
wire in the description: who hears a part of it is taken to hear all of it. There, and where a function leaves out what it names, the described delay is never too long, and it can be too short.

## Which pieces are enough

An arrow in the sense of Hughes and Paterson needs four things: a small part, one part after another, a wire that passes beside a part, and a pure function on a wire.
Feedback is a fifth, and it needs a delay to be well defined.

The table is of `clocked` before this work. Prosopon #202 has what was missing.

| Piece | In `clocked` | In the root |
|---|---|---|
| A small part | `Machine` | each of the plain structs |
| One after another | `Pipe` | the strings and their limit; the microphone and its meter |
| Side by side, each with its own input | `#[derive(Part)]` with `every_tick`, `[M; N]` | |
| One input to many, and the sum of what they give | `Together`, for equal parts | |
| One wire to parts that differ; a wire that passes beside a part; a sum of parts that differ | missing | microphone, strings and orders each go to several |
| A pure function on a wire | missing | two ears into one |
| A buffer's end as a source | the end is there and is no machine | the microphone's queue |
| What is due at a tick, as a slice, out of a queue | `Timed` has it for a list that is known before | the orders |
| Feedback | `Prev`, `DelayLine`, as a value inside a part | none |

**The missing ones are one.** `every_tick` is a struct whose fields each take their own part of the input. Let each field say instead what it hears: inputs of the struct, and
the fields above it. Then

- `Pipe` is two fields, of which the second hears the first;
- one wire to many is a name that several fields hear;
- a wire that passes beside a part is a name that is used further down;
- a sum is the function that makes the output;
- `every_tick` as it is today is the case in which field `f` hears input `f`.

This is a list of `let` with one rule, that a name stands above its use, and it is Paterson's notation for arrows as a derive:

```rust
#[derive(Part)]
#[part(clock = C, every_tick, input(orders: &'tick [Order]),
    out = |looped, strings, clicks| -> f32 { looped + strings + clicks })]
struct Parts<C: Clock> {
    ..
    #[part(from(looped, microphone))]
    leak: Leak<C>,
}
```

From one declaration it writes the step and the description. The parameters of a function are the names of what it hears. It is a function pointer and not a closure, so it
cannot reach a wire that it does not name, and the description cannot leave one out.

**Two pieces are missing beside it.** The reading end of a queue becomes a machine, a source. And the orders of one sample are a list, which no output may lend out, so a piece
stands around the machine that takes them: it takes what is due out of a queue and hands it on as a slice. `Played` does the same by hand today.

**Feedback is not built.** The root has none.

## Is what takes back a late decision a part of the wiring?

No. It is inside one part, the loop. A decision has its own sample, `at`, and arrives at `r`. After `r` the loop is the one that was told in time ([`late.md`](late.md)). To be that, it needs what
came in on its own inputs since `at`, and it keeps them. No other part takes part: the strings, the clicks and the meters go on.

It could also stand around a part: keep a copy of the state and the inputs since, go back, and run again. For the loop that copy would be two tapes of 2,880,000 samples. The tape
can subtract what it added, so it needs only the inputs. That is a property of the tape's samples and not of a wiring.

But the wiring has a condition for it. The loop writes again from the inputs *as they were*. That is right only if they would have been the same, had it been told in time. So **nothing that the
loop gives may come back to what the loop hears**. In the equations above it is so, because `looped` stands below `microphone` and `strings`. A root that recorded its own output would
break the late decisions, and no test of the wire alone would show why.

Which orders of decisions can arrive, and what the wiring must do with each:

| It arrives | What happens |
|---|---|
| before its sample | It waits, and holds back those behind it, until its sample |
| at its sample | It acts there |
| up to `PAST` after it | The loop takes back and writes again; the wire `looped` fades from the sample of arrival on |
| later | The same, and the samples that are gone are counted |
| with another at one sample, or several late ones at once | All act at that sample, in the order in which they were told |

So all that are due at a sample have to reach the loop at that sample. That is why the wire of the orders carries a list.

## The types

- `Machine::wiring(&self) -> Wiring`, a method with a body: a small part is a box with the name of its type and its clock, and its author writes nothing. A joining piece gives its parts and who hears whom.
- `Wiring` is a tree of plain data. `Wiring::delay(from)` is the arithmetic above.
- `Delay` is `After(n)` or `Never`, in that order, so `min` is the choice between paths.
- A part that does not answer at once says so for each of its inputs. The loop answers what it hears after one turn less the device's lateness, while it records, and never while it does not. So the delay is a reading of the state.

**Who asks what.** Elliott: the equations first, and the step as their solution. Kmett: one term and two interpreters, and the law between them. King and Le: a name that is not above cannot be written, a part that hears
nothing says `from()`, a wire that is not named cannot be reached. Hudak: the sum of the three sounds is one line. Lamport: the table above. The Rust maintainers: a derive on a struct, no macro with a grammar of
its own for the body, and the step it writes is the one that a person would write.

**The questions before a concept.** *Meaning:* above. *Already there:* the equations were in `step`, and the code lost them. *Law:* the delay that is described is the delay that is measured. *By construction:* a loop without a delay, a sound or an input that is
forgotten and a wire that is used and not named do not compile. Two wires of one type can still change places. *What goes:* the hand-written step of the root. *Language:* yes, this one: its terms are the declarations, and it has two interpreters.

**What the person sees.** Nothing changes: no state, no word, no sound.

**Two simplicities.** Behaviour is as before. The code of the root gets shorter to read, and the library gets longer.

## What the sound says of itself

This is what `cargo run -p flooper --example wiring` prints while a layer is recorded over a loop of 10,000 samples, on a device that is 1,850 samples late. Before anything has run it is the
same, with `never` in the place of `after 8150`.

```text
Arrivals<Stepped, Order, 64, Parts<Stepped>> on Stepped
  queue: Read<Stepped, Queue<Order, 64>>
  machine <- queue
    delivered
      first: Read<Stepped, Queue<f32, 2048>>
      second: Delivered<Stepped> <- first
      -> second
    chosen: Chosen<Stepped> <- orders
    ears <- chosen
      first: Played<Stepped>
      second: Loud<Stepped> <- first
      -> second
    microphone: Meter<Stepped> <- delivered
    strings: Meter<Stepped> <- ears
    looped: Looped<Stepped> <- orders, microphone (after 8150), strings (never)
    leak: Leak<Stepped> <- looped, microphone
    clicks: Clicks<Stepped> <- orders, microphone (never)
    -> (looped, strings, clicks)
  -> machine
```

![The parts of the sound, and which hears which](wiring.svg)

`first` and `second` are the two stages of a `Pipe`, `(a, b)` is a function of the two, and `never` stands where a part says that what it hears does not get into what it gives. The leak gives nothing at all, and that is not marked.

**What it shows that we did not know.**

- **The leak does not hear the strings.** `design.md` said that it compares the microphone with "the output". That was true before the strings were there. It hears `looped` alone, and the loudspeaker gives `looped + strings + clicks`.
  I tried it with a microphone that hears the loudspeaker at 0.9, 2,408 samples late, for eight seconds. The program is in a comment of the pull request.

  | What sounds | Level that comes back | What the leak says |
  |---|---|---|
  | A quiet loop | 0.013 | The microphone hears the loop |
  | The strings, while the microphone is recorded | 0.164 | Nothing |
  | The quiet loop and the strings | 0.235 | Nothing |
  | A loop as loud as the strings, and the strings | 0.248 | The microphone hears the loop |

  So a leak that is twelve times as loud is not told of, and strings over a quiet loop hide the one that would be. The layer then holds the strings that the person played over it. The repair is to put `leak` below `clicks` in the root and
  to let it hear the sum: `from(|looped, strings, clicks| looped + strings + clicks, microphone)`. With it the leak tells of all four. It is not made here, because this change keeps the sound and its reading as they are, and the words of the warning belong to the pull requests 13 and 18.
- **The keyboards are missing in it.** `Played` hears what is chosen and no key, and yet it plays: the queue of the keyboards is inside it. It is the one input of the sound that the root does not show. It takes what is due out of its queue by hand, as `Arrivals` does, but it also stops when
  its room for events is full. So it cannot take `Arrivals` as that is.

**What it shows that we knew, and had not written down.** From any wire of the root to the output, no part but the loop adds a sample of delay. The microphone reaches the output only by the tape. While a layer is recorded a sample of it comes back after a turn *less* the
device's lateness, and not after a turn. From rest to a layer one number of the whole description changes. Nothing comes back from the loop to what the loop hears, so what it takes back for a late decision is right.

## What was measured

- **The sound is the same.** I recorded what the old root puts out and compared it bit for bit with the new one: the scene of `examples/stepped.rs`, and 200 random schedules with 51,948,659 samples in all. They have 551 decisions that come early, 1,458
  that come late (up to 100,000 samples, so more than `PAST`), 179 at the sample of the one before, 1,177 orders for the clicks, keyboards, blocks of 1 to 999 samples, and samples that the device left out. The reading after each block, the phase and the whole tape at the end
  are the same too. So are nine runs in which a recording fills the tape, its end told of before that or after, and three in which a looper is opened on the loop of another. The programs are in a comment of the pull request. With the library as it landed I ran the scene and the 200 schedules again, and they are the same.
- **The cost is the same.** The example that exists, `crates/flooper-linux/examples/measure.rs`, paces its blocks as a card does. Twelve runs of nine seconds each, in the order old, new, new, old, gave 80.5 ns a sample before (standard deviation 2.7) and 82.7 after
  (6.2). It cannot tell them apart. The same blocks without the pauses are steadier. Over five pairs of runs the median was 40.4 to 41.3 ns a sample before and 39.9 to 40.5 after, and over three more with another compiler 39.4 to 40.1 and 39.4 to 40.0. With the library as it landed, five more pairs gave 40.4 to 41.1 and 40.0 to 41.4. No block allocates.
  The first form was 1.5 to 3 ns slower: the two meters no longer stood beside each other, and the code of a decision had come into the code of each sample. The order of the fields and `#[cold]` took that back.
- **The law.** `laws::delay_is_as_described` stands in Prosopon, in `crates/clocked-derive/tests/wiring.rs`. It draws delays of 0 to 8 samples, and parts that give nothing of what they hear, for the derive, `Pipe`, arrays, `Pool` and `Together`, and takes one case each of `Keyed` and of the derive's other forms.
  The shapes there are fixed. For 2,000 random shapes of `Pipe`, the derive and arrays I ran it by hand, also on the library as it landed. In this repository
  `the_wiring_of_the_sound_says_how_late_each_wire_is_heard` changes one sample of the microphone after random presses, up to a full tape of 2,880,000 samples, and `the_loop_says_how_late_it_gives_what_it_hears` does it for the loop alone. Both fail
  when the loop says one sample too many.
- **What does not compile.** Nine: a part that hears one below it, or itself; a part that does not say what it hears, or says it twice; a sound that nobody hears, or an input; a function that uses a wire it does not name, or reaches into the struct; and a part that
  is given another type than it takes. I tried each on the library as it landed. What does compile: two wires of one type that have changed places, and a part that hears the wrong one, as the leak does.

## What was given up

- **The derive writes no reading and no reset for a struct whose parts hear each other.** `Sound::reading` names the parts by hand. Of the parts only the meters have a `Reset`, and nothing resets the sound.
- **The pieces of the library say their wiring by hand**, each beside its step: `Pipe`, `Together`, arrays, `Pool`, `Keyed` and `Arrivals`. Only the derive writes both from one text. The law is what holds the two together.
- **No feedback between parts.** It stays inside a part, as the force of the bridge does in the strings.
- **The delay of an array or a record may be described too short**, as said above. No wire of the root is concerned but `ears`, whose two numbers go one way.
- **The loop's delay leaves out both ends of a recording**, where a late microphone is still to come in. The law waits until they are over.
- **At most 64 orders act at one sample.** Before, the audio thread took orders for as long as the other side put new ones into the queue. The queue holds 64, so the two are the same unless a 65th is put in while the 64 are taken.
- **The library is longer**, by a derive that has a second form and a module that describes.
