# Strings: an instrument that is computed

This note was written before the crate `crates/strings`, and was corrected when the crate was built: "Where the crate departed" says how. It says what the
instrument means, why it is a bank of modes, how it answers the questions of a circuit that must be on time, and what was measured.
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
tick         = contact ∘ turn ∘ bridge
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
| The hammer | a mass and a felt with `F = K δᵖ`, and a small loss in the felt that grows with its speed | `K` and `p`: Chaigne and Askenfelt 1994, as given in Bank and others 2003, Table 1, and in [Euphonics 12.2.1](https://euphonics.org/12-2-1-parameter-values-for-piano-simulations/). The mass: [Conklin](https://www.speech.kth.se/music/5_lectures/conklin/thehammers.html), 11 g in the bass to 3.5 g. The loss is chosen |
| Lengths, tensions, where the hammer strikes, one to three strings | constants of the maker | lengths: Bensa; the rest: Euphonics 12.2.1 |
| Two decays | **nothing of its own**: strings that share a bridge | Weinreich 1977 |
| The others answer | **nothing of its own**: the same bridge | |
| The damper | a loss of about a tenth of the wave at each turn: nearly two tenths for a partial that moves most under the felt, and a fiftieth for one that does not move there | chosen, and measured below |
| The body | 169 modes, four numbers for what each ear takes of them | Ege, Boutillon and Rébillat 2013 for density and loss; Bank and others 2010 for the form |

The bridge is one constant, its resistance `1/Y`. A string with wave impedance `Z₀` loses `2 f₀ Z₀ Y` of its amplitude each second into it, for each
partial alike. Bensa and others measured on a real piano that `b₁` grows as `4.4·10⁻³ f₀`. That is this law, so the constant follows from their
measurement. Three strings in step lose three times that, and strings that have drifted out of step lose nearly nothing: this is the
fast decay and the slow one (Weinreich). No decay is written; they come out, and are measured below. How much is left for the slow one depends on
how unlike the strings of a key are. We put them about a cent apart, and let the hammer give one of them more than another.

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

A mode costs 0.47 ns a sample in the trial, and half a block is 1,333 µs. So about 22,000 modes fit, and the instrument has 9,505.
**The bank of modes is chosen.** A waveguide would have given three to four times less work, and full bandwidth without counting partials. It would have cost:

- the stretched partials only as well as a chain of allpass filters follows them, designed anew for each step of a bend;
- a bend that changes the length of a delay line, which must be interpolated and then loses treble as it moves;
- a hammer or a bow at a place that slides between two samples of the line;
- an account of the energy for each of these filters. In modes it is one line.

**`simd128` is needed.** Without it the hard performance takes 3.0 ms in the median block of 2.67 ms, and with it 0.8 ms (Node 22, the same engine as Chromium's). Chrome 91, Firefox 89 and Safari 16.4 were the first that have it.
The seven functions with a hot loop ask for it by an attribute (`target_feature`). A flag for the whole build would have been a tenth faster, but each program that uses the crate would need the flag, and one that forgets it would be
four times slower without a word. Relaxed SIMD is not used:
its results may differ between machines. Nor are AVX2 and a choice at run time: it would make a second path for a gain of a third, on the side that is not the narrow one.

## The seven points

**1. A product of many equal parts.** Yes: the columns are another representation of the same product. The meaning is one circuit, a mode, whose input is the kick
of the bridge and whose output is its `s`. The bank is the array of them. `Mode` is written once, over a scalar: at `f32` it is one mode, and at `clocked::Lanes` it is a group of eight, with eight `v`, eight `s` and eight of each factor.
`clocked::Together` steps the groups of a string with one kick and adds what they put out. That this is the array of modes, bit for bit, at each tick and for any finite input,
is a law of `clocked`: `columns_are_the_product_of_their_machines`.

**2. A note that is added** is energy that is put into a string that was always there. There are 88 keys and nothing is taken from a pool, so *all are taken* cannot happen.

- *A key that is struck while it rings*: the hammer meets a string that moves, and the contact computes what follows. Nothing is faded or restarted. A hammer that is still in
  contact starts again: a key has one hammer.
- *A channel is given to a new note while the old one sounds*: a string is held by a finger or by nobody. When the finger leaves, the string keeps its bend as it was and
  hears that finger no more. This is also what the MPE specification asks (2.2.6). The next note of the same channel holds another string.
- *Several fingers on one key*: the string hears the one that came last. When that one leaves, it hears another that still holds the key, and the damper falls when the last of them leaves. Each finger speaks to the string from the moment that the string hears it, with the
  bend that its hand has then.
- *One finger holds several keys*, as a keyboard with one channel does: all of them follow it.
- *The pedal*: a damper lies on a string when no finger holds it, as far as the pedal lets it. The pedal is a share from 0 to 1, so a half pedal is a light damper. A damper rises at once, before the hammer lands, and falls in 10 ms. When it goes down
  on strings that ring, they go on. The highest strings have no damper, as in a piano.

**3. The bridge.** The force `f = u · s` is summed while a tick turns the modes, and is applied at the start of the next one. Nothing between the two touches `s`. So the delay is the one that every
state has, and the tick is exactly `s ← s − u (u · s)`: the matrix `1 − u uᵀ`, whose eigenvalues are 1 and `1 − |u|²`. It makes nothing longer when `|u|² ≤ 2`. `|u|²` is
twice the sum of all bridge losses over the sample rate, and is 0.105. `turn` shrinks. So **what no hand feeds never gains energy**, for any strings, awake or not.
Laws: `the_bridge_is_a_contraction` for the number, and `what_no_hand_feeds_never_gains_energy` for the samples.

The hammer needs the same care, because a hard felt over many modes makes the usual scheme explode. The impulse is found from the velocities before and after it, taken as one unknown.
Then the energy that the felt takes is exactly what hammer and string lose. Law: `a_strike_gives_no_more_than_the_hammer_had`. The bow is the one thing that feeds.
Its friction points towards the bow's own speed, so a string cannot be driven past it.

**4. A block may be cut anywhere.** There is one way to step, a tick. `run` is the kit's own loop over it, and `Player`, which plays a list of events, calls it through `Runner::run_timed`. Each string's slow changes (a bend, a damper, a place) run in pieces of 32 samples
that begin at the event and not at a block. So the law holds by construction, and `blocks_join` checks it on pages of events of all kinds.

**5. Rest.** Every 512 samples, each key at its own turn, the strings of a key are looked at. A number below `10⁻¹⁸` becomes zero. With the greatest loss that the types allow, no mode can fall
from there to a subnormal number before the next look. When all of a string is below what can be heard and it is damped, or the whole instrument is quiet, all of it becomes zero, and it is left out until a
hand feeds it or something else sounds that it can answer. Events for fingers that hold nothing wake nothing. Taking a string away takes energy away, so point 3 holds. A block at rest takes 0.3 µs. Numbers that are
subnormal would take 121 to 146 ns for a mode and a sample in place of 0.4 to 0.7: a fiftieth of the bank would fill the block.

**6. The same samples everywhere.** Only `+ − × ÷ √` are used, which IEEE 754 fixes and both targets keep. Sine, cosine, exponential and logarithm are short polynomials of ours in `math.rs`.
The order of each sum is written: eight lanes, then the eight. Rust does not join a product and a sum into one rounding by itself.
The scene `strings` compares all 1,536,000 samples of the hard performance in Chromium with those of this machine, and CI plays it.

**7. The performance is a value.** The input is a list of `(sample, Event)`, `Event` is `Copy` and holds no address of anything. The samples are a function of it. So a layer could keep what was played: a layer's entry
in the log would name such a list beside its samples. Nothing here stands in the way, and it is not built.

## What the fingers do

The crate reads no MIDI; [`keyboards.md`](keyboards.md) says how a keyboard reaches it. Its events say what happens to a string:

| Event | For the string |
|---|---|
| `Down { key, finger, hammer }` | The damper leaves it. The hammer flies with a speed in metres a second, or stays, when the key went down too slowly |
| `Up { key, finger, slowness }` | When no other finger holds the key, the damper falls back in 10 ms, or in up to 110 ms when the finger leaves slowly |
| `LetGo(finger)` | The finger leaves all keys that it holds, at once |
| `Bend { finger, by }`, `BendAll` | The tension changes. The partials keep their stiffness, so they are less stretched when it rises |
| `Press { finger, depth }` | A bow of felt lies on the string and pulls. Deeper is heavier and faster |
| `Slide { finger, to }` | The place on the string where the bow rubs and the next hammer strikes: from the end, over the hammer's own place, which differs from string to string, to the middle |
| `Pedal` | All dampers that no finger holds up |

**What the Osmose sends.** Its [manual](https://expressive-e.s3.amazonaws.com/CLA-Osmose/Osmose_UserManual_EN.pdf) says, for the configuration "mpe" of the External MIDI mode (pages 52, 55 to 62):
the *first* part of a key's travel, its "pressure axis", sends the velocity and **channel pressure**; the *second* part, its "aftertouch", sends **controller 74**; a sideways movement sends pitch bend. Channel 1 is for all, and
channels 2 to 16 have a note each. The range of the bend is 48 semitones unless it is set otherwise, and the receiver must be told of another one. Both assignments can be changed on the instrument ("gestures tab").
It says nothing of release velocity, so an `Up` from it must work with the value that MIDI gives when there is none (64).

So "pressed deeper after the strike" is controller 74 there and channel pressure on most others, and channel pressure of an Osmose is at its greatest in each note that is held. A bow on channel pressure would never leave its strings.
So the edge reads which of the two a keyboard means: see [`keyboards.md`](keyboards.md).

From the [specification](https://midi.org/midi-polyphonic-expression-mpe) (M1-100-UM 1.1): the configuration message sets 48 semitones for a note's channel and 2 for the zone's (2.2.5). A note takes the last bend, pressure and
controller 74 that its channel had before it (2.2.6 to 2.2.8), so the instrument keeps them for each finger, also when it holds nothing. After the note's end only the zone's channel reaches it.

## What was measured

The machine is a virtual one with four cores that it shares with others, so single blocks are late for reasons that are not ours. The hard performance (`strings::hard`: the pedal, the low octaves, wide chords, repeated notes,
fifteen fingers that bend, press and slide a hundred times a second, and all dampers at once) is 6,000 blocks of 128 samples, and each has 2,667 µs. It runs 9,505 modes at once: all of them.

| µs for a block | median | 99.9th | worst |
|---|---|---|---|
| x86-64, six runs | 462 to 981 | 954 to 1780 | 1225 to 2478 |
| x86-64, each block at its best of three runs, twice | 461 and 614 | 747 and 1440 | 1225 and 1590 |
| Chromium, the first run, while it still compiles | 800 | 1800 | 4400 |
| Chromium, three runs after it | 800, 700, 1200 | 1800, 2300, 2900 | 2300, 3200, 4100 |
| Chromium, each block at its best of those three | 700 | 1400 | 2100 |

`cargo run --release -p strings --example measure` and `nix develop --command scripts/scene.sh strings` print them. The page's clock has steps of 100 µs. How fast the machine is changed by a factor of two within an hour, so the ranges say as much
about it as about us. At its best of three runs, each block fits, natively and in Chromium. In single runs none was late natively, and in Chromium two of the three after the first had a late block. The worst block is the one in which all dampers fall:
every factor of every string moves. A program that plays the strings must have a buffer for a late block. The strings were timed on the page's thread; [`instrument.md`](instrument.md) says how they do in the looper, on the audio thread.

- **How many modes fit in half a block**, with the bridge and the body: 28,500 natively when the machine is fast and 15,900 when it is slow, at 0.37 and 0.65 ns for a mode and a sample; 14,400 in Chromium.
- **Through `Pool` as it stands**: 2.1 ns for a mode and a sample natively, and 2.8 ns in Chromium. So the 9,505 modes would take 2.6 ms of a block natively, and 3.4 ms in Chromium, with no string, bridge or body around them yet. The array `[Mode; N]` is hardly better, at 1.7 to 2.0 ns.
- **On the way to silence**, a loud chord and then no hand: with less than 1,000 modes left the worst block takes 168 µs, with less than 4,000 it takes 333 µs, and no sample is subnormal.

**The inner loop**, as Rust 1.98 compiles `Bank::turn` for x86-64 (the first four lanes of eight; the other four are between these lines):

```asm
movups 0x60(%rdi),%xmm3        ; s
subps  %xmm0,%xmm3             ; s − kick
movups 0x40(%rdi),%xmm7        ; v
movups (%rdi),%xmm6            ; cos
movups 0x20(%rdi),%xmm9        ; sin
movaps %xmm6,%xmm5
mulps  %xmm3,%xmm5             ; s cos
mulps  %xmm9,%xmm3             ; s sin
mulps  %xmm7,%xmm9             ; v sin
addps  %xmm9,%xmm5             ; the new s
mulps  %xmm7,%xmm6             ; v cos
subps  %xmm3,%xmm6             ; the new v
movups %xmm6,0x40(%rdi)
movups %xmm5,0x60(%rdi)
addps  %xmm5,%xmm1             ; the sum
sub    $0xffffffffffffff80,%rdi
cmp    %rsi,%rdi
jne    1b                      ; the only branch: the next 128 bytes
```

No bound is checked, nothing is loaded twice, and all sixteen numbers of a group are written once.

## Does it sound right

`cargo run --release -p strings --example sound docs/strings` measures the samples that come out, prints what follows and draws the charts.

![Partials](strings/partials.svg)

**Stiffness.** Each partial is looked for where the two before it point, not where the formula says. The last one of C2, C4 and C7 is 109.7, 255.4 and 102.8 cents above a whole multiple. Bensa's strings give 110.0, 255.4 and 104.9.

![Decays](strings/decays.svg)

**Two decays.** Both follow Martin's piano within a factor of two up to 700 Hz. Above it the first one is two to three times as fast as in Martin's piano (0.6 s at C7), and near what Bensa's loss for C7 alone gives (0.75 s).
The slow decay of the lowest keys, which have one string, hardly shows: 40 dB down it has the slope of the first.

![Brightness](strings/brightness.svg)

**Brightness.** From 0.5 to 5 m/s, partials 15 to 23 of C4 gain about 40 dB against the first one. The hammer strikes at an eighth of the string, so partials 8, 16 and 24 are missing. The time that a loud hammer stays on the string is within 20 percent of Askenfelt and Jansson's
([figure 7](https://www.speech.kth.se/music/5_lectures/askenflt/stricont.html)) from C2 to C7: 3.2, 2.6, 1.8, 1.2, 0.8 and 0.5 ms against 2.8, 2.5, 2.0, 1.2, 0.8 and 0.5. A test holds it there. Our felt changes less than theirs from loud to soft in the middle: C4 stays 2.3 ms at 0.5 m/s, and theirs 2.8 ms.

![Levels](strings/levels.svg)

**Neighbour keys** differ by 1.0 dB in the mean and by 4.5 dB at most, where one partial meets a mode of the board and the next key's does not. Above C7 a note at 2 m/s is up to 20 dB softer than in the middle.

**Dampers.** After the finger leaves, the sound is 40 dB down in 1.08 s for C1, 0.54 s for C2, 0.34 s for C3, 0.20 s for C4, 0.32 s for C5 and 0.16 s for C6.
C5 is longer than C4, probably since the highest strings have no damper and answer it.

**A string that nobody struck.** C3 is held, C4 is struck and left. Half a second later the even partials of C3, which C4 has too, are at −54 to −74 dB of full scale, and the odd ones at −104 to −116 dB. When C3 is not held, all are below −180 dB.

**Clicks and aliasing.** Above 10 kHz A3 has no partial. There, a bend of two semitones adds 1 dB in forty steps and 6 dB at once, at −162 dB of full scale; a damper adds nothing. The bow is rough by nature, and stays at −106 dB. A partial that a bend takes towards half the sample rate fades out before it: of
C6 bent up by two octaves, all that is below its first partial is 91 dB under it.

## Where the crate departed

- No partial above 10 kHz is kept, but each key has three at least: the third of the highest keys is at 14 kHz. The board has modes up to 13 kHz. What is lost is more than 50 dB down in a loud C4.
- The board's modes are heard alike by both ears for the most part, and each ear adds a little that is its own, a quarter of a turn away. Signs by chance, as first planned, made some neighbour keys differ by 9 dB.
- The ears hear the board's modes in the middle of each sample's push. Without that, and with a gain that forgot the rate, a note at 192 kHz was 4 dB softer than at 48 kHz. Now a test holds the two alike.
- A string's factors, its slopes and the shape under the finger lie in columns of their own. With one record for all of them, the block in which the dampers fall took about a quarter longer.

## How loud

What comes out of the strings is a pressure, in a unit such that the hard performance, fifteen fingers that strike, bend and bow with the pedal down, reaches 0.81. A soft chord reaches 0.034, 27 dB less, and the loudest single note of the first file, struck at 5 m/s, 0.13. That distance is the instrument's, and the crate keeps it.

The volume belongs to the place where the instrument meets the loudspeaker, and so does what happens above full: `flooper::loud`, a circuit of its own. **The page and the window start with a factor of 4**, 12 dB. The soft chord is then at 0.14 and the loudest single note at 0.52, so what one or two hands play mostly has room. The hard performance would reach 3.2.
Above full it turns both ears down together, at once and by as much as it takes, and comes back by 10 dB in a second. So nothing clips but the top of the first wave that is too loud. *Laws* (`cargo test -p flooper loud`): nothing that comes out is above 1, and what has room is multiplied and nothing else.
It does not look ahead: that would take away the last cut, and cost the player a delay on every note.

The example that writes the files, `cargo run --release -p flooper --example wav`, goes through it with the same factor. The factor is a guess until somebody has played: nobody has listened to it yet.

## The strings and hammers as one circuit

`strings::written::struck` is the strings and the hammers of some keys, or of all, written once in Prosopon's
[language for circuits](https://github.com/fulfilium/prosopon/blob/main/docs/circuit-language.md). A piano is the sum of what its keys pull at the bridge, and each key feels that sum one sample later. One key is a sum of one term, so it needs no definition of its own.
What differs between one key and 88 is who belongs to whom: the partials of a string, the strings of a key, the partials of a key. `Stringing` holds those three maps and makes them together from one list of keys. The page at `/string/` plays the A below middle C, with its three strings and all their partials. **The looper does not play this circuit:** its strings are the Rust that this note is about.

*Law* (`cargo test -p strings written`): compiled to WebAssembly, the circuit gives the samples of the Rust times 128, bit for bit, for a key with one string in two directions, one with two strings, one with three, and for all 88 keys together, with all keys open and with every third damper down. [The strings under the hands](#the-strings-under-the-hands), with dampers, bends and the place of the finger, have laws of their own. The test adds the pulls of the Rust's 88 keys in the order of the circuit's `sum`, eight at a time. The looper adds them key after key.
In a draft that alone set the two at most 8.5·10⁻⁸ apart, before the factor of 128, where the greatest sample was 0.055.
The Rust side of the comparison follows the rule of [which key sounds](#which-key-sounds), with the Rust's own parts: `Unison::step`, `Bank::trim` and `Bank::silence`. One case holds four keys, of which a damped one falls asleep while others ring, is woken by its own hammer, another by its damper going up and a third by another key's stroke. The test fails if one of these did not happen. In another a damper goes down just after the bridge pulled its key, which keeps its vibration until the next look.

**Silence** is an equation, `trim`: at a sample that is `due`, what lies between −10⁻¹⁸ and 10⁻¹⁸ is zero. `count` goes up with each sample, begins again at 0 after 512 of them (`bank::LOOK`), and stays 0 while no key sounds. A sample is due when the count is 0.
The looper's Rust looks as often, each key at its own turn; the circuit looks at all strings in one sample. The Rust side of the law calls `Bank::trim` by the circuit's rule. Both also ask only then whether a key still moves, which decides [when it falls asleep](#which-key-sounds). A second test strikes a key so softly that all it gives is near `10⁻¹⁸`, because in a louder sound a partial that small is lost in the sum, and only such a stroke shows at which sample it became zero. The test of rest strikes the highest key, whose strings fall asleep 0.6 s later and then give exactly zero.
In a draft, before the rule, the A had the bits of the Rust for 24 s after a stroke, and was then at most 1.9·10⁻¹⁴ from it.

What the page shows is what it plays. One value, the circuit, is read in five ways: its text; its diagram, which is `string_page::diagram::Diagram::of`; the module, from `Circuit::compile`, which is played for the ear;
the sound, which `web/string/player.ts` makes with that module on the audio thread; and the signals, which the same script makes on the page with a second module, of `Circuit::opened`.
The second module gives the same output, and after it each named value, also those inside the calls, so a person who opens `hammer`, `power` or `ln` sees each box that a stroke changes. Inside `power` and `ln` there is no value where the first input is not above zero. The picture of 10 ms has a gap there. A mark of the picture of 3 s stands for many samples, and shows those that have a value. With each stroke the audio thread sends the sample at which it began and what the circuit remembered just before, and the page plays the stroke again from there, as far as it has been heard.
So what is drawn has the bits of what was heard. The scene `web/e2e/string.test.ts` takes the samples from the audio thread's own output, and compares them with that one by one. A hard stroke reaches 0.53 there, so the factor of 128 leaves room.

A signal with a place for each partial is drawn as a picture with one row for each, string by string, the lowest partial at the foot. The A has 38 partials a string and 40 places, so the two upper rows of each string stay empty. Each fainter shade is half as strong as the one before. It draws how far a value is from zero, and not on which side. In the picture of 10 ms the lowest partials swing only a few times, so their rows are faint for a moment at each passage through zero.

### What it takes

| Sizes | |
|---|---|
| The module of one key, and the one for the pictures, which gives out every named value | 7,709 and 8,871 bytes |
| The module of all 88 keys: 236 strings, 10,344 places for partials | 31,679 bytes |
| What goes into 88 keys on the clock `Tuning`, and at each sample | 212,416 and 704 bytes |
| The same for one key | 2,480 and 8 bytes |

The numbers of the strings are written before the first sample, again when a hand changes which keys are open, at the first tick of each [piece of a key's way](#the-strings-under-the-hands), after the last, and when a silent key is put where its damper, bend and finger were asked to be. While they came with each sample, a block of 128 samples of all keys read 16.5 MB.

**How long all 88 keys take on the browser's audio thread.** Chromium's AudioWorklet, blocks of 128 samples, played by `web/string/player.ts`. `scripts/scene.sh keys` plays each state for ten seconds, the circuit and the looper's strings one after another; `ROUNDS=3` makes that three times, 11,250 blocks for each row. At 48 kHz there are 20.8 µs for a sample. "Over half" and "over all" count the blocks that took more than half, and more than all, of the time that they last. The slowest block is the slowest after the first second, in which V8 still compiles. The machine is a cloud machine with four cores, which others share; a worker keeps one of them busy, because the audio thread needs it as a clock.

`nix develop --command scripts/keys-node.sh ../before .` times the same states of the circuit in node, in each of the named checkouts in turns.

The circuit has its dampers, and no body, no bow and no second ear. The looper's strings beside it are the Rust that plays today, with all of them.

Each cell holds three runs, `first; second; third`. A number is the median µs a sample, the slowest block in µs a sample, the blocks over half and the blocks over all. *Before* is the circuit before its dampers moved. Runs of the circuit before and of the circuit now took turns, three times each, within 45 minutes. Each run also plays the looper's strings, and their column is from the runs of the circuit now. In the last row the circuit before lets no damper fall: it is the other states' circuit beside which the fall is new.

| | Circuit before | Circuit | Looper's strings |
|---|---|---|---|
| At rest | 1.1, 44, 5, 3; 1.3, 5, 0, 0; 1.2, 17, 1, 0 | 1.2, 8, 1, 1; 1.2, 22, 6, 2; 1.2, 8, 1, 1 | 0.0, 2, 0, 0; 0.0, 2, 0, 0; 0.0, 3, 0, 0 |
| Ten keys held, the others damped, the 19 without dampers open | 2.2, 10, 3, 1; 2.2, 16, 3, 0; 2.3, 46, 16, 4 | 2.4, 19, 6, 0; 2.4, 14, 1, 0; 2.4, 23, 7, 1 | 1.8, 67, 5, 1; 1.8, 13, 2, 0; 1.8, 10, 0, 0 |
| Ten keys held, all open (the sustain pedal) | 6.3, 24, 213, 3; 6.3, 33, 310, 7; 6.5, 34, 535, 12 | 6.6, 30, 674, 3; 6.5, 80, 170, 9; 6.5, 21, 172, 1 | 6.5, 15, 110, 0; 6.5, 35, 298, 8; 6.5, 44, 191, 8 |
| All struck once | 6.4, 42, 228, 2; 6.5, 27, 332, 6; 6.5, 34, 403, 14 | 6.8, 27, 916, 6; 6.5, 300, 135, 2; 6.5, 47, 221, 4 | 6.8, 48, 802, 13; 6.5, 27, 151, 8; 6.5, 26, 178, 7 |
| All struck ten times a second | 6.7, 31, 324, 2; 6.7, 28, 426, 3; 6.7, 31, 434, 7 | 7.0, 22, 980, 4; 6.7, 27, 243, 4; 6.8, 31, 410, 5 | 7.6, 36, 967, 6; 7.4, 26, 259, 3; 7.4, 31, 578, 14 |
| All struck once a second, and every damper falls at once | 6.4, 57, 236, 15; 6.5, 18, 357, 0; 6.5, 52, 317, 11 | 6.7, 44, 805, 52; 6.6, 46, 411, 23; 6.5, 29, 398, 20 | 7.0, 32, 705, 36; 6.8, 43, 344, 32; 6.9, 30, 360, 34 |

The browser left out no block of the circuit or of the looper's strings. Fixed sums, which are the same 1,050 multiplications and additions for each sample and need no memory, took 2.0 µs, with at most 4 late blocks in any run; the browser left out 24 to 32 blocks of theirs in each run, and I do not know why.

**What the dampers cost.** While nothing moves, the walk of a factor does not run: it is on `Tuning`, which ticks only while something moves or a number changes. The circuit also writes out `sounds`, a truth for each key at every sample, 352 bytes, which the circuit before did not. While one damper moves `Tuning` ticks at every sample, and the walk goes over all places, also those of keys whose dampers stand. At rest the medians of the two circuits are alike. With ten keys held and the others damped the circuit now took 2.4 µs a sample in all three runs, and the circuit before 2.2 to 2.3. I take that for the writing of `sounds`, and I did not try it.

*The fall of all dampers* is the Rust's worst block. Over the three runs the circuit was late 95 times and the Rust 102 times, more often in the first run and less often in the other two, with 1,614 and 1,409 blocks over half. The circuit before, which lets no damper fall, was late 26 times. The circuit's median was 0.2 to 0.4 µs below the Rust's. The circuit works out no cosine there: the Rust's `aim` does that, in a second module beside it, and the module's time is in the circuit's figure.

*Late blocks in the other states* do not tell the two circuits apart: summed over three runs the circuit was late 4, 1, 13, 12 and 13 times, and the circuit before 3, 5, 22, 22 and 12 times, in the order of the table. With all struck once and ten times a second it took more than half of its time in more blocks.

**What asking only when a look is due gained,** an earlier step ([which key sounds](#which-key-sounds)): with all keys open the median was 1.6 to 2.1 µs a sample less in three pairs of runs.

*One pass over the partials,* measured on the circuit that looked at every sample. The circuit once went over the partials twice. With one loop and all keys open the medians were the same and the late blocks 42 to 61% fewer in two runs. I do not know why.

**One play is not enough to measure.** One play of each state, one after another, once gave 14.5 µs for ten keys held and all open, in a trial where ten seconds in turns gave 9.7. These trials too were of the circuit that looked at every sample. I played single states for a minute each, six times, and took the median of every 5 s. Within one play, with the same samples, it moved between 9.5 and 10 µs and 14 to 15.5 µs, at different moments in different plays, with up to 409 of 1,875 blocks over half in the slow spells. So the slow figure belongs to the moment of the machine and not to the state. I do not know what the machine does then. In these plays the strings also fell asleep after about 55 s, and the time fell to 1.0 µs.

*The Linux program's kind of thread,* measured on the circuit before it had the rule, and not since: blocks of 256 samples, each begun when a sound card would ask for it, with real-time priority. The engine is wasmtime 52, with the machine code made beforehand. A minute for each row, 11,250 blocks; the looper's strings played a minute directly before the circuit and one directly after, and their counts are of both. The host for this trial is not in the repository.

| A minute each | Circuit: median / slowest | over half, late | Looper's strings: median before, after / slowest | over half, late |
|---|---|---|---|---|
| At rest | 9.3 / 21 | 116, 2 | 0.0, 0.0 / 0.1 | 0, 0 |
| Ten keys held | 9.4 / 215 | 2,140, 435 | 1.0, 0.9 / 9 | 0, 0 |
| All struck once | 14.7 / 229 | 6,978, 3,267 | 4.1, 4.2 / 22 | 187, 1 |
| All struck ten times a second | 9.6 / 211 | 305, 134 | 4.3, 4.4 / 14 | 4, 0 |
| *Fixed sums, before and after* | | | 3.1, 3.2 / 10 | 0, 0 |

- **The time a block takes depends on more than its work.** Trials on the circuit before the rule, ten seconds each and three times in turn, with all keys struck once, all with the same samples. Medians, and late blocks of 1,875:

  | How a block waits for its time | Medians | Late |
  |---|---|---|
  | It does not: one after another | 9.3, 15.7, 19.6 | 0, 7, 5 |
  | The thread runs on until then, without real-time priority | 9.3, 9.6, 13.4 | 0, 18, 17 |
  | The thread sleeps, with real-time priority, as an audio thread does | 15.2, 14.3, 17.4 | 388, 510, 833 |
  | The thread sleeps, without it | 28.6, 25.5, 25.6 | 1,726, 1,496, 1,206 |

  So two things make it slow here: the machine, from one minute to the next, and the sleep between two blocks. I do not know the share of each, or whether a computer that is not shared does the same after a sleep. The looper's strings, which slept in the same way, had at most 17 late blocks. A loop of fixed sums over as many bytes as the circuit remembers and works in had 1, 12 and 0.
- The blocks of 211 to 229 µs a sample are pauses of 54 to 59 ms. Linux takes the processor from a real-time thread for 50 ms when it was busy for 950 ms of a second, and a thread that is late is always busy.
- wasmtime added 0.78 MB to the program, and 51 kB of machine code for the 88 keys. The code was ready 0.1 to 0.3 ms after it was asked for, and the audio thread allocated nothing.
- Before silence was in, a tick of the A took 6 µs once its numbers were subnormal.

**Can the browser's audio thread play the circuit of all keys safely? Not on this machine, and the looper's Rust cannot either.** With the sustain pedal down every key is open, so ten held notes cost what all keys cost. That is common in playing. In the three runs, of 11,250 blocks each, 3, 9 and 1 took longer than they last with ten keys held, 6, 2 and 4 with all keys struck once, and 4, 4 and 5 with all struck ten times a second.
The looper's strings in the same runs had 0, 8 and 8; 13, 8 and 7; 6, 3 and 14. Each late block may be a click, and the bow and the body are not yet in the circuit.
With the dampers down it is another matter: at rest and with ten keys held and the others damped, at most 2 blocks of 11,250 were late.
The Linux program's thread is **not known**: this machine is too uneven, and too slow after a sleep, to say what a computer with a sound card would do.

**Bends.** A `Tuner` now hears a bend, and the module of the circuit is the one that the figures above are of, byte for byte. `scripts/scene.sh keys` has one state more: all keys struck once and all open, while the bend of all goes up and down two semitones and never pauses, a new bend with each block. Runs of the program before and after this took turns, twice each, within 30 minutes. A cell holds the two runs, in the same four numbers as above.

| | Circuit before | Circuit | Looper's strings |
|---|---|---|---|
| At rest | 1.2, 7, 1, 1; 1.2, 31, 5, 2 | 1.6, 16, 5, 1; 1.1, 16, 2, 1 | 0.0, 3, 1, 1; 0.0, 4, 0, 0 |
| Ten keys held, the others damped | 2.2, 40, 7, 1; 2.3, 18, 5, 0 | 2.4, 36, 15, 1; 2.2, 35, 10, 5 | 2.0, 20, 5, 0; 1.8, 17, 2, 1 |
| Ten keys held, all open | 6.3, 46, 367, 18; 6.4, 32, 474, 9 | 6.5, 69, 981, 10; 6.2, 28, 125, 1 | 6.4, 192, 671, 173; 6.2, 32, 77, 1 |
| All struck once | 6.5, 50, 392, 10; 6.4, 26, 490, 4 | 6.5, 35, 1092, 20; 6.3, 96, 405, 3 | 6.4, 44, 529, 14; 6.2, 22, 211, 3 |
| All struck ten times a second | 6.7, 49, 753, 15; 6.5, 30, 152, 6 | 6.6, 40, 736, 33; 6.5, 142, 439, 6 | 7.2, 36, 1115, 19; 7.1, 36, 749, 8 |
| All struck once a second, and every damper falls at once | 6.4, 37, 544, 24; 6.3, 27, 296, 6 | 6.7, 44, 1490, 78; 6.3, 30, 416, 20 | 6.9, 39, 906, 51; 6.7, 34, 376, 30 |
| **All open, and the bend of all never pauses** | it does not bend | **17.6, 331, 11232, 1809; 17.5, 41, 11248, 260** | **10.8, 48, 7296, 173; 10.3, 38, 4876, 15** |

The states in which nothing bends ran the same module before and after, so their differences are the machine's: the looper's strings, whose samples this does not change either, differ as much.

**The circuit cannot play a bend of all in time.** It takes more than half of its time in nearly every block, and was late 10 and 17 times as often as the Rust in the same run. In two runs with the `touch` of the sample before remembered as well, it took 18.1 µs both times and was late 801 and 1,318 times, and the Rust 16 and 32.

*Where the time of a bend goes,* in node. The `Tuner` alone took 2.7 to 3.3 µs a sample, and a tick of `Tuning` alone, with numbers that had not changed, 5.7 to 6.1 (with scripts that are not in the repository). Each tick walks over all places, and writes again what every sample takes from `Tuning`, also all that a bend leaves alone.

**The walk in the loop that hears it** would need no tick. `slide` stands on the clock of the samples, and `Tuning` ticks only when numbers are given. I built four forms of it and took none. A truth says which answer the compiled loop has code for: the truth of each key, or one truth of the whole circuit, "something moves". The walk's `delay` is written back at every sample, or kept as it is while nothing moves. In node, `scripts/keys-node.sh` gave these µs a sample, medians of two turns each, all five in one run:

| | Walk on `Tuning` | By key, written back | By one truth, written back | By one truth, kept | By key, kept |
|---|---|---|---|---|---|
| At rest | 0.9 | 3.3 | 3.6 | 2.4 | 5.0 |
| Ten keys held, the others damped | 1.7 | 4.1 | 4.7 | 3.7 | 5.8 |
| Ten keys held, all open | 5.2 | 7.7 | 9.8 | 9.9 | 9.2 |
| All struck once | 5.1 | 7.6 | 9.8 | 9.7 | 9.0 |
| All struck ten times a second | 5.3 | 7.6 | 9.9 | 9.9 | 9.3 |
| All struck once a second, and every damper falls at once | 5.1 | 7.3 | 9.8 | 9.7 | 9.0 |
| All open, and the bend of all never pauses | 14.3 | 11.3 | 14.9 | 15.0 | 13.2 |

Every form makes every state without a bend dearer. The most that a form takes off the bend is a fifth, and that form does not pass every case. Of the two that do, the better takes about a twelfth off it. The two forms that keep the `delay` give the samples of the Rust bit for bit in all cases of `strings::written`. The two that write it back give the same samples, but a circuit at rest does not return to the bits that it began with, which one case asks.

*Why a still state is dearer.* The compiled circuit copies the `cos` and the `sin` of every place into rows of their own at every sample, also when nothing moves. At rest, counted by a counter that I put into the module's text (not in the repository), the module now makes 1,104 loads and 5,880 stores of vectors a sample, and the form that asks one truth and keeps the `delay` makes 6,364 and 11,134: 5,200 more of each, and the two factors of 10,344 places are 5,172 vectors. The same call written inside the sample's loop makes the same module. I did not find what else makes the open states dearer in the forms that ask one truth, and I did not count the forms that ask each key. [Entry 68](what-was-missing.md#68-a-number-that-goes-along-a-line-has-no-word-of-its-own-and-no-equation-knows-that-a-clock-has-ticked) has a small circuit that shows the copy.

**A clock for the walk alone** would leave out of a bend's tick what the bend does not change. With each factor kept once by hand it took 19.3 to 19.9 µs a sample where `main` took 22.0 to 22.7, in earlier runs on another machine, and that is too little for a second clock ([entry 71](what-was-missing.md#71-a-value-that-one-clock-delays-and-another-reads-is-kept-twice)).

**Do these figures speak for going on?** Not to the bow, yet. A bend is the first thing that changes the numbers at every sample for as long as a finger likes, and there the circuit takes about 7 µs a sample more than the Rust. The dampers move the same numbers, but their fall is over soon. A bow adds to a circuit that is already late under a bend. What has to come first is a tick that costs no more than what it changes. Keeping each factor once and a clock for the walk together took about an eighth off a sample in node, and the walk on the clock of the samples a twelfth with every case passing, at the cost of every other state. In the browser the circuit would have to lose about two fifths to be level with the Rust, so I do not expect either to be enough, and the figures do not speak for the bow. The looper keeps playing its Rust, and no step before the last one deletes Rust that sounds.

**Where the time goes,** with ten keys held and all open, measured on the circuit that asked at every sample whether a key still moved. A scratch scene took parts out of the circuit one after another, and played what was left in turns, five rounds, in two runs.

| Median µs a sample on the audio thread | Two runs | What the part costs |
|---|---|---|
| The circuit | 6.41, 6.45 | |
| Without the energy | 5.03, 5.08 | 1.4 |
| and without the hammers and the sum that they read | 3.84, 3.91 | 1.2 |
| and without their push | 3.36, 3.41 | 0.5 |
| and without the choices by key | 3.25, 3.36 | 0.1 |
| and without `trim` and its count | 3.24, 3.32 | under 0.1 |
| The looper's strings and body | 5.39, 5.44 | |

- **The largest cost beside the strings and the bridge was the energy,** the squares of how fast and how far the partials of each key are, added up at every sample. The circuit now adds them when a sample is due, as the looper's Rust does ([which key sounds](#which-key-sounds)).
- **Next come the hammers and the sum that they read.** The Rust works out a hammer only while one flies. In a trial, leaving that sum out while no hammer flies gained nothing.
- **WebAssembly itself** does not keep the circuit behind: with all these parts out it takes 3.2 to 3.3 µs, where the Rust takes 5.4.

**Can the circuit reach the Rust's time on the audio thread?** In the median, while nothing bends, it does: with all keys open and with all struck once it took from 0.1 µs a sample less to 0.1 µs more than the looper's strings in the same run, and with all struck ten times a second or all dampers falling it took less in every run. The looper's time has the bow and the body in it, which would add to the circuit's.

While a stroke of 3 s is drawn, the page's thread works for 0.3 s to 0.7 s of them, on a phone's window and on a wide one, wherever the page is scrolled. The page keeps its 60 frames a second and its sound never waits. The page with one string of eight partials took 0.96 s. Two things brought that down. A picture far from the screen is not drawn, though all of them are heard, so that they are whole when one scrolls to them. And the picture of the partials is an image, painted again only when it has a new mark.

### Which key sounds

A key **moves** while its hammer flies, and after that until a look finds that its strings hold no more energy than a still key has. A look is at a sample that is `due`, one in 512, by the count of [`trim`](#the-strings-and-hammers-as-one-circuit); between two looks a key that sounds goes on moving. It **sounds** if it moves, or if it is open and any key moves. A key that does not sound is a still string: all its numbers are zero. Per key, with `open` a truth on `Tuning` that is false while its damper is asked to lie wholly on its strings, the definition `sounding` and the energy after it are:

```
moves   = if strike > 0 then true else delay false moved
any     = (sum n: if moves then 1 else 0) > 0
sounds  = if moves then true else if open then any else false
energy  = sum of v² + far² over the partials of the key
moved   = if flies then true else if due then energy > 9.000001e-14 else sounds
```

`v` and `far` are how fast each partial moves and how far it is out when the sample begins, after the push of the sample before. `energy` is heard only where a sample is due, so the compiler works out its sum only there (Prosopon #267). `turn`, `s` and `swing` are `if sounds then … else 0`. A key stops sounding only after a sample in which its hammer did not fly, so the push that it carries over is zero.
The limit is the square of 3·10⁻⁷, the number of the Rust's `QUIET`. The Rust compares the greatest `|v|` or `|s|` with it. The energy is one plain sum, it is cheaper to compute, and it gives the better bound. `sounding` costs nothing: the module is the same, byte for byte, with its equations written in place.
The compiler goes past the run of a key that does not sound, and reads its owner's truth once for the run: Prosopon #263, [entries 61 and 62](what-was-missing.md#61-a-run-looks-up-its-owners-value-for-every-four-places).

*What wakes a key:* its own hammer, in the same sample; the bridge, if the key is open, since the stroke of any key makes `any` true in the same sample and the bridge pulls one sample later; and a damper that goes up while another key moves. None of them waits for a look, so none wakes a key later than while every sample was one.
A closed key that was struck goes on hearing the bridge until a look finds its own energy gone, and a closed key at rest does not hear it, as in the Rust.
A key wakes as a still string. Keeping the numbers that it had would let an old, quiet vibration go on from where it was left.

*When a key falls asleep.* At the first look that finds it still. The energy of one key does not only fall: the bridge can lift it over the limit again, and a key that is over it at a look moves until a later one. In a trial on the Rust side of the law, this rule against a look at every sample, open keys and the keyboard as a whole fell asleep at most 511 samples later, and one closed key 3,136 samples later. No sample had a key asleep that the older rule kept awake. That trial is not in the repository.
A key that only answers and was found still loses what it has if its damper goes down in the next sample: less than the limit and one pull of the bridge. It was so for every key that the bridge had just woken, while each sample was a look; now a look has to find the key still, one sample of 512, and the damper has to go down in the sample after it.

*Rest.* All keys are looked at in the same sample, so none that only answers can keep another awake. Until the next stroke, once no hammer flies, the energy of all strings only falls, so from the first look after it is below the limit every key is found still, and in the next sample nothing sounds.

*The difference from the circuit that never sleeps,* with all keys open. A key can then fall asleep only when no key moves, so what is lost is at most 3·10⁻⁷·√88 = 2.8·10⁻⁶, as the length of the vector of all `v` and `s`.
Until the next stroke no sample makes a difference longer: the bridge takes from each partial its share of one common pull, which shortens a vector as long as the squares of the shares sum to less than 2, and they sum to 0.11; then each pair turns and shrinks. The output is at most 128·0.33 times that length. So the two differ by at most 1.2·10⁻⁴, 78 dB below full scale, for each time that the strings fell asleep.
What the design's trial measured, with a look at every sample, is far less, since nothing lines up like that: 7.1·10⁻⁸ in 90 s after all keys were struck, and 4.0·10⁻⁸ in 170 s after ten were. A hammer that touches the string later is not in the bound. That a damped key at rest does not hear the bridge at all is not in it either.

*What a damped key at rest leaves out.* The looper leaves it out, and so does the circuit, and it is far more than sleeping costs. In a trial on the Rust side of the law, at 48 kHz, ten keys from C2 to E5 were held and struck at 5 m/s and the other 78 let go, once by the rule and once with all 88 keys hearing the bridge through their damped factors.
In 3 s no sample of the two differed by more than 23 dB under the peak of the sound, and their difference held 22 dB less energy than the sound. Struck at 2 m/s the figures were 24 and 22 dB, and with one C4 alone 21 and 19 dB. The trial is not in the repository.

### The strings under the hands

A damper takes energy from each partial: it raises the loss, so the pair of numbers shrinks more in each turn. A bend changes the pitch of each partial. Both change `cos` and `sin`, and neither `touch` nor `bridge`. The place of the finger moves where the hammer strikes: it changes `touch` of each partial and the key's `give`, and nothing else.

**What the numbers on `Tuning` mean.** A factor is a function of the sample number. While its key keeps still it is a constant. While the damper, the bend or the finger moves it goes in pieces of 32 samples (`bank::PIECE`): at the n-th sample of a piece it is `from` with `slope` added n times, each addition rounded to an `f32`, as `Bank::turn` adds it.
A partial has `cos`, `sin`, `cos_slope` and `sin_slope` on `Tuning`, and its key has `moving` and `piece`, which changes each time a piece begins. One definition, `slide`, walks one factor, and is called for both:

```
factor = if moving then (if begins then from else walked) + slope else from
```

`walked` is the factor of the tick before, and `begins` is that `piece` is another than then. An equation cannot know that a clock has ticked, so `Tuning` ticks at every sample while a key moves ([entry 68](what-was-missing.md#68-a-number-that-goes-along-a-line-has-no-word-of-its-own-and-no-equation-knows-that-a-clock-has-ticked)).

`touch` and `give` do not go along a line. They change in one step, when a piece begins (`Bank::touch`), and hold until the next.

**Which `touch` a push meets.** In the Rust a push that the hammer makes at sample n reaches each partial as far as `touch` of sample n says. The circuit adds that push to the speeds at sample n+1, with the `touch` of that sample. While `touch` keeps still the two are the same. It moves when the place of a sounding key's finger does: the finger slides, or a finger at another place strikes the key or takes it over. So **while the place moves with a hammer on the string, the circuit does not give the samples of the Rust**: in a test at 48 kHz, with a finger that slid 10 samples after it struck, at sample 5,010 the two parted.
One more equation mends it, `reached = delay 0 (if heard then touch else 0)` in place of `touch` in the push, and with it that case was bit for bit too. It is not in the circuit, because [a bend costs too much](#what-it-takes) for this step to stand. Neither the equation nor that case is in the program.

**Who gives the ticks.** A `Tuner` has the strings of the Rust under the hands, turns none of them and flies no hammer. It hears each event by the same `Hands` as the looper's `Strings`. Its factors, `touch` and `give` go by the Rust's own `Bank::aim`, `Bank::arrive` and `Bank::touch`, so no formula is written twice. When an event throws a hammer it answers the key and the speed, which is the circuit's `strike`.
Before the next sample it answers one of three things: no tick, a tick with the numbers as they are, or a tick with other numbers.
The tick after the last piece gives the end as `cos` and `sin` of strings that keep still, so the end has the bits of `arrive`, not those of 32 additions. `open` is `asked.damper < 1`, as in `Unison::answers`: it changes when the hand acts, not when the damper gets there.
The numbers are written once for each piece of a key, and the pieces of keys that start at the same sample run together. The page's hands act between two blocks, and a block of 128 samples is whole pieces. A bend glides towards where it was asked over many pieces. Hands that act at any sample could have the numbers written at every sample, 212 kB each time. That is not measured.

*Laws* (`cargo test -p strings written`): the circuit gives the samples of the Rust bit for bit.
`dampers_that_fall_give_the_samples_of_the_rust`: at 48 and 44.1 kHz, two keys with dampers and one without, whose dampers fall at once and slowly, are caught on the way by a new stroke and lie half down under a half pedal, and a key that is struck after it has gone silent; at 48 kHz, all 88 keys when every damper falls in the same sample.
`bends_give_the_samples_of_the_rust`: at both rates, a bend of one finger and of all, a second finger that takes a key and leaves it, a stroke at the place that a finger slid to, a bend while a damper falls, and a silent key that is bent and slid and then struck; at 48 kHz, all 88 keys struck under a bend of all.

*A key that was silent.* The looper does not move the damper, the bend or the finger's place of a key that is still, and puts them where they were asked to be when the key wakes. So the circuit gives out which keys it worked out, `sounds`, and the `Tuner` takes that of the sample before. A silent key is put there at once, by the code of `Unison::wake`. A damper that went there through a piece of 32 samples would still be on the way when the hammer of a new stroke arrives.
One corner is not as in the looper: a key that falls asleep during the last piece of its way. The looper's strings stop there, and finish that piece when the key wakes, at most 31 samples. The `Tuner` and the Rust side of the law let it run to its end while the key is silent.

### What remains before the looper plays it

The looper plays the Rust until the last step, so no step before it deletes Rust that sounds.

| | Step | What it takes, and what goes |
|---|---|---|
| 1 | A whole key, and all of them, with silence | Done: this section. |
| 2 | All keys on both of the looper's audio threads, the browser's and the Linux program's, as a trial | Done: [above](#what-it-takes). The numbers of the strings have a clock of their own, `Tuning`. No host for all keys stays in the program. |
| 6 | Which key sounds. **It came before steps 3 to 5**, because it decides whether there is time for them | Done: [above](#which-key-sounds). It took one fact of step 3a early: which keys are damped, a truth for each key, on `Tuning`. While all keys sound it leaves no key out, and there the circuit is [not safe](#what-it-takes) on the browser's audio thread, so steps 3b to 5 wait for a [measure that says they may go on](#what-it-takes). After the figures for step 3b they still do. |
| 3a | Dampers | Done: [above](#the-strings-under-the-hands). |
| 3b | Bends and the place of the finger | **Not done.** A `Tuner` hears them, and bends give the samples of the Rust bit for bit, [with no new equation](#the-strings-under-the-hands). A bend of all that does not pause makes the circuit [late far more often than the Rust](#what-it-takes), and while the finger's place moves with a hammer on the string, the push meets `touch` a sample late. |
| 4 | The bow | `Bow::step`, about 20 operations with one root. The language has what it needs. |
| 5 | The body and the second ear | A mode called at 169 places, and a weighted sum for each ear. The language has both. |
| 7 | The looper plays the module | The steps of `Strings`, `Unison`, `Bank`, `Head`, `Flight`, `Bow` and `Body` go, and with them the comparison. The laws about pitch, decay and level in `tests.rs` then judge the module. What works out the numbers of a key, a bend and a damper stays in Rust. |

The numbers of the steps are their names, and the table has them in the order of work.

The page shows the A below middle C alone. The others need no more than another key in its list.

## What the person sees

[`instrument.md`](instrument.md) says it, with a picture of each state. The page of one key has a hammer to press at the foot, softly, firmly or hard, and above it what this note calls the text, the diagram and the signals.

*Behaviour:* one instrument and no settings. *Code:* one crate that knows nothing of a looper, a page or a keyboard.

## Who would do what

- **Bank and Smith**: the physics above, and each number from a paper or from a law. One constant for the bridge in place of a decay table for each partial.
- **Elliott**: the meaning first; the two decays and the answer of the other strings are consequences of it, not features.
- **Kmett**: the bank and the array of modes are one product, with the law between them.
- **Acton**: what one loop touches lies together, 128 bytes for eight modes; what is needed when a string bends, when it is touched and while it moves lies in three other places.
- **King and the Rust maintainers**: a `Key`, a `Speed`, a `Bend` can only be made valid; the circuit has no error to answer.
- **Guillaume and the pianist**: a key that is pressed slowly makes no sound and still opens its string, and the softest notes are measured as carefully as the loud ones.

**Order of the work:** this note; the bank with its law; the strings, the hammer and the bridge; the body; the files to listen to; the measurements; the list of what the kit lacks.

## Five questions for each new concept

**The bank.** *Meaning:* the array of modes. *Already there:* `[M; N]` and `Pool<M, N>` mean it, one part at a time. *Law:* the two agree. *By construction:* a key's modes are a range that is made once. *What goes:* a voice, and the stealing of voices.

**A contact.** *Meaning:* an impulse at a place, which is a function of the speed of the string there. *Already there:* no. *Law:* energy. *By construction:* the string is read and pushed with one vector. *What goes:* a second, delayed copy of the string for the hammer, and a tuned limit on hard strikes.

**The bridge.** *Meaning:* `1 − u uᵀ`. *Already there:* it is one more state's delay. *Law:* a contraction. *By construction:* `u` is computed from the losses. *What goes:* two decays for each partial, a matrix of sympathetic gains, and a second bank for the pedal (Bank and others 2010, section VI).

**The holder of a string.** *Meaning:* whose hand, if any, a string hears. *Already there:* no. *Law:* a finger that has left changes nothing. *By construction:* `Free` or `By(finger)`. *What goes:* notes with a life of their own.
