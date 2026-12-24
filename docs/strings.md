# Strings: an instrument that is computed

This note was written before the crate `crates/strings`, and is corrected in the pull request that builds each part. It says what the
instrument means, why it is a bank of modes, how it answers the questions of a machine that must be on time, and what was measured.
No sample and no synthesis library is in it.

## What it means

A string of length `L` that is fixed at both ends moves in modes. Mode `n` is one decaying rotation, and its state is a pair: `v`, its
velocity, and `s`, its displacement, both scaled so that `½(v² + s²)` is its energy in joules.

```text
instrument   : (list of (sample, event)) → (sample → two ears)
state        = one pair (v, s) for each mode of each string, all strings together
turn         : each pair turns by ωᵢ and shrinks by dᵢ ≤ 1, by itself
bridge       : s ← s − u (u · s)              every string moves the bridge, and the bridge moves every string
contact      : v ← v + a J                    a hammer or a bow gives the impulse J at one place of one key's strings
tick         = contact ∘ bridge ∘ turn
ears         = the soundboard's own modes, driven by the bridge's force u · s
```

A string without its hammer is linear, so it is the sum of its modes. A sum of linear systems is one, so all strings are **one bank of modes**.
A key is a view on a part of it: the modes of its one, two or three strings. `turn` and `bridge` know no keys. `u` and `a` are vectors over all modes.
Everything that couples is a vector used twice, once to read and once to push. That is why energy can be accounted for.

**The physics, and where each number comes from.**

| What is heard | What does it | Source |
|---|---|---|
| Stretched partials | `ωₙ² = (n ω₀)² (r² + B n²)`; `r²` is the tension that a bend changes | Fletcher 1964; `B` from Bensa and others 2003, Table I and Fig. 12 |
| Loss inside a string | `σₙ = b₁ + b₂ (nπ/L)²` | Bensa and others 2003, Table I and eq. 37 |
| The hammer | a mass and a felt with `F = K δᵖ`, and a loss in the felt | Chaigne and Askenfelt 1994, as given in Bank and others 2003, Table 1; the loss after Stulov |
| Two decays | **nothing of its own**: strings that share a bridge | Weinreich 1977 |
| The others answer | **nothing of its own**: the same bridge | |
| The damper | a resistance at one place of the string | |
| The body | about 160 modes, two sums | Ege, Boutillon and Rébillat 2013 for density and loss; Bank and others 2010 for the form |

The bridge is one constant, its resistance `1/Y`. A string with wave impedance `Z₀` loses `2 f₀ Z₀ Y` of its amplitude each second into it, for each
partial alike. Bensa and others measured on a real piano that `b₁` grows as `4.4·10⁻³ f₀`. That is this law, so the constant follows from their
measurement. Three strings in step lose three times that, and strings that have drifted out of step lose nearly nothing: this is the
fast decay and the slow one (Weinreich). We do not write two decays; we measure whether they come out.

A key with one string has its two directions of movement in the same way: a second "string" that the hammer hardly touches and that the bridge hardly feels.

**Left out, and said:** longitudinal movement and its phantom partials (Bank and others 2010, section V; they hear it at fortissimo in the bass),
the knock of the key on its bed, and the shank of the hammer.

## Modes or a waveguide

Both were built as a trial outside this repository, on the machine of the tables below: 232 strings with a bridge that they share.

| One block of 128 samples, µs | x86-64 as Rust builds it (SSE2) | with AVX2 | WebAssembly | WebAssembly with `simd128` |
|---|---|---|---|---|
| 8,192 modes | 508 | 354 | 2,311 | 487 |
| 16,384 modes | 985 | 664 | 6,902 | 947 |
| 232 waveguides, 8 allpasses in the bass and 2 in the treble | 162 | | 461 | 127 |

A mode costs 0.47 ns a sample, and half a block is 1,333 µs. So about 22,000 modes fit, and the instrument has about half of that.
**The bank of modes is chosen.** A waveguide would have given three to four times less work, and full bandwidth without counting partials. It would have cost:

- the stretched partials only as well as a chain of allpass filters follows them, designed anew for each step of a bend;
- a bend that changes the length of a delay line, which must be interpolated and then loses treble as it moves;
- a hammer or a bow at a place that slides between two samples of the line;
- an account of the energy for each of these filters. In modes it is one line.

