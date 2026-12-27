# How the sound is wired

The looper's sound is one machine that steps many parts. Which part feeds which, on which clock and how many samples late, stood only in the code of `Sound::step`.
This note says what a wiring means, which joining pieces are enough to write the sound's root with, and what was tried. It was written before the code. What came
out of it is in the last sections.

## What a wiring means

**For the machine that runs.** A machine on a clock is a causal function from streams to streams. Its output at sample `n` depends on its inputs at the samples
`0..=n` and on nothing later:

```text
⟦m⟧ : (ℕ → I) → (ℕ → O)        ⟦m⟧ x n  is a function of  x 0, …, x n
```

A wiring is a set of equations between such streams, one for each part. In the sound's root they are these, where each name on the left is a stream:

```text
microphone = what the driver gave, or silence
strings    = the instrument, limited, both ears together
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

They are equal where each wire carries one number. A wire that carries several (an array, a record) is one wire in the description: who hears a part of it is taken to
hear all of it. There the described delay is never too long, and it can be too short.

## Which pieces are enough

An arrow in the sense of Hughes and Paterson needs four things: a small part, one part after another, a wire that passes beside a part, and a pure function on a wire.
Feedback is a fifth, and it needs a delay to be well defined.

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

**The questions before a concept.** *Meaning:* above. *Already there:* the equations were in `step`, and the code lost them. *Law:* the delay that is described is the delay that is measured. *By construction:* a loop without a delay, an input that is
forgotten and a wire that is used and not named do not compile. *What goes:* the hand-written step of the root. *Language:* yes, this one: its terms are the declarations, and it has two interpreters.

**What the person sees.** Nothing changes: no state, no word, no sound.

**Two simplicities.** Behaviour is as before. The code of the root gets shorter to read, and the library gets longer.

**Order of the work.** This note; the root, with the output recorded before and compared; the description of each piece; the law; the picture, read.
