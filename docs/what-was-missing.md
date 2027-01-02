# What was missing

This is the list of places where writing this looper needed a guess, a look into a library's source, a piece written by hand that looks general, or a
way around something. It was kept from the first hour, and is now in the order of cost: first what a person would have heard, then what had to be
written, then what had to be looked up. A number is the name of an entry and not its place, because the libraries' own pull requests name them.
The entries 31 to 39 came later, with the picture of the Linux window, 44 to 46 with the strings on the page, 50 with those in the window, 74 with its way to the sound card, 53 to 58 with the page of one string, 59 with the design of a whole key as a circuit, 60 with a trial of the first press on that page, 61 with the measurement of all keys on the audio threads, 62 with a trial of keys that sleep, 64 and 65 with a search for where the time of all keys goes, 66 and 67 with the page's keys as a list, 75 with the window's, and 76 to 78 with the page to try many circles. They stand together near the end.

Each entry says what was wanted, where I looked, what I did, and the smallest change that would have served. The first revisions were Prosopon `5f57988`
and Prodrome `05eb80f`. Forty-nine of the 78 are served by later ones, and say by which. The chat [lalia](https://github.com/fulfilium/lalia) keeps
[a list of the same form](https://github.com/fulfilium/lalia/blob/main/docs/what-was-missing.md). What stands there is not repeated here: the last section
names its numbers and says what a looper adds.

## From the README to a first loop that sounded

An hour and forty minutes lay between the first commit and the one with a loop that came round in a browser, and that flatters the libraries. The looper did not begin
at a README: its audio circuit, its laws and its log came from Prosopon, where they ran as a Linux program. They ran in a browser's audio thread without a
change, which is the best that this list has to say. Prosopon's README led in one step to a counter, and then to nothing: it had one line on `clocked`, the
note behind it said that the browser host was still to be built, and no document said that a page and a sound are two clocks. So the time went
into finding that out from the source of `clocked`, into a crate that carried a queue over a message port, and into presses that were 40 ms
late while every law was green. Of the Prodrome's README I can say less, because the log came with the crate, so nobody here walked that way. And "sounded"
is a claim about samples: a scene read them from the browser's output, with a file for a microphone. No person has told me yet
what they heard. **What would have halved the way** is two things that exist today because of it, section 14 of the circuits note ("How a page and a sound
meet") and the buffer across a port, and a third that does not: a page of the size of the counter that records and plays one sound, with its
worklet, its build and its scene. A page has the counter to start from, and a page that sounds has only this looper, which is far too large for that.

## What a library would do first

Of what is still open, in this order:

1. **The types of a worklet**: 9.
2. **The script's types of a program's own effects, written by the build**: 40.
3. **Where a definition of a circuit has a value**: 58.

## What a person would have heard, or lost

Each of these made a loop that was late, wrong or gone, and no law of the libraries saw it.

| | What it cost | |
|---|---|---|
| 5 | Every press some 40 ms late, while every law was green. | Served |
| 19 | Presses up to 29 ms late on a busy machine, found by CI. | Served |
| 6 | A slow message made a longer loop. `Tape::turn`, which takes back what came late, is still the looper's. | Served |
| 21 | `keeping.ts`, 132 lines, and a good part of `kept.rs`. Three faults came from there being two sets, and each was found by reading. | Served |
| 24 | A loop of a minute was gone after closing. | Served |
| 7 | The hand of the Linux window stood still, and the log compared samples of two clocks. | Served |
| 25 | A page that said "not kept yet" for good. | Served |
| 51 | An "Undo" that was made second says that it was first, when a finger rested on it. | Served |
| 52 | A second press on the disc within half a second did nothing. | Served |

### 51. A press that acts when the finger leaves says when the finger came down

- **Wanted:** "Undo", "Clear", "Put it back", "Earlier" and "Later" to say the moment at which they act. A finger that slides off takes such a press back, so the
  person decides when the finger leaves. Who holds "Undo", presses the disc with another finger to add a layer, and then lets go, made the "Undo" second.
- **Looked:** `viewtree::When`, which says that the time is that of the finger or the key going down for `Release` as for `Down`, and `web/src/prosopon/press.ts`, which takes the
  moment of the `pointerdown` or the `keydown`.
- **Did:** nothing. The "Undo" says the earlier moment, so it is told of after the layer began and stands at its sample. A finger that rests on such a button also counts as lateness in the line under
  "Do layers sound late?". I read this in the code and did not play it in a browser.
- **Would serve:** `Release` says the instant of the click, `moment(ev.timeStamp)` in the click's listener, and the three listeners that kept an earlier instant go. By the keyboard that is the key going down
  for Enter and for a key that a button names, and coming up for Space, which is when each acts. Within Prosopon one program uses `When::Release` with its moment, the board's "Write", which says when it wrote: the click is when it does.
  A comment on [#26](https://github.com/fulfilium/flooper/pull/26) has the diff, tried on a copy of the pinned revision with its `press.test.ts`.
- **Served** by Prosopon #231: a press with `When::Release` says the instant of its click.

### 52. A second press on the same button, soon after the first, is dropped

- **Wanted:** "Press to record", and the press that closes the loop as soon as the person plays it.
- **Looked:** `web/src/prosopon/stay.ts` drops a press on what came or moved less than half a second ago, and `still.ts` says what moved, by
  the top of its box, on the page and in the window. A button is drawn smaller while it is held (`.button:active`), so its top comes down,
  and the next press on it is dropped. A disc that is a picture while the browser asks, and a button afterwards, is new at that moment, and
  `components` has no button that waits.
- **Did:** the disc asks for `components::button_waiting`.
- **Would serve:** a press is dropped only when what stands under the finger was not standing there before, and a thing drawn smaller or
  larger about its own middle has not moved. And `button_waiting`: the same element as the button, with no handler and `aria-busy`.
- **Served** by Prosopon #248: a thing counts as moved when both its top and its middle moved, and `components::button_waiting` is a button with no handler
  that has `data-waiting` and draws no wheel and no veil.

### 5. No document says how a page meets a clock that is not its own

- **Wanted:** to know who decides, who stamps and who is told when a page has a sound.
- **Looked:** the circuits note, §1, §8 and §13. It names the bridge between clocks and says that the browser host is not
  built. `docs/DESIGN.md` has no word on it.
- **Did:** wrote the answer in [`design.md`](design.md), "How a page and a sound meet".
- **Would serve:** that section in Prosopon's documents. Part 2 built it, and found two things that it did not say. A clock that
  is held up makes no samples while the page's clock goes on. And a circuit's tick 0 is not the browser's sample 0: a worklet
  begins some 40 ms after the clock that it is on. Without the second, every press was late by that much, and the loop still
  came round exactly, so no law of the circuit saw it.
- **Served** by Prosopon #115: section 14 of the circuits note. Two sentences of it are not what the looper shows; see 19 and 20.

### 19. A block can be left out, and a driver counts only the blocks it gets

- **Wanted:** the sample that a person hears at a press is the looper's own sample of that number.
- **Looked:** `Runner::run`. It numbers the samples it is asked for. Nothing says what a driver owes when the device's clock goes on
  without asking. Chromium does so just after an audio node's first block: up to ten blocks were left out on a busy machine, and each press of
  that visit then stood up to 29 ms from where it was heard. A scene that compares the press with the samples found it, on CI.
- **Did:** the worklet compares its count with the browser's `currentFrame`, and `Driver::miss` runs the blocks between, with no microphone and
  for nobody's ears (`worklet.js`, `stepped.rs`).
- **Would serve:** a `Runner` that is told the device's sample with each block, and runs the ticks between. With it, a sentence on what a circuit's
  inputs hold in ticks that no driver filled.
- **Served** by Prosopon #161: `Runner::starting` and `Runner::catch_up`. The count in the worklet and `Driver::miss` are gone. An input holds in a
  left-out tick what it holds at that tick, and the microphone holds nothing.

### 6. A press has no sample

- **Wanted:** the same presses to give the same samples on two drivers.
- **Looked:** the circuits note, §4, which proposes `At`, the tick at which a press takes effect, and says that it waits
  for flooper.
- **Did:** in the trial, gave each press at the same block on both sides. In the crate as it is, a press takes effect when it
  is taken out of the queue, so a slow message makes a longer loop. Since part 2 a press carries its sample, and the looper
  takes back what it did after that sample (`Looped::turn` in `looped.rs`).
- **Would serve:** `At<C, T>`: a value with the time of `C` at which it holds, and a queue whose reader takes each value as of
  its time. This is lalia's 12 on another clock: there a press has no instant, here it has no sample.
- **Served** by Prosopon #115: `Read::pop_if`, with which a circuit takes a value when it is due. What came late is still the application's to mend.

### 21. What the device keeps only grows, and a loop is replaced

- **Wanted:** to keep the loop as it stands: up to 23 MB, all of it other after a layer.
- **Looked:** `prosopon::kept` and `web/src/prosopon/device.ts`. A set is a union, which is right for facts and needs no lock. The one way to make it
  smaller is to forget all of it, and a page that dies between "forget" and "keep" has nothing. `device.open` reads all of a set, so what was
  thrown away is paid for at each opening.
- **Did:** two sets, and the loop in one of them (`web/page/keeping.ts`, 130 lines). The other gets the next loop, a head that names its pieces last,
  and then the first set is forgotten. `forget` starts every tab again, so the script opens the set anew, and has to tell its own "forget" from
  that of another tab. The handlers of `Effect::Keep` know one set, so it goes by a `Post`.
- **Would serve:** `keep(things)` with a thing that names the others, and a sweep of what no such thing names: a root, as a store of objects has. "The
  greatest root holds, and what it does not reach may go" is one more law on the same set, and it is atomic in the one transaction that writes it.
- **Served** by Prosopon #145: roots, and a keep that replaces them in one write. The two sets are gone, and `keeping.ts` keeps one root. `carry.ts`
  reads what a device kept in them.

### 24. A state that only the time changed is lost with its clock

- **Wanted:** the fold of the log to be the loop, at any later visit.
- **Looked:** my own `Phase::by`: a recording that filled the tape plays from there on, as a function of the time. The log had "Record" and nothing after it,
  and the laws agreed, for they all asked at a time. When the page was opened again there was no time to ask at, and the loop of a minute was gone. The scene
  that keeps such a loop found it.
- **Did:** the page presses "Play" when the tape is full.
- **Would serve:** a sentence in section 14 of the circuits note: what a log's fold takes from the time has to be written down before the clock ends.
- **Served** by Prosopon #145: the sentence is in section 14 of the circuits note. The press stays, for it is what the sentence asks of a program.

### 7. A time does not say whose it is

- **Wanted:** to sample a reading of the audio clock at a frame.
- **Looked:** `scene::Time`. It is "a time in seconds from the start of the run", for every clock.
- **Did:** met the same fault in the log. It kept samples of two sessions, whose clocks both began at 0, and they could be
  compared. Now a log is a list of runs, and a sample is read only in its run (`Run` in `log.rs`). And `heard.rs` is the one way
  from the page's clock to the looper's. The Linux window had the fault: it stamped a reading with the time since the first sample
  and sampled it at the time since the window was made. The compiler had nothing to object, and the meter and the hand stood
  still between two readings when the window began later.
- **Would serve:** `Time<C>`, made from a tick of `C`, and one way from `Time<A>` to `Time<B>`: a pair of readings of both
  clocks at one moment, which is what a browser's `getOutputTimestamp` gives.
- **Served** by Prosopon #163: `Time<C>` and `Time::across`. `heard.rs` names two clocks, `Frame` and `Speaker`, and its own line through
  a reading went. What stays there is this looper's: the map never goes back, it remembers a second, and it passes no sample that is
  not made. Two runs still have one type, so a sample is still read only in its run.

### 25. A set that cannot be forgotten throws

- **Wanted:** to empty a set before a loop is written to it, and to tell the person when the device refuses that.
- **Looked:** `device.ts`. `keep` answers "Kept", "NoRoom" or "Barred". `forget` promises nothing, and rejects with the browser's own exception. It also
  calls `restart` when it failed, as when it did it. The page waited for an answer that never came, and said "not kept yet" from then on.
- **Did:** caught it in `keeping.ts`, and told a full device from the rest by the name of the exception, as `device.ts` does inside.
- **Would serve:** `forget: () => Promise<Keeping>`, with the same three answers.
- **Served** by Prosopon #145: `forget` answers with a `Keeping`. The looper calls it no more, since a keep takes away what it replaces.

## What had to be written by hand

Nothing was wrong here, but the piece is general, and it stands in this repository or stood in it.

| | What it cost | |
|---|---|---|
| 29 | The strings' bank in columns, 378 lines. Without them no block is in time in a browser. | Served |
| 4 | A crate of 215 lines, written in part 2 and deleted in part 4. | Served |
| 11 | A part of that crate: a type beside each end, and a value that waited in two places. | Served |
| 10 | `ring.ts`, 74 lines. | Served |
| 30 | A loop over the events beside `run`. | Served |
| 9 | The build of the module, and a script of 67 lines that nothing checks. | Half served |
| 1 | The build of the Linux program, and `crane` as an input. | Served |
| 13 | Paths and status numbers in place of types, on both sides. | Served |
| 17 | The same for what comes in. | Served |
| 28 | `keys.ts`, 16 lines. | Served |
| 26 | One function for each of eight presses. | Served |
| 16 | A canvas that is looked for at each frame. | Served |
| 42 | A rule that names the library's class for a button, to make its target the whole disc. | Served |
| 43 | The same, to give the other buttons an edge. | Served |
| 41 | Some 20 lines that keep the ring moving. | Served |
| 47 | Three lines of style, so that a screen reader meets the state word once. | Served |
| 48 | A rule of style, so that the keyboard's ring is seen beside the disc's edge. | Served |

### 29. A product of many equal parts has one representation

- **Wanted:** ten thousand modes, each a `Circuit` of four numbers, stepped 48,000 times a second. They take the same input, and only the sum of what they
  put out is used.
- **Looked:** `[M; N]` and `Pool<M, N>`, which is the same with slots. They have the right meaning. The input is `[In; N]` and the output `[Out; N]` or `[Option<Out>; N]`, by value at each tick:
  4 and 8 kB for a thousand modes, and a stack that has to be made larger for them. Each circuit lies whole, so eight equal fields never lie together.
- **Numbers** (`cargo run --release -p strings --example measure`, for a mode and a sample): 1,024 modes take 2.1 ns through `Pool` and 1.7 to 2.0 ns through the array. In columns, 9,505 modes take 0.37 to 0.65 ns, and
  that is with the strings, the bridge and the body around them. In Chromium (`scripts/scene.sh strings`) `Pool` takes 2.8 ns. For 9,505 modes that is 2.6 ms of a block of 2.67 ms natively and 3.4 ms in Chromium, before anything else is done.
- **Did:** `crates/strings/src/bank.rs`: groups of eight, and one loop over them.
- **Would serve:** `Columns<M>`, where `M` says what its fields are in lanes (`trait Lanes { type Group; }`, which the derive can write, since `M` is a product of scalars), and a step that lends one input to all and folds what
  they put out: `step_all(tick, input, fold)`. It is an instance of what the array is one of: a function `i ↦ Mᵢ` over a finite set, where only the memory differs (a representable functor, tabulated two ways).
- **Its law:** `to_modes(step_all(columns, x)) = to_modes(columns).map(|m| m.step(x))`, bit for bit, at each tick, for the states and for the outputs. `laws::agree` states it already, and `the_bank_is_the_product_of_its_modes` was written with it.
  The fold needs one more word than "sum": the order. Lanes first and then the eight is what a machine can do at once, and the order must be part of the meaning, or two targets disagree.
- **Served** by Prosopon #153: `clocked::Scalar`, `Lanes` and `Together`, and the law `columns_are_the_product_of_their_machines`. The looper's loop over the groups is gone. `Mode` is still written here, as is the body's own loop over its lanes, which feeds each mode and hears it in one pass.

### 4. A buffer ends where the memory ends

- **Wanted:** the writing end of a `Queue` in the page and its reading end in the worklet.
- **Looked:** `clocked::buffer`, and the circuits note, §4, which says that each end moves to its clock's thread. Both ends
  hold one `Arc`. The page and the worklet are two instances of a module, each with its own memory. I built the module
  with shared memory, and the linker refused the standard library of the stable toolchain. `serve.mjs` also does not send the
  two headers that shared memory needs.
- **Did:** in the trial, kept both ends in the worklet's module and wrote messages by hand from the page to one of them. Then
  wrote a crate for it. A port has no capacity and does not say that it is full, so a message is
  sent on a permission, and the permission comes back when the reader's queue has the value.
- **Would serve:** a buffer across a port. The page holds a `Write`, the worklet a `Read`, and the host carries what is between
  them. The law is that a queue, a port and a queue read as one queue, later, and the same for a latest. With it, §8 of the note
  ("a part on another clock becomes a buffer end") is true in a browser.
- **Served** by Prosopon #115: `clocked::Sends`, `Permission` and `Crosses`. The crate is deleted. The library's permission comes back when the
  circuit has popped the value, and mine when the value was in the queue, so a decision that waits for its sample now holds its
  place.

### 11. A new kind of buffer cannot be made outside `clocked`

- **Wanted:** a buffer whose writing end is a port, with the ends that the kit's own buffers have.
- **Looked:** `clocked::buffer`. The kind of a buffer and the making of its ends are private.
- **Did:** a type of my own beside each end. The worklet moves a value from the port into a `Queue` before each block, so a value
  waits in two places.
- **Would serve:** the trait of a buffer's kind in public, with its law, or the port among the kinds that exist.
- **Served** by Prosopon #115: the port is one of the kit's own, and a value waits in the reader's queue alone.

### 10. A scene has no line at an angle

- **Wanted:** a ring of 180 bars round a button.
- **Looked:** `scene::Item`: a rectangle that stands upright, a layer, or a group. A group turns its rectangle, and is a box on
  the heap with a scene of its own, for each bar in each frame. No `Canvas` of the kit draws on a browser's page.
- **Did:** drew the ring by hand on a 2D canvas (`web/page/ring.ts`, 80 lines). Rust answers how loud each bar is.
- **Would serve:** `Item::Fill` with a `Frame`, as a group has it, and a `Canvas` over a browser's 2D context.
- **Served** by Prosopon #131 in its first half, for the Linux window: `Item::Fill { to, rect, round, rgba }`, with the law that it is a group that holds the plain
  fill. It takes an `Affine`, because a fill holds no point, and it has round corners, because the hand has a round end.
- **Served** by Prosopon #155 in its second half: `Scene::fills` and `canvas.parts`. `ring.ts` is gone, and `Ring::draw` draws the ring of the window and of the page. 41 says what the looper did beside it.

### 30. Input that is rare has to be there at each tick

- **Wanted:** to give a block its events, each at its own sample: a list of `(sample, event)`, with nothing for most samples.
- **Looked:** `Circuit::run`. It takes one input for each tick, `&[In]`. An input that is a slice of events is legal, but somebody has to lay out 128 slices for each block, of which 126 are empty.
- **Did:** `Player::block` in `crates/strings/src/lib.rs`: it walks the list and calls `Runner::step` for each sample. It works, and `run` with its law of blocks is not used by it. `Played` in `crates/flooper/src/keyboard.rs` is the other way: a circuit that pops from a queue what is due at each tick, so `run` serves, and each sample asks the queue.
- **Would serve:** `Runner::run_timed(&mut circuit, events: &[(u32, Ev)], out)` for a circuit whose input is `&[Ev]`. *Law:* it is `run` on the input that has at each tick the events of that tick, and so `blocks_join` holds for it, with the list cut where the block is.
- **Served** by Prosopon #160: `clocked::Timed` and `Runner::run_timed`. `Player::block` is one call of it, and keeps no place in the list. `Played` in `keyboard.rs` pops from a queue what a port brought, which is no list, and stays.

### 9. A module for a worklet has another shape than a module for a page

- **Wanted:** a second, small module and a second script.
- **Looked:** `wasmOf` and `pageOf` in `flake.nix`, and `web/tsconfig.json`. `wasmOf` always runs `wasm-bindgen`, which this
  module does not need. `pageOf` bundles `main.ts` alone, and its types do not know `AudioWorkletProcessor`.
- **Did:** wrote the build of the module again in this flake, with the flags of `wasm-opt` copied, because `wasm-bindgen` fails
  on a module that has none of it. The worklet's script is plain JavaScript, which nothing checks. The page compiles the module and
  hands it to the worklet, which has no `fetch` and no `TextDecoder`.
- **Would serve:** `wasmOf { bindgen = false; }`, `pageOf { scripts = [ "main.ts" "worklet.ts" ] }`, and the worklet's few types in the framework.
- **Served** by Prosopon #147 in part: `lib.bareWasmOf` builds the module, and the build in this flake is gone. `pageOf` bundles a `worklet.ts` beside `main.ts`.
  What is left is the types: the framework's `web/tsconfig.json` has the types of a page and none of an audio thread, so `worklet.js` is still plain JavaScript that nothing checks.

### 1. The flake builds a page for an outside application, and no program

- **Wanted:** `nix build` of a Linux program, built as Prosopon builds its own.
- **Looked:** `docs/DESIGN.md`, "An application outside this repository", and `flake.nix`. `lib` holds `wasmOf` and
  `pageOf`. The build of flooper stands beside them, and uses values that `lib` does not give.
- **Did:** took `crane` as an input that follows Prosopon's, and wrote the build again in this flake.
- **Would serve:** `lib.${system}.programOf { crate, src, buildInputs, libraries }`, where `libraries` are the ones that a
  program opens when it starts.
- **Served** by Prosopon #147: `lib.programOf`. The looper's build and its `crane` input are gone.

### 13. A page with effects of its own has to dress them as posts

- **Wanted:** four effects that are this program's: ask for the microphone, ask what is heard, send a decision, hear the end.
- **Looked:** `prosopon::Effect` and `web/src/prosopon/plain.ts`. The set of effects is closed. Lalia has a path `/device`
  that no server answers.
- **Did:** the same: `Effect::Post` to `/microphone`, `/heard` and `/sound`, which `main.ts` takes apart again by their text. A
  misspelt path is found when it runs. "The person said no" is the number 403, as if a server had said it.
- **Would serve:** one more parameter: `Effect<Ask, Parcel, Never, Own>`, performed by a `perform` that `plain.mount` takes and that
  is typed by the wire, as the readings are.
- **Served** by Prosopon #149: the program names its effects, `Effect::Other`, each with what it waits for. The addresses and the status numbers are
  gone. The types that the script reads are written by hand, which is 40.

### 17. What a page's own source tells is a text

- **Wanted:** the audio thread's news (a gap, a leak, the clicks' result) as a value of the program.
- **Looked:** `prosopon::Input::Heard { ask, frame: String, at }`, which carries the frames of a server's stream.
- **Did:** the page's Rust writes each piece of news as JSON, the script passes it on, and the program's Rust reads it again.
  Both ends are one module.
- **Would serve:** the parameter of entry 13, for inputs: `Input<…, Own>`.
- **Served** by Prosopon #149: a source of the program's own, `prosopon::says`, whose news the program reads as its own `News`.

### 28. A key has to find the button that has the focus

- **Wanted:** the space bar presses the disc, wherever the focus is. A pedal for the foot is a keyboard with one key.
- **Looked:** `press.ts` hears keys on the button. `prosopon::keys` hears them on the page, and has no moment.
- **Did:** `web/page/keys.ts`: a click on the disc with the moment of the key.
- **Would serve:** a button that names its key, as `aria-keyshortcuts` does, and is pressed by it with the same moment.
- **Served** by Prosopon #154, and since #268 by `components::Offers`: the disc's keys are a list of what the page offers, and
  `Keys::button_as` draws the disc from it. `keys.ts` is gone.

### 26. A press takes a function that can hold nothing

- **Wanted:** one button for each of the eight presses, and two that say how late the device is from then on: `|at| Msg::Press(press, at)`.
- **Looked:** `Go::Press(When, fn(Moment) -> A)` and `Handler::of`. A `fn` holds no value, so that two of them can be compared.
- **Did:** one function for each press, in a `match` of eight arms (`pressed` in `view.rs`). "Earlier" and "Later" hold a number, for which there is no such
  list, so they send no moment, and the script is asked for the sample that is heard now. For those two it does not matter.
- **Would serve:** `Go::Press(When, A, fn(A, Moment) -> B)`, or a message that is given its moment by the host beside it: a value and a function that
  holds nothing can both be compared.
- **Served** by Prosopon #151: `Go::Press` holds a value beside its function. One button serves the eight presses, and "Earlier" and "Later" send
  their moment too.

### 16. A plain page has no part that the program does not draw

- **Wanted:** a canvas in the page, drawn at each frame.
- **Looked:** `viewtree` has foreign parts, and `plain.mount` takes none: "Such a page has no foreign part". The next larger host
  brings a server's stream and its store.
- **Did:** the program draws an empty `Div "ring"`, and the page's script puts a canvas in it, looked for again at each frame in case
  the part was made anew. It works because the framework leaves the children of an empty part alone, which nothing promises.
- **Would serve:** `plain.mount({ parts: { ring: element => stop } })`, as the larger host takes them.
- **Served** by Prosopon #155: `plain.mount` takes `parts`, and `canvas.parts` keeps the canvas. The script looks for nothing.

### 40. The script's side of a program's own effects is written by hand

- **Wanted:** the TypeScript of the program's effects and of its news, from the Rust that declares them.
- **Looked:** `plain.mount`'s `own`, `prosopon::Waits` and `scripts/wire.sh` of Prosopon. The script of Prosopon writes the types of its own examples. `pageOf`
  compiles an outside page against the framework's types alone.
- **Did:** wrote `Own`, `Microphone`, `News` and `From` in `flooper.d.ts`. A case that Rust has and the script's type lacks is found when it runs.
- **Would serve:** `wasmOf` writing the types that the crate exports with `ts-rs` beside its module, so that `tsc` holds the script to them.
  With it, `#[derive(Asks)]`: `Own::map` in `app.rs` is some 40 lines that name each case and field again, to change the asks.

### 41. A picture that shows where something is stands still for a person who asked for less motion

- **Wanted:** the ring as it was for every person: the hand at the sample that is heard, and the bars growing while a loop is recorded.
- **Looked:** `web/src/prosopon/canvas.ts`. For a person who asked for less motion a picture is drawn again only when its props, its size, the screen's pixels or its colours change.
  That is right for decoration. A looper's hand is the only thing that says where the loop is, and while it records the bars are the only thing that says that it hears.
- **Did:** `moving` in `web/page/main.ts` changes the part's props at each frame, through `host.Parts`.
- **Would serve:** a picture that says that it is a reading, and is drawn at each frame for every person.
- **Served** by Prosopon #170: `canvas.parts` takes `{ reading: picture }`. `moving` is gone.

### 42. A button's target is its own box, and its words have the look's size

- **Wanted:** the disc as one button: a press anywhere on it, and the keyboard's ring around it, while its words are one line inside it.
- **Looked:** `components.css` at Prosopon #164. A button's box is its words with `--tap` and `--s-with`; no property makes the target larger.
  Its words are set by `--t-strong`, a whole font, so a page cannot change their size and keep the look's face.
- **Did:** one rule names `.prosopon-button`: it sets the size of the words, its `::after` covers the disc, and the ring is drawn on that (`flooper.css`). A scene looks whether
  the rule still matches. Drawing the ring and the target on an element around the button would not press the button.
- **Would serve:** a part for a button whose target and ring are those of an element the page draws, or a property for how far a button's target
  reaches past its box, and its corner. And a property for the size of a button's words alone.
- **Served** by Prosopon #177: a button can show a drawing with a name (`Shows::drawn`). The disc is the drawing, so its target, its press and its ring are the disc's, and no rule names the library's class.

### 43. A button has no edge

- **Wanted:** "Stop", "Undo", "Clear" and their like as outlined pills.
- **Looked:** `components.css`. A button has `border: 0`, and `--field-edge` is for fields.
- **Did:** one rule names `.prosopon-button` and sets its border. The rest is the look's properties on an element of ours around it: `--r-control`,
  `--fill`, `--act` and `--s-with`. The border on that element would not scale with a press, and the keyboard's ring would stand inside it.
- **Would serve:** a property for the edge of a button, as `--field-edge` is for a field.
- **Served** by Prosopon #177: `--control-edge` is the edge of a field and of a button, and the edge draws in with the press.

### 47. A drawing cannot be kept from a screen reader

- **Wanted:** the disc's word in the drawing for the eye, and in a status outside it for a screen reader, once.
- **Looked:** `viewtree::Attr` has `Role`, `AriaLabel` and `Hidden`, which hides from the eye too, and no `aria-hidden`. A drawing that is a button is
  named by `Shows::drawn`, but its text is still in the browser's accessibility tree, and where there is nothing to press the drawing is no button.
- **Did:** the style draws the word, with no words as its alternative: `content: attr(data-word) / ""`. The status that is only heard is a
  rule of ours, `.heard`, the same as the library's own `.unseen`, which no part draws for a page.
- **Would serve:** `Attr::AriaHidden`, and a part for words that are only heard.
- **Served** by Prosopon #184: `components::seen_only`, a picture that a screen reader passes over, and `heard_news`, words that are heard and not seen.
  The style's two rules are gone.

### 48. The keyboard's ring of a button has no colour of its own

- **Wanted:** a ring around the disc that a person sees who plays with the space bar or a pedal.
- **Looked:** `components.css`. `.button:focus-visible` sets how far the ring stands and not its colour, so it is the browser's: black by day in
  Chromium. 2px from the disc's black edge, it reads as a second edge.
- **Did:** one rule, `.press :focus-visible`, draws it 3px wide in `--act`.
- **Would serve:** the ring of a button in `--act`, as a field's is, or a property for its colour.
- **Served** by Prosopon #184: one rule of `components.css` draws the keyboard's ring in `--act`, on a drawn button too. It is 2px wide, where ours was 3px, and
  the looper's rule is gone.

### 49. The wiring of a circuit's parts can be written only as a step

- **Wanted:** the sound's root as its parts and what each of them hears, stepped from that, and the same as a value that can be read before it runs.
- **Looked:** `clocked`. `Pipe` joins two and `every_tick` sets several side by side. One wire to parts that differ, a wire that passes beside a part, a sum of parts that
  differ and a function on a wire are missing, so a root with these is a step written by hand. Nothing describes a circuit. A queue's reading end is no circuit. `Timed` gives a
  circuit what happens at a tick as a slice, for a list that is known before, and `Played` and `Sound` each did it by hand out of a queue.
- **Did:** all of it in a patched copy. The looper's root is written with it, and [`wiring.md`](wiring.md) says what it means and what came out.
- **Would serve:** four things. In `#[derive(Part)]` with `every_tick`: `input(name: T)` and `out = |a, b| -> T { .. }` on the struct, and `from(a, |a, b| ..)` on a field, where a name is an input or a
  field above. `Circuit::wiring(&self) -> Wiring`, with a body for a small part, given by each joining piece of `clocked` and by the derive. `Arrivals`, a queue before a circuit that takes a slice.
  And `Read<C, Queue<T, N>>` as a circuit. *Law:* `laws::delay_is_as_described`, for random wirings.
- **Served** by Prosopon #202, with all four. The patched copy is gone, and the root is unchanged.

## What cost a look into the source

A few lines each, once it was known.

### 12. A driver that is stepped by another has no tick to step by

- **Wanted:** the browser calls for a block, and before that block a message comes in, on the same clock.
- **Looked:** `Runner`. It gives the ticks of a block, and only while it runs one. `Periodic::RATE` is a constant, and a browser
  says its rate when it runs: 44,100 here and 48,000 there.
- **Did:** `for t in runner.block(1)` for the messages (`stepped.rs`). The samples are ticks of a clock without a rate, and the rate
  stands in the log beside them.
- **Would serve:** `Runner::now(&self) -> Tick<C>`, and a clock whose period is a value that its runner holds.
- **Served** by Prosopon #115 in its first half: `Runner::tick`. The rate still stands beside the clock.

### 22. A thing does not say its name

- **Wanted:** a head that names the pieces, by the names under which the device has them.
- **Looked:** `Named`. It makes the name, and its fields are private. `Device` gives the things back without names, in no order.
- **Did:** wrote a `Named` as JSON and read the name out of that; at opening, once for each thing, which makes the hash and the text again.
- **Would serve:** `Thing::name(&self) -> &Name`, and the names in `Device`.
- **Served** by Prosopon #145: `Thing::name()`. The looper's own function is gone.

### 15. A program that holds a store cannot be a program

- **Wanted:** the session, with its log, in the page's model.
- **Looked:** `viewtree::host::Hosted`, which asks that a model can be cloned. `Program` does not, and its documentation does not say
  that a page will. `MemoryStore` cannot be cloned at the revision that Prosopon pins.
- **Did:** `Clone for Log` writes every decision again into a new store.
- **Would serve:** `MemoryStore: Clone`. A later revision of the Prodrome has it (`74031eb`), so what is missing is the pin.
- **Served** by Prosopon #118, which pins such a revision. `Log` derives `Clone`.

### 18. The harness says that a press missed when the button acts at once

- **Wanted:** `page.clickText("button", "Press to add")` on a button that acts when the finger comes down.
- **Looked:** `pressAt` in `web/harness/cdp.ts`. A press counts when its click lands on the node, or when the node is gone after it. It
  looks before the next frame has drawn, so it finds the old words and calls it a miss.
- **Did:** a `press` of my own in two scenes, with `page.pointer("Down", …)` and `("Up", …)`.
- **Would serve:** a press that went down on the node counts when the page has clicked the node itself.
- **Served** by Prosopon #117. Both of my own are gone.

### 14. The scene's browser takes no flags

- **Wanted:** a browser whose microphone is a file.
- **Looked:** `web/harness/cdp.ts`. The flags are a list in it, and `PROSOPON_CHROMIUM` names a program.
- **Did:** `scripts/scene.sh` writes a program that starts Chromium with three flags more, and names that.
- **Would serve:** `suite(name, { flags })`, or `PROSOPON_CHROMIUM_FLAGS`.
- **Served** by Prosopon #117: `suite` takes flags (`web/e2e/built.ts`). The program that the script wrote is gone.

### 3. Each repository writes its own check

- **Wanted:** one command that runs what CI runs.
- **Looked:** Prosopon's `scripts/check.sh` and lalia's.
- **Did:** copied lalia's, which was itself made from Prosopon's, with the steps of the workflow around the matrix. This is
  the third copy.
- **Would serve:** `apps.check` in Prosopon's flake, which reads the matrix of the repository that it is run in.
- **Served** by Prosopon #147: `lib.check`. `nix run .#check` takes the place of the script that this repository wrote for itself, and `scripts/check.sh` is the one line that runs it.

### 2. The revision of the Prodrome has to be copied by eye

- **Wanted:** the Prodrome that this Prosopon pins, as the rule for applications asks.
- **Looked:** the README, `docs/DESIGN.md`, the flake's outputs. It stands only in Prosopon's `Cargo.toml`.
- **Did:** opened that file and copied the revision. With another one, cargo takes both without a word, and the first sign is
  a type that does not match itself.
- **Would serve:** Prosopon exports the crate (`pub use prodrome` in `prosopon-store`, say), so that an application names one
  revision.
- **Served** by Prosopon #147: `prosopon-prodrome` and `prosopon-prodrome-json` export the Prodrome, and `Cargo.toml` names one revision.

### 8. No law says that a block may be cut anywhere

- **Wanted:** to say in the kit's words why 128 samples at a time are the same as 256.
- **Looked:** `clocked::laws`. Each law steps one tick at a time or runs a whole input. A circuit may override `run`, and
  nothing checks that its override ignores where the blocks end.
- **Did:** compared the two outputs in the trial.
- **Would serve:** `laws::blocks_join(make, input, cuts)`: running the parts one after another is running the whole.
- **Served** by Prosopon #111, as `clocked::laws::blocks_join`. The looper's own law stays beside it: its decisions arrive between two blocks,
  through a queue, and a law over one circuit and its input has no place for that.

### 27. A moment is a whole millisecond of the clock on the wall

- **Wanted:** the sample that was heard at a press.
- **Looked:** `web/src/prosopon/press.ts`. It rounds the moment, on the clock of `Date.now()`, which says whole milliseconds. The browser says which sample is
  heard on the clock of `performance.now()`, in parts of one, so the way back needs `Date.now()` again.
- **Did:** that, in one line of `main.ts`. In six runs of the first scene a loop closed up to 32 samples from where it was pressed, 0.7 ms, and with
  `presses.ts` up to 7. Nobody hears that. A change of the clock on the wall counts only when it falls between the two readings of it, `press.ts`'s at the event and
  `main.ts`'s a moment later.
- **Would serve:** the moment as the event has it, in milliseconds from the page's start with their parts, and one function to the wall for who needs a date.

### 23. Bytes go through text to be kept

- **Wanted:** to hand the browser's database the samples that the script has as bytes already.
- **Looked:** `device.keep` takes base64 in a JSON of the program, and `held` gives base64 back.
- **Did:** that. The loop goes from the script into the module, out as text, and back to bytes in `device.ts`. A minute's loop, 400 pieces, is kept in
  2.8 s and is there 0.7 s after the page is opened, so nobody waits for it; the work is on the page's thread, not the sound's.
- **Would serve:** a `keep` that takes a `Uint8Array` too.

### 20. Section 14 of the circuits note, corrected by the looper

- **"The circuit's sample at a context time is `time * sampleRate - began`"** holds only while the browser asks for every block. Chromium leaves some
  out just after the first, and the circuit is then behind for good. The sentence needed 19, which Prosopon #161 serves.
- **"It needs what it replaced"** is one way of two. The looper did that with floats. Now it keeps the last second of its input alone, and its tape in
  whole numbers, which take back what they added. That is smaller, and it let undo be exact as well.

## The window that shows the page's picture

### 31. Typst gives no pixels

- **Wanted:** a `scene::Typeset` over Typst for a window. Section 7 of the circuits note says "Typst in a host".
- **Looked:** `crates/typeset`. It gives a page as SVG. Its fonts and files are private, so with `typst-render` beside it an application writes the
  whole of its `world.rs` again, as the measurement in `docs/design-circuits/measure` did.
- **Did:** a feature `pixels` in a patched copy, with `Typesetter::draw`.
- **Served** by Prosopon #131. The `Typeset` over it is twenty lines of the application's.

### 32. A typesetter cannot say that it has nothing to do

- **Wanted:** the typesetter on a thread beside the frame, asleep while nothing is asked for.
- **Looked:** `scene::Typesetter`. Its step answers nothing, and its queue wakes nobody. In a test and on a frame's own thread that is enough; there the
  stand-in for Typst ran, and Typst would have held the frame.
- **Did:** `still::beside`: a thread that a word from each frame wakes, and that steps as often as there can be asks.
- **Would serve:** that function in `scene`, or a step that answers whether it typeset something.

### 33. A place has to be drawn in every scene

- **Wanted:** a button that is there in some states and not in others.
- **Looked:** `scene::laws::painting_is_fresh`: "The places are each drawn in every scene". `Memo::frame` does not ask for it.
- **Did:** a part that is typeset to no page (`Part::Nothing`), drawn where nothing stands. It is the page's rule too: every part stands in every state.
- **Would serve:** the sentence at `Place` or at `Memo`, where a painter reads it.

### 34. A region is an upright rectangle

- **Wanted:** a press on a round disc, and on a button as wide as its words.
- **Looked:** `Scene::regions` and `Rect::holds`. The browser takes a press by the round shape that it draws.
- **Did:** one region for each point of the disc's height. A button's region is the size of the layer that its place shows, which the panel reads from the
  memo after the frame.
- **Would serve:** a region with round corners, as a fill has them now, and `Memo` telling the size of a layer that has one.

### 35. The colours are only in a style sheet

- **Wanted:** `--ink`, `--ground` and the rest, by day and by night, in a window.
- **Looked:** `components::look`. Since Prosopon #130 the look is a function of Rust, but its one answer is `tokens_css`, a style sheet. The values that the sheet is
  written from, `Palette`, are private.
- **Did:** wrote the four that the window needs again in `paper.rs`, with the looper's own four from `flooper.css`. A test reads both sheets and compares.
- **Would serve:** `pub fn palette(look: &Look, theme: Theme) -> Palette`, with its fields public.
- **Served** by Prosopon #289. `paper.rs` reads the palette, what is added is the look's `act`, and the page's two sheets name the look's
  properties. Only the red of what is kept is written twice, in `paper.rs` and `flooper.css`, and the test compares it.

### 36. A window has no canvas

- **Wanted:** a `Canvas` on the pixels of a window that allocates nothing.
- **Looked:** `scene::Canvas`, which has one body in the kit, a test's record. `tiny-skia` makes a path and a mask for each rectangle that is not upright.
- **Did:** `canvas.rs`, 130 lines: each pixel takes as much of the colour as the distance from its middle to the shape's edge says. A layer is laid on whole pixels, so a scene that turns one is not
  drawn right there. Ours turns none.
- **Would serve:** that canvas, beside `scene`, for the next program with a window.

### 37. Typst sets a line by other rules than a browser

- **Wanted:** words at the places where the page has them.
- **Looked:** CSS puts a font's ascent and descent in the middle of the line's height. Typst has edges of a font, and no height of a line.
- **Did:** `line` in `still.rs`. The ascent less the descent is taken as 0.72 of the size, which was read off two fonts and is a guess for any other. The places of the page's flow are written down as numbers in
  `panel.rs`, for one size of window.
- **Would serve:** nothing in the libraries yet. Two applications that did this would be a reason.

### 38. Nobody gives a program the page's font

- **Wanted:** the font that the browser takes for `system-ui`.
- **Looked:** `typeset::Typesetter::add_font`, which takes the bytes of a file.
- **Did:** asked fontconfig for three weights of `system-ui`, as the browser does on Linux, and read the files.
- **Would serve:** nothing in the libraries. A page's fonts come from the page there.

### 39. Nobody tells a window on Linux whether the desktop is dark

- **Wanted:** the night, as the page has it from the browser.
- **Looked:** `winit`. `Window::theme` answers what the program itself chose, on Wayland, and nothing on X11.
- **Did:** `light.rs` asks the settings portal over D-Bus and listens for changes. A desktop without a portal is taken as light, which is a guess.
- **Would serve:** nothing in the two libraries. It is a hint for the next window.

### 50. What is typeset has to be `Copy`

- **Wanted:** the name of a keyboard in the window, which the program learns while it runs.
- **Looked:** `scene::Typeset`: `type Content: Copy + Hash + Send`. A `String` or an `Arc<str>` is not `Copy`. All other words of the window are written in the program.
- **Did:** `Midi::of` leaks the sentence, some tens of bytes each time that a keyboard that plays comes or goes.
- **Would serve:** `Clone` in the place of `Copy`. The memo knows a layer by the hash of its content, and an `Arc<str>` clones without a piece of the heap, so a frame still allocates nothing.

### 66. A list of what keys do is read only by a page

- **Wanted:** the window's keys, `command` in `flooper-linux`, as a list of the same kind as the page's.
- **Looked:** `components::Offers` and `Keyboard` of #268. The one public reading of a list by a key is `Keys::rows()`, which needs a
  `Keyboard` and the type of the page's messages for a press. A command that the list holds comes with a browser's `Moment`.
- **Did:** left `command` as it is.
- **Would serve:** a reading of a list by a key with no page and no moment, such as `Offers::answer(&self, Stroke)`, which gives
  the message or why it cannot be done now.
- **Served** by Prosopon #287, as `Offers::answer` on a list of any instant: the window's is an `Offers<Command, ()>`, and `command` is gone.

### 75. A list whose actions can all be done now does not say so in its type

- **Wanted:** to match on what a key of the window does, and on nothing that no key of it does.
- **Looked:** `components::Can`, which `Offers::answer` gives: `Now`, `Not` or `Then`.
- **Did:** `pressed` in `window.rs` has an arm that does nothing for `Not` and `Then`, which no key of the window has.
- **Would serve:** a type for a list of actions that can all be done, which a list of `Offers` takes in, and whose answer to a key is the action.
  *Law:* taken into `Offers`, it answers the same key with `Can::Now` of that action.

### 67. A held Enter presses a focused button again and again

- **Wanted:** a held key acts once, also on a silent page, where the disc acts at the release.
- **Looked:** `pressed` in `web/src/prosopon/press.ts`. For `When::Down` it drops the key's repeats. For `When::Release` it hears the
  browser's click, and a browser clicks a button that has the focus at each repeat of Enter. After a refusal, each asked for the
  microphone again.
- **Did:** `web/page/main.ts` drops the repeats of Enter on the disc.
- **Would serve:** the kit drops a held key's repeats at every button, whenever it acts.
- **Served** by Prosopon #285: a held Enter presses a focused button once, whenever the button acts. The listener in `web/page/main.ts` is gone.

### 68. A number that goes along a line has no word of its own, and no equation knows that a clock has ticked

- **Wanted:** the `cos` and `sin` of each of 10,344 places to go along a line, one addition each sample, while the damper of its key moves, as `Bank::turn` adds them, and a key whose damper stands to cost what it cost without this.
- **Looked:** `latest`, `delay`, `choose` and `along` at `4495145`, and the module. There is no ramp, and no truth that says that a clock has ticked. The delayed sum can stand on the clock of the samples, with a truth for each key that changes when a piece of its way begins. With the `delay` kept while nothing moves, it gives the bits of the Rust. The compiled circuit then copies each factor into a row of its own at every sample, also while nothing moves, and [every state without a bend is dearer](strings.md#what-it-takes). A small circuit shows it. It has 256 places of 8 keys, and `moving` and `heard` are truths of each key, `along` its places:

  ```rust
  let factor = p.feedback(delay(0.0_f32), |walked| {
      let factor = choose(moving, walked + slope, from);
      (choose(moving, factor, walked), factor)
  });
  p.feedback(delay(0.0_f32), |turned| {
      let turn = choose(heard, turned * factor + 1.0, 0.0);
      (turn, turn.sums(&whose))
  })
  ```

  With no key moving or heard, a sample makes 130 stores of vectors and 64 loads. With `let factor = from;` it makes 66 and none: the 64 more are `from` copied into `factor`. *Law:* with `moving` false everywhere, the circuit makes the loads and stores of the one with `factor = from`.
- **Did:** the sum stands on the clock `Tuning`, which the caller ticks at every sample while a damper, a bend or a finger moves (`strings::written::Tick`). A tick that brings the same numbers as the last one cannot be told from a new one, so a truth for each key, `piece`, changes its value each time a piece of its way begins, and the circuit compares it with its value at the tick before. Each tick also copies the `touch`, which only a finger's place changes, the `bridge` and the hammers, which did not change. A bend of all that does not pause ticks at every sample, and [the circuit is then late](strings.md#what-it-takes) in many blocks. A clock for the walk alone would leave those numbers out of the tick, and [entry 71](#71-a-value-that-one-clock-delays-and-another-reads-is-kept-twice) says why it was not taken.
- **Would serve:** a number on a clock that is `from + slope` added once for each tick of another clock since it was given, and that costs nothing where `slope` is zero; a truth that is true at the first tick after a tick of the input; a tick that copies only the numbers that are others; and, for a walk on the clock of the samples, a value that under a truth's answer is another row read from that row and not copied. *Law:* the number gives the bits of the delayed sum `feedback(delay(0), |x| if ticked then from + slope else x + slope)`.

### 69. A module that is not the compiler's cannot write what a circuit takes

- **Wanted:** the module that gives the numbers on the audio thread, `examples/tuner.rs`, to lay them out as the circuit takes them.
- **Looked:** `circuits::wasm::Compiled::write` at `4495145`. It is a method of the whole compiled circuit, which such a module does not have; where each row begins is in its `Record`.
- **Did:** `examples/circuit/record.rs` writes the rows itself, from the places that the page passes in, and `examples/circuit/main.rs` checks it against `write` on numbers in which no row is all zeros.
- **Would serve:** the places of the rows as a value of their own, which can be sent to another module and writes there: `Layout<T>::write(&T::Value, &mut [u8])`. *Law:* it gives the bytes of `Compiled::write`.

### 70. A value that is read once a run is written at every sample

- **Wanted:** `sounds` of `strings::written::struck`, a truth for each of the 88 keys, as it is after the last sample before the `Tuner` is asked again, for that is all that is read.
- **Looked:** `circuits` and `circuits::wasm` at `4495145`. Each value that a circuit gives out is written at every sample of a run.
- **Did:** the circuit writes 352 bytes of truths at every sample, 45 kB a block of 128 samples, and `web/string/player.ts` hands the last record to the caller.
- **Would serve:** an output that a run writes once, after its last sample. *Law:* it is the last record of the same output written at every sample.

## The keys that play the strings

### 44. A press at the release counts one finger

- **Wanted:** "Undo" and the choice pressed by one hand while the other holds a note.
- **Looked:** `Go::Press(When::Down, …)` counts every finger that lands. `When::Release` and `Go::Act` are the browser's click, which it makes for the first finger alone.
- **Did:** nothing. The disc, "Stop", "Lower" and "Higher" act when the finger comes down, so they work beside a held note. "Undo", the choice and "Use a MIDI keyboard" do nothing until the hand that plays is lifted.
- **Would serve:** a press at the release that is made of the pointer's events, for each finger, as the one at the landing is.
- **Served** by Prosopon #285: a button that acts when the finger leaves is pressed by any finger, and looks pressed while one is on it.

### 45. A part that is played by many fingers at once

- **Wanted:** keys on the page where each finger has a place of its own from landing to lifting, with where it is meanwhile.
- **Looked:** `Go` and `Handler`: a press has no end and no place. The kit's own drags, `pull.ts` and `tiles.ts`, follow one pointer.
- **Did:** `hands.ts`: the pointers' events beside the framework, by the attribute `data-note` that the program draws. The light of a key is an attribute that the script sets on an element of the program's, and the program must not name it.
- **Would serve:** a region that gives its fingers, `Fingers(fn(Finger) -> Msg)` with an identity, a place in the region and a moment, and an end that always comes. An instrument, a drawing and a game need the same.
- **Served** by Prosopon #285: `fingers` in `press.ts` gives each finger from its landing to its one end, and `Listener::Fingers` gives a program the same. `hands.ts` uses the first, and its own book of pointers is gone. It still sets the light of a key.

### 46. The ring of the focus names a button that Space does not press

- **Wanted:** "Higher" pressed with the mouse, then letters, and Space for the disc.
- **Looked:** `theirs` in `web/src/prosopon/press.ts`. Space goes to the disc, because the mouse and not the keyboard gave "Higher" its focus. The browser draws its ring around "Higher" at the first letter all the same.
- **Did:** nothing. Space presses the disc, and the ring stands around "Higher" until something else is pressed. It is so with
  `components::Offers` of #268 too: looked at again in the browser with a mouse, then a letter, then Space.
- **Would serve:** no ring from the kit where a key that a button names would not go to the element with the focus.
- **Served** by Prosopon #285: on a page that hears keys, a button that a mouse or a finger gave the focus gets no ring when a key is typed.

## The page of one string

The circuit of a string is read here as text, as a diagram and as a module. `circuits` gives the text and the module. The names of the values and the calls, which a diagram needs, are read
from `circuits::Definition`, which came with this page.

### 53. A compiled circuit takes and gives bytes, and its type is known

- **Wanted:** to write what goes into `Compiled` at a tick, and to know which of the numbers that come out is which.
- **Looked:** `circuits::wasm::Record` has for each row its kind and the place where it begins. `Circuit<F>` knows the types of the inputs and the outputs, and gives them to nobody as values.
- **Did:** `strings::record`, 81 lines: a trait `Flat` for numbers, arrays and tuples, and a function that writes one by a `Record`. Its order of the rows is the order that the circuit happens to have, and only the law of the samples holds the two together.
- **Would serve:** `Compiled<F>`, and on its clocks `write(&F::In::Value, &mut [u8])` and `read(&[u8]) -> F::Out::Value`, made by the same trait that makes the layers.
- **Served** by Prosopon #260: `Compiled<S, F>` has `write` and `read`, and each row of a `Record` says its `Lane`. `strings::record` is deleted.

### 54. What stays inside a call cannot be seen

- **Wanted:** the signal of each named value of `hammer` when a person opens it.
- **Looked:** `Compiled::kept` says where each delay stands, at every depth. A named value inside a call is a local variable, and gone at the end of the tick.
- **Did:** a value inside a call has its name and its words in the diagram, and no signal, unless it goes in or comes out.
- **Would serve:** `Circuit::compile_with(names)`, which gives the same outputs and after them each named value at the path of its call, with the path in the `Record`. A page then plays the bare module on the audio thread and that one for the eye.
  *Law:* the outputs that both have are the same bits.
- **Served** by Prosopon #262: `Circuit::opened` gives the circuit with those values as outputs after its own, and `Inside`, which says at each depth of the calls which output is which value. The page plays it for the pictures.

### 55. An equation can be read as a text only

- **Wanted:** the equations set as mathematics, or at least cut at an operator when a line is too long for a phone.
- **Looked:** `Display` of a circuit gives its text for a font of fixed width. It decides itself which layers are written into which line and where a parenthesis stands, and tells nobody.
- **Did:** the text as it is, cut at its line ends. A long line is wrapped by the browser, at a space where there is one, and goes on further in. What `delay`, `sum` or `x[n]` mean is a list of words in the page, which says those that the text contains.
- **Would serve:** `Definition::lines() -> Vec<Equation>`, a tree with names, numbers, operators and calls, of which `Display` is one fold. `typeset` could be another, and the words for the signs that a circuit uses a third.

### 56. A diagram has no layout

- **Wanted:** boxes and wires at places where few wires cross, at 390 pixels and at 1,280.
- **Looked:** `scene` draws at places that it is given. `viewtree` and `components` stack. `crates/flooper/examples/wiring.rs` asks Graphviz, outside the page.
- **Did:** the boxes stand one below another in the order of the circuit, and the wires run in tracks beside them: at the left those that are heard at once, at the right those through a delay. `string_page::wires` gives each wire the first track that is free. This is no layout, and a person who follows a long wire
  has to follow it with a finger.
- **Would serve:** in `scene`, `layered(boxes: &[Size], wires: &[(usize, usize)], width) -> (Vec<Place>, Vec<Path>)`, a pure function that breaks no line of its own and that both a page and a window can call.

### 57. A canvas is drawn at each frame

- **Wanted:** some fifty small pictures that change while a string sounds, for three seconds after a press, and then stand still.
- **Looked:** `canvas.parts` calls its function at each frame, for each canvas, as long as the page is open, also where the canvas is not on the screen. What it draws are rectangles; a picture with a colour for each pixel is a rectangle for each.
- **Did:** the page has a canvas of its own, `web/string/pixels.ts`. It takes the pixels from the page's program, and paints only when the program names another version, or with another size or colour. The curves and the wires still use `canvas.parts`. A canvas that is far from the screen has no height, so nothing is drawn for it.
  With `canvas.parts` the page's thread worked 1.8 s to 2.4 s of the 3 s of a stroke, and with this 0.3 s to 0.7 s.
- **Would serve:** in `prosopon/canvas`, a source that says which version of its picture stands, so that the same version is not painted again; a canvas off the screen that is not asked; and `pixels` beside the rectangles, bytes of colour with a width.
- **Served** by Prosopon #281 in part: a canvas picture is drawn again only when something it read has changed, and one far from the screen is not asked. The lines
  of the page read the stroke from a `canvas.cell`. With the string silent, 3 s in a window of 390 by 844 took 0 draws of the lines and wires where they took 540 and 1,440. `pixels.ts` stands, with a frame loop of its own: the canvas draws
  rectangles and no bytes of colour.

### 58. A definition does not say where it has a value

- **Wanted:** no picture of a value inside `ln` or `power` at a sample where the number that goes in is not above zero.
- **Looked:** the doc comments in `circuits::numbers`. `ln` and `power` have a value "where it is a normal number above 0", and `Circuit::opened` gives any number elsewhere. Neither `Definition` nor `Inside` says so as a value.
- **Did:** a list of the two names, `["ln", "power"]`, in `string_page::signal`. It is right only while no other definition that the key calls has such a limit. The key calls `trim`, `hammer`, `power`, `ln` and `exp`, and of these only `ln` and `power` have one; no law checks that.
- **Would serve:** an output of the opened circuit for each definition with a limit, a truth that says whether it has a value there, and `Inside::defined() -> Option<Id>` that names it. *Law:* where it is true, the values are those of the definition.

### 59. Two maps do not make a third

- **Wanted:** the partials of a string and the strings of a key as two maps, and from them the map of the partials of a key. The bridge hears the partials of each string,
  weighted by that string, and then the strings of each key. The hammer hears all partials of its key in one sum.
- **Looked:** `circuits::Spans` at `e856a624`. It has `new`, `whole`, `run` and `owner`, and nothing that takes a second map.
- **Did:** a third `Spans::new` with the lengths added up by hand, in the one constructor of `strings::written::Stringing`, which keeps the three maps to itself. `new` checks that all lengths together are the partials there are. It cannot check that a key of the third map ends where a string
  of the first does, so a wrong third map compiles.
- **Would serve:** `Spans<MANY, MIDDLE>::then(name, &Spans<MIDDLE, FEW>) -> Spans<MANY, FEW>`, which cannot fail. *Law:* `a.then(name, &b).owner(place) == b.owner(a.owner(place))` for every place.

### 60. The first press on a page can do nothing

- **Wanted:** a press on "Hard" at `/string/` to strike as soon as the button is there.
- **Looked:** `web/src/prosopon/stay.ts` at `e856a624` drops a `pointerdown`, and its click, on a control that came or moved less than 500 ms before, because the finger was aimed at what stood there before.
  `still.ts` gives the first look at a page no look before it, so everything on the first page counts as new, although nothing stood there that a finger could have been aimed at.
- **Did:** nothing. I pressed "Hard" on the built page at twelve moments from 0 to 700 ms after its audio node was made, twice each. By mouse and by touch the presses up to 400 ms after it gave no stroke, 20 of 24 each, and those at 500 and 700 ms did.
  By keyboard all 24 gave one, since `stay.ts` keeps those. A press that is dropped does not reach the page's program, so nothing here could tell the person.
- **Would serve:** nothing stood there before the first drawing of the document, so `stay.since` gives negative infinity for what that drawing puts there, and for nothing else. A page that another page of the same document opens, and one that comes back, also have a first look,
  but there something else stood under the finger. I read this in the code and did not try it.
  *Law:* a press on the first page of a document counts at once, and a press on a page that took another's place counts after 500 ms.
- **Served** by Prosopon #264: nothing is new until a control has stood in the document, so the first drawing takes a press at once. A scene on each page presses as soon as the button is there.
  A press right after a move inside a page is still dropped, and a person can meet that: at `/string/`, a box pressed within half a second of opening another or of going back; at `/`, a key within half a second of choosing "Strings".
  "Softly", "Firmly" and "Hard" stay where they are, and take it at once.
  A page that loads itself again, as the looper does when another tab keeps a loop before this one has sounded, takes a press at once too, though the finger may have been aimed at what stood there before.

### 61. A run looks up its owner's value for every four places

- **Wanted:** the two loops over the 10,344 partials of all 88 keys to take less time, with the same bits.
- **Looked:** the module that `Circuit::compile` makes at `e856a624`, as WebAssembly text. Every partial of a string hears the same number of its hammer, `kick.along(string)`, and every partial of a key the same number of the bridge, `push.along(key)`. The loop over the places works out whose they are and loads
  that number again for every four places. The same loops in C, which look it up once for each run, gave the same bits and took 6.2 µs a sample in place of 8.9; 1.6 µs of the 2.7 came from this alone.
- **Did:** nothing here; the looper does not play the circuit. As a trial I moved the look-ups to the beginning of each run by hand in the module's text. It gave the same bits in all four states of [`strings.md`](strings.md#what-it-takes), was 108 bytes shorter, and took 6.9 µs in place of 7.4 in V8 and 8.5 in place of 9.4 in wasmtime.
- **Would serve:** a loop over places that reads a row through `along` stops at the end of each run, as the loop of a sum over runs does already, and reads the owner's value once there. *Law:* the module gives the bits of `run`, which is the law that the compiler has.
- **Served** by Prosopon #263: what belongs to an owner is read once for a run.

### 62. A loop reads a run that nobody hears

- **Wanted:** a key that does not sound to take no time, so that the circuit of all 88 keys has room at rest and while a few keys sound. The equations say it with `if sounds then … else 0`, as section 4 of `docs/circuit-language.md` advises.
- **Looked:** the module that `Circuit::compile` makes at `e856a624`, and `wasm/order.rs` and `wasm/block.rs`. The compiler tests a side of a choice for every eight places, after the loop has loaded all rows that it hears. A truth of a key that is read `along` its partials becomes a row of 10,344 truths. A delay writes its row at every tick, also when the value is the one that it holds.
  So the `if` saves arithmetic, and the row passes in each sample go from 10 to 19: 13 to 17 µs a sample in place of 9, in all four states of [`strings.md`](strings.md#which-key-sounds).
- **Did:** nothing here; the looper plays its Rust. As a trial I compiled the circuit with the truth of each key and without the `if`s, and changed that module's text by hand to do what they say. Each of the two loops over the partials asks the truth of the key once, at the beginning of a run, and goes to the run's end when it is false. When it was true a tick before, the two delays of that run are set to zero first. It gave the samples of the circuit with the `if`s, but for the sign of a zero, which I did not compare, and took 1.7 µs at rest and 3.2 with ten keys held and the others damped.
- **Would serve:** section 4 of that document says when a place can be left out: when what wakes it is 0 and each delay gets its first value again. This asks it for a run at a time. A loop over places in runs goes past a run when everything that it works out there is `if t then … else c`, with `t` a truth of the run's owner read through `along`, and `c` a constant. It asks `t` before it reads any row. A sum over the run is then the sum of `c`, which the compiler works out, with the sign of its zero. A delay that takes such a value, and whose first value is `c`, is written in the first tick in which `t` is false and in none after it, so the module remembers one truth for each run.
  It is the same place in the loop at which [entry 61](#61-a-run-looks-up-its-owners-value-for-every-four-places) would look up the owner's value. The compiler has to see that a call such as `trim` gives `c` for `c`; in the trial I saw that myself. The language stays as it is.
  *Law:* the module gives the bits of `run`, which is the law that the compiler has.
  *Another use:* a synthesizer with 64 voices of 32 partials, of which four sound; a mixer whose muted tracks are runs of filters.
- **Served** by Prosopon #263: a loop over places in runs goes past a run when its owner's truth is false and all that it leaves there is constant or heard by nobody. The circuit of all keys does so, and took 1.0 µs at rest where it took 8.4.

### 63. A loop over strings keeps two loops over partials apart

- **Wanted:** the circuit of all 88 keys to go over its 10,344 places for partials once in each sample. Two steps of it run over the places. Between them `kick`, a row of the 236 strings, is worked out, and the second step reads it.
- **Looked:** the module that `Circuit::compile` makes at `2ccf1256`, and `wasm/order.rs`. The compiler puts loops of the same length together in the order in which the layers were made. `kick` hears only the sample before, so it could be worked out before both. It was named after the first step, and the module then had two loops over the places.
- **Did:** named `kick` first. A comment there says why, because the equations mean the same in either order.
- **Would serve:** before the compiler puts loops together, it moves a layer as early as what it hears allows, when that lets two loops of the same length stand side by side. *Law:* the module gives the bits of `run`, which is the law that the compiler has. The order of layers that do not hear each other changes no value.

### 64. A test of how small a number is takes four instructions and four constants

- **Wanted:** `trim`, which makes a partial zero when `x < a` and `x > -a`, to cost little. With all 88 keys open it took 5.1 µs a sample of 13.4 in Chromium while it ran at every sample. Since [entry 65](#65-work-that-is-wanted-now-and-then-is-done-at-every-sample) was served it runs once in 512 samples while a key sounds, so the circuit of all keys gains little from this now.
- **Looked:** the module that `Circuit::compile` makes at `2ccf1256`, as WebAssembly text. For each four numbers it compares twice, with a constant each, and chooses twice, with a zero each, all written inside the loop over the places.
- **Did:** nothing here. By hand in the module's text I wrote the two comparisons as one of `f32x4.abs x`, and in another trial read the two constants from mutable globals. Each gave the bits of the circuit in Node. In Chromium they took 2.05 and 2.4 µs off, and together 3.0. Reading the constants from globals gained nothing in Node 22. Writing the choices with zero as `v128.and` and `v128.andnot` gained nothing.
- **Would serve:** the compiler writes `x < a` and `x > -a` of one `x` as `abs(x) < a`, and a constant in a loop so that the engine reads it and does not make it. *Law:* `x < a ∧ x > −a ⟺ |x| < a`, for every `x`, NaN too; the module gives the bits of `run`.

### 65. Work that is wanted now and then is done at every sample

- **Wanted:** what the looper's Rust does once in 512 samples, `trim` and the energy of a key, and what it does only while a hammer flies, the sum that the hammer reads, to take no time otherwise. In Chromium `trim` takes 5.1 µs a sample of 13.4, the energy 1.7 and that sum 1.2.
- **Looked:** `wasm/order.rs` and `wasm/block.rs` at `2ccf1256`, and the module. A run is gone past only when all that is worked out in it is chosen by its owner's truth, so one sum among other work is worked out for every run, and a truth of the whole instrument that guards `trim` must be read `each`, a row of 10,344 truths.
- **Did:** nothing here. By hand in the module's text I counted the samples in a global and put `trim` inside an `if`, asked once for eight places. It gave the bits of the circuit in Node. In Chromium, two runs: 8.63 µs where the circuit took 13.67 and 13.52, and 27 and 22 late blocks where it had 587 and 309. The same as a counter in the equations gave the same bits and took 11.1 and 11.2 µs where the circuit takes 13.3 and 13.4; in Node 13.1 where it takes 10.5. For the energy and the sum I only took the part out of the equations.
- **Would serve:** a side of a choice by a truth of the whole, or of a run's owner, costs one test where it is false, and a sum whose terms are all chosen so is not walked. *Law:* `sums(if t.along(s) then x else 0, s) == if t then sums(x, s) else 0`.
- **Served** by Prosopon #267: a compiled loop asks a truth of the whole circuit once, and has its code for each answer. `strings::written::struck` counts to 512 and calls `trim` with that truth. With ten keys held and all open the circuit took 6.7 and 6.5 µs a sample in Chromium, where it took 10.1 ([`strings.md`](strings.md#what-it-takes)). The energy was still worked out at every sample, by choice; since a key that sounds moves until a look finds it still, it is heard only when a sample is due, and the same choice leaves it out ([`strings.md`](strings.md#which-key-sounds)). Leaving out the sum that the hammer reads gained nothing in a trial.

### 71. A value that one clock delays and another reads is kept twice

- **Wanted:** each factor that the walk of [entry 68](#68-a-number-that-goes-along-a-line-has-no-word-of-its-own-and-no-equation-knows-that-a-clock-has-ticked) keeps, in one row that the walk writes and the sample reads.
- **Looked:** the module that `Circuit::compile` makes at `4495145`, as WebAssembly text. The walk keeps each factor in the row of its `delay`, and writes the same bits into a second row, which the sample reads. In the module each `delay` and each crossing of the circuit written out has a row of its own. The reading of which delays are the same (`circuit-language.md`) would part these two, because their clocks differ. This circuit keeps 2 rows for one value:

  ```rust
  type Two = (On<Sound, (), f32>, On<Walk, f32, ()>);
  Circuit::<Two>::new("two", (((), "heard"), ("by", ())), |p, ((), by)| {
      let walked = p.feedback(delay(0.0_f32), |walked| (walked + by, walked + by));
      (latest(0.0).of(walked), ())
  })
  ```

  Feeding the loop back by `latest::<Walk, _, _, _>` keeps 2 rows too. It is the same `delay`, written another way.
- **Did:** nothing here. By hand in the module's text I had the sample read the walk's own rows and took out the writes of the copies. In Node, with all 88 keys bending, a tick of `Tuning` then took 5.6 to 5.8 µs where it took 7.8 to 8.5, and a sample 20.1 to 20.6 µs where it took 22.0 to 22.7. The samples of that state were the same bit for bit.

  I also tried a clock `Walk` for the walk alone. `Tuning` ticks when numbers are given. `Walk` ticks once after each such tick, and before each sample while something moves. Before one sample the order is `Tuning`, `Walk`, sample. The samples of the bend of all were those of `main`, so `latest` means what is needed here. With the factors kept once, a tick of `Walk` took 4.4 to 4.7 µs, against 5.6 to 5.8 for the one clock, and a tick of `Tuning` with other numbers, which `Walk` now follows, 10.2 to 10.9 µs. That is too little for a second clock that each player of the module has to tick, so the circuit keeps one. With one clock and the factors kept twice, that sample took 22.0 to 22.7 µs; with one clock and each kept once, 20.1 to 20.6; with `Walk` and twice, 21.5 to 22.1; with `Walk` and once, 19.3 to 19.9. The factors kept once are a hand edit of the module: the cases of `strings::written` did not run against it, and the audio thread did not play it.
- **Would serve:** one row for a `delay x a` on clock `k` and a `latest x a` that another clock reads from `k`. *Law:* at every tick of every clock, in every order of ticks, the two hold the same bits: `x` before the first tick of `k`, then `a` at its last tick.

### 72. A place whose value stands is written again

- **Wanted:** a tick of `Tuning` in which ten keys bend to cost what ten keys cost, not what 88 cost. In a trial the equations said which keys are `worked`, and the factor of the others was `walked`, the factor of the tick before. Those equations are in pull request 49, at 7594e42, and not in the tree.
- **Looked:** the module that `Circuit::compile` makes at `4495145`, as WebAssembly text. The loop has its code for a run whose key is not `worked`. That code works out no factor, but it loads the one that is kept and stores it again, in the row of the `delay` and in the row that the sample reads ([entry 71](#71-a-value-that-one-clock-delays-and-another-reads-is-kept-twice)). In node a tick took 8.0 to 8.5 µs with no key worked, 8.2 to 8.7 with ten and 8.5 to 9.1 with all 88.
- **Did:** nothing here, and no change of the library is asked for now: no program needs it while the looper plays its Rust. I patched a local copy of the compiler, about 80 lines, which are in pull request 49. With it a tick took 1.5, 2.6 and 5.3 µs, and the cases of `strings::written` gave the bits of the Rust.
- **Would serve:** what delays and crossings keep of one signal, with one first value, stands in one row, and a run in which that signal is its own delay writes nothing there. *Law:* at every tick the module gives the bits of `run`, and keeps what `run` keeps. `laws::opened::of_random_circuits` says it, and it found two faults in my first patches: a value that something reads later in the tick takes the row after the round, so its run cannot be left out.

### 73. A circuit that is changed while it plays is copied by hand

- **Wanted:** the page of one key goes on, in the audio thread and on the page, from the state of one form of the circuit into that of the other.
- **Looked:** `circuits::Change::rows` of 23124ed says which bytes go where. Nothing in the library does the copy in the script that plays a module.
- **Did:** `web/string/player.ts` has `Forms`, which holds a player of each form, and copies the rows between two blocks.
- **Would serve:** a player of the modules of a circuit that changes while it plays. *Law:* at the sample of a change it keeps what `Change::rows` names, begins the rest, and gives from there on the bits of `run` after `becomes`.

### 74. A circuit outlives its driver, and nothing lends it out

- **Wanted:** the sound stays in the Linux program when a sound card or a JACK server goes away, and the next one goes on with it. A driver's callback owns what it captures, and a JACK client whose server died never gives its callback back.
- **Looked:** in `clocked` at `d516dff`, a `Runner` and its circuit are plain values, and the ends of a buffer are for two clocks that both run. Nothing there passes a circuit from one thread to another.
- **Did:** `crates/flooper-linux/src/lent.rs`, 23 lines: a callback borrows the circuit for one block without waiting, and is told when another has it.
- **Would serve:** that type in `clocked`. *Law:* two borrows never overlap, no borrow allocates or waits, and blocks that are run from any threads in turn give the samples of one runner.

## Many circles

### 76. Memory for a part is given while the audio thread runs

- **Wanted:** a circle takes tape as it grows, and gives it back when it is cleared. The audio thread allocates nothing, so another thread has to keep free pieces ready.
- **Looked:** `clocked::pool::Pool<M, N>` and `clocked::keyed` have all their `N` parts from the start. That is right for voices. For tapes it is the memory of the longest circle, times the most circles.
- **Did:** `crates/circles/src/tape.rs` has equal pieces and a list of free ones, for the page to try: it takes all of its memory at the start and gives a piece back when nothing needs it. It has no queue from another thread. [`circles.md`](circles.md) says what the looper needs.
- **Would serve:** a store of equal pieces, with a bounded queue of free ones from a thread that may allocate and another back to it. *Law:* what is read at a place is what was last written there, whichever piece holds it; and a piece belongs to one owner at a time.

### 77. An audio thread and its clock are begun by hand on each page

- **Wanted:** a page starts an audio worklet, learns at which sample of the browser it began, hears when it ends, and knows which sample is heard at a moment.
- **Looked:** Prosopon's `web/` has `canvas`, `effects`, `plain` and `sources` for a page's script, and nothing for sound.
- **Did:** wrote it in `web/circles/sound.ts`, after `web/page/sound.ts`, and parts of it are in `web/string/sound.ts`. The first two already share `web/hands`. Their sound stands twice, because this trial does not touch the looper's; when the looper has many circles, one of them goes.
- **Would serve:** one script beside `canvas` that opens a worklet from a module and gives `heard`, `wake` and `ended`. *Law:* the sample that is heard never goes back, and stands while the browser holds the sound.

### 78. What can be done now, as buttons with their keys

- **Wanted:** many circles, one of them in focus, and a line that names it and has a button for each thing that can be done with it now, with its key on it. Each button keeps its place when others come and go. The arrows move the focus in two directions.
- **Looked:** `Offers`, `Verb` and `Keys` of `components` say what can be done and give each its key, and `Keys::button_as` gives a button of one's own drawing. A `Verb` tells its words to nobody, and a `Row` of `Keys::rows` does not say which verb it is, so a drawing cannot ask for the key of its verb. `bottom_line` is such a line for what is in focus. It is one row, which scrolls where it is short of room: on a phone the name and six actions do not fit, and an action that has to be scrolled to is hidden. It draws its buttons with `Keys::keyed` and `Keys::faced`, which have the key and the words of a verb, and both are `pub(crate)`. The focus of the lists goes up and down in one column.
- **Did:** in `crates/circles-page/src/view.rs`, `Act` has each verb once more with its words and its sign, and `offered` finds the row by the words. `Model::toward` says which circle is beside, above and below, from the number of columns that `web/circles/room.ts` counts by the same rule.
- **Would serve:** `Keys::keyed` and `Keys::faced` for everybody, with a sign beside the words; and a focus in a grid that is given its columns. *Law:* a button is there when its key does something, and both do the same.
- **Also:** a press with a pointer on a button that came less than half a second ago is dropped, by `stay` in Prosopon's `web/`. For "Silence" in the place of "Play" that is right. "Add a layer" that comes when a circle is heard is lost to a fast finger, and nothing tells the page.

### 79. A press cannot say how it crosses to the audio thread

- **Wanted:** a press is a closed sum of presses, some with a circle, a loudness or a part, and the audio thread gets it as bytes.
- **Looked:** `clocked::Crosses` is implemented by hand. `clocked-derive` derives `Part` and `Views`, and no `Crosses`.
- **Did:** `crates/circles/src/crossing.rs` numbers each constructor twice, in a list that departs and a list that arrives.
- **Would serve:** `#[derive(Crosses)]` on a sum of `Crosses` values. *Law:* what arrives is what left, and a number that no constructor has arrives as nothing.

## What this adds to the list of lalia

- **Its 12, a press has no time.** The looper needed two things of a press that its page was not told: when the finger came down, and to act then and not
  at the click, which comes when the finger leaves. A script of 52 lines did both beside the framework. Every instrument, game and drawing needs this.
  **Served** by Prosopon #117, as `Go::Press(When, fn(Moment) -> Msg)`, and the script is deleted. 27 says what is left.
- **Its 20, the list of files for a scene.** `web/harness/` serves it. This repository copies one directory and names no file.
- **Its 8, a button that is quiet.** The looper has one act that is large and two that are beside it.
  **Served** by the quiet `components::button`: "Clear", "Play five clicks", "Lower" and "Higher" are drawn by it, and `flooper.css` has a look for the disc and the two places alone.
- **Its 27, a program's state on the device.** Lalia keeps a thousand short texts. A looper keeps up to eleven megabytes
  for each layer, so the place has to take bytes as well as texts, and must not hold them in the page to do so.