**`simd128` is needed.** Without it the same bank takes 2.3 ms of a block of 2.67 ms. Each browser that has an `AudioWorklet` in use today has it. Relaxed SIMD is not used:
its results may differ between machines. Nor are AVX2 and a choice at run time: it would make a second path for a gain of a third, on the side that is not the narrow one.

## The seven points

**1. A product of many equal parts.** Yes: the columns are another representation of the same product. The meaning is one machine, a mode, whose input is the kick
of the bridge and whose output is its `s`. The bank is the array of them. The law is that they agree, bit for bit, at each tick and for any input:
`the_bank_is_the_product_of_its_modes`. The bank holds eight modes in a group: eight `v`, eight `s`, eight of each factor. It belongs in `clocked`; see
[`what-was-missing.md`](what-was-missing.md), 26.

**2. A note that is added** is energy that is put into a string that was always there. There are 88 keys and nothing is taken from a pool, so *all are taken* cannot happen.

- *A key that is struck while it rings*: the hammer meets a string that moves, and the contact computes what follows. Nothing is faded or restarted. A hammer that is still in
  contact starts again: a key has one hammer.
- *A channel is given to a new note while the old one sounds*: a string is held by a finger or by nobody. When the finger leaves, the string keeps its bend as it was and
  hears that finger no more. This is also what the MPE specification asks (2.2.6). The next note of the same channel holds another string.
- *Two fingers on one key*: the later one holds it. When the earlier one leaves, nothing happens.
- *One finger holds several keys*, as a keyboard with one channel does: all of them follow it.
- *The pedal*: a damper lies on a string when no finger holds it, as far as the pedal lets it. The pedal is a share from 0 to 1, so a half pedal is a light damper. When it goes down
  on strings that ring, they go on. The highest strings have no damper, as in a piano.

**3. The bridge.** The force `f = u · s` is summed while a tick turns the modes, and is applied at the start of the next one. Nothing between the two touches `s`. So the delay is the one that every
state has, and the tick is exactly `s ← s − u (u · s)`: the matrix `1 − u uᵀ`, whose eigenvalues are 1 and `1 − |u|²`. It makes nothing longer when `|u|² ≤ 2`. `|u|²` is
twice the sum of all bridge losses over the sample rate, and is about 0.1. `turn` shrinks. So **what no hand feeds never gains energy**, for any strings, awake or not.
Laws: `the_bridge_is_a_contraction` for the number, and `what_no_hand_feeds_never_gains_energy` for the samples.

The hammer needs the same care, because a hard felt over many modes makes the usual scheme explode. The impulse is found from the velocities before and after it, taken as one unknown.
Then the energy that the felt takes is exactly what hammer and string lose. Law: `a_strike_gives_no_more_than_the_hammer_had`. The bow is the one thing that feeds.
Its friction points towards the bow's own speed, so a string cannot be driven past it.

**4. A block may be cut anywhere.** There is one way to step, a tick, and `run` is the kit's own loop over it. Each string's slow changes (a bend, a damper, a place) run in pieces of 32 samples
that begin at the event and not at a block. So the law holds by construction, and `blocks_join` checks it on the hard performance.

**5. Rest.** Every 512 samples, each string at its own turn, a string is looked at. A mode below `10⁻²⁰` becomes zero. With the greatest loss that the types allow, no mode can fall
from there to a subnormal number before the next look. When all of a string is below what can be heard and it is damped, or the whole instrument is quiet, all of it becomes zero, and it is left out until a
hand feeds the instrument again. Taking a string away takes energy away, so point 3 holds.

**6. The same samples everywhere.** Only `+ − × ÷ √` are used, which IEEE 754 fixes and both targets keep. Sine, cosine, exponential and logarithm are short polynomials of ours in `math.rs`.
The order of each sum is written: eight lanes, then the eight. Rust does not join a product and a sum into one rounding by itself.

**7. The performance is a value.** The input is a list of `(sample, Event)`, `Event` is `Copy` and holds no address of anything. The samples are a function of it. So a layer could keep what was played: a layer's entry
in the log would name such a list beside its samples. Nothing here stands in the way, and it is not built.

## What the fingers do

The crate knows no MIDI. Its events say what happens to a string:

| Event | For the string |
|---|---|
| `Down { key, finger, hammer }` | The damper leaves it. The hammer flies with a speed in metres a second, or stays, when the key went down too slowly |
| `Up { key, finger, fall }` | The damper falls back, in the time that the finger takes |
| `Bend { finger, by }`, `BendAll` | The tension changes. The partials keep their stiffness, so they are less stretched when it rises |
| `Press { finger, depth }` | A bow of felt lies on the string and pulls. Deeper is heavier and faster |
| `Slide { finger, to }` | The place on the string where the bow rubs and the next hammer strikes |
| `Pedal` | All dampers that no finger holds up |

**What the Osmose sends.** Its [manual](https://expressive-e.s3.amazonaws.com/CLA-Osmose/Osmose_UserManual_EN.pdf) says, for the configuration "mpe" of the External MIDI mode (pages 52, 55 to 62):
the *first* part of a key's travel, its "pressure axis", sends the velocity and **channel pressure**; the *second* part, its "aftertouch", sends **controller 74**; a sideways movement sends pitch bend. Channel 1 is for all, and
channels 2 to 16 have a note each. The range of the bend is 48 semitones unless it is set otherwise, and the receiver must be told of another one. Both assignments can be changed on the instrument ("gestures tab").
It says nothing of release velocity, so an `Up` from it must work with the value that MIDI gives when there is none (64).

So "pressed deeper after the strike" is controller 74 there and channel pressure on most others, and channel pressure of an Osmose is at its greatest in each note that is held. A bow on channel pressure would never leave its strings.
That is for the MPE edge to decide, in the second pull request: the two assignments are one value there, and `Press` and `Slide` name the string's side of it.

From the [specification](https://midi.org/midi-polyphonic-expression-mpe) (M1-100-UM 1.1): the configuration message sets 48 semitones for a note's channel and 2 for the zone's (2.2.5). A note takes the last bend, pressure and
controller 74 that its channel had before it (2.2.6 to 2.2.8), so the instrument keeps them for each finger, also when it holds nothing. After the note's end only the zone's channel reaches it.

## What the person sees

Nothing yet: this pull request changes no page and no window. A person hears three files, which one command makes. What a tap or a key does, and each state of the permission that a browser
asks for, is designed in the note of the pull request that adds it.

*Behaviour:* one instrument and no settings. *Code:* one new crate that nothing depends on yet.

## Who would do what

- **Bank and Smith**: the physics above, and each number from a paper or from a law. One constant for the bridge in place of a decay table for each partial.
- **Elliott**: the meaning first; the two decays and the answer of the other strings are consequences of it, not features.
- **Kmett**: the bank and the array of modes are one product, with the law between them.
- **Acton**: what one loop touches lies together, 128 bytes for eight modes; what is needed when a string bends lies elsewhere.
- **King and the Rust maintainers**: a `Key`, a `Speed`, a `Bend` can only be made valid; the machine has no error to answer.
- **Guillaume and the pianist**: a key that is pressed slowly makes no sound and still opens its string, and the softest notes are measured as carefully as the loud ones.

**Order of the work:** this note; the bank with its law; the strings, the hammer and the bridge; the body; the files to listen to; the measurements; the list of what the kit lacks.

## Five questions for each new concept

**The bank.** *Meaning:* the array of modes. *Already there:* `[M; N]` and `Pool<M, N>` mean it, one part at a time. *Law:* the two agree. *By construction:* a key's modes are a range that is made once. *What goes:* a voice, and the stealing of voices.

**A contact.** *Meaning:* an impulse at a place, which is a function of the speed of the string there. *Already there:* no. *Law:* energy. *By construction:* the string is read and pushed with one vector. *What goes:* a second, delayed copy of the string for the hammer, and a tuned limit on hard strikes.

**The bridge.** *Meaning:* `1 − u uᵀ`. *Already there:* it is one more state's delay. *Law:* a contraction. *By construction:* `u` is computed from the losses. *What goes:* two decays for each partial, a matrix of sympathetic gains, and a second bank for the pedal (Bank and others 2010, section VI).

**The holder of a string.** *Meaning:* whose hand, if any, a string hears. *Already there:* no. *Law:* a finger that has left changes nothing. *By construction:* `Free` or `By(finger)`. *What goes:* notes with a life of their own.
