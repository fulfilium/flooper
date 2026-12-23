# What was missing

This is the list of places where writing this looper needed a guess, a look into a library's source, a piece written by
hand that looks general, or a way around something. It is kept from the first hour, and part 5 of the work puts it in
the order of cost. The revisions are Prosopon `5df9d05` and Prodrome `05eb80f`.

Each entry says what was wanted, where I looked, what I did, and the smallest change that would have served. The chat
[lalia](https://github.com/fulfilium/lalia) keeps [a list of the same form](https://github.com/fulfilium/lalia/blob/main/docs/what-was-missing.md).
What stands there is not repeated here: the last section names its numbers and says what a looper adds.

## Bringing the crate here

Nothing had to be made public. The crate used only public items of `clocked`, `scene` and the Prodrome, and two lines of
its `Cargo.toml` changed. What was missing is around it.

### 1. The flake builds a page for an outside application, and no program

- **Wanted:** `nix build` of a Linux program, built as Prosopon builds its own.
- **Looked:** `docs/DESIGN.md`, "An application outside this repository", and `flake.nix`. `lib` holds `wasmOf` and
  `pageOf`. The build of flooper stands beside them, and uses values that `lib` does not give.
- **Did:** took `crane` as an input that follows Prosopon's, and wrote the build again in this flake.
- **Would serve:** `lib.${system}.programOf { crate, src, buildInputs, libraries }`, where `libraries` are the ones that a
  program opens when it starts.

### 2. The revision of the Prodrome has to be copied by eye

- **Wanted:** the Prodrome that this Prosopon pins, as the rule for applications asks.
- **Looked:** the README, `docs/DESIGN.md`, the flake's outputs. It stands only in Prosopon's `Cargo.toml`.
- **Did:** opened that file and copied the revision. With another one, cargo takes both without a word, and the first sign is
  a type that does not match itself.
- **Would serve:** Prosopon exports the crate (`pub use prodrome` in `prosopon-store`, say), so that an application names one
  revision.

### 3. Each repository writes its own check

- **Wanted:** one command that runs what CI runs.
- **Looked:** Prosopon's `scripts/check.sh` and lalia's.
- **Did:** copied lalia's, which was itself made from Prosopon's, with the steps of the workflow around the matrix. This is
  the third copy.
- **Would serve:** `apps.check` in Prosopon's flake, which reads the matrix of the repository that it is run in.

## The audio thread of a browser

These come from the trial that [`design.md`](design.md) tells of. The looper's audio machine ran in an `AudioWorklet` with no
change and gave the same samples, so what follows is about what stands around a machine.

### 4. A buffer ends where the memory ends

- **Wanted:** the writing end of a `Queue` in the page and its reading end in the worklet.
- **Looked:** `clocked::buffer`, and the machines note, §4, which says that each end moves to its clock's thread. Both ends
  hold one `Arc`. The page and the worklet are two instances of a module, each with its own memory. I built the module
  with shared memory, and the linker refused the standard library of the stable toolchain. `serve.mjs` also does not send the
  two headers that shared memory needs.
- **Did:** in the trial, kept both ends in the worklet's module and wrote messages by hand from the page to one of them.
- **Would serve:** a buffer across a port. The page holds a `Write`, the worklet a `Read`, and the host carries what is between
  them. The law is that a queue, a port and a queue read as one queue, later, and the same for a latest. With it, §8 of the note
  ("a part on another clock becomes a buffer end") is true in a browser.

### 5. No document says how a page meets a clock that is not its own

- **Wanted:** to know who decides, who stamps and who is told when a page has a sound.
- **Looked:** the machines note, §1, §8 and §13. It names the bridge between clocks and says that the browser host is not
  built. `docs/DESIGN.md` has no word on it.
- **Did:** wrote the answer in [`design.md`](design.md), "How a page and a sound meet".
- **Would serve:** that section in Prosopon's documents, once part 2 has shown that it holds.

### 6. A press has no sample

- **Wanted:** the same presses to give the same samples on two drivers.
- **Looked:** the machines note, §4, which proposes `At`, the tick at which a press takes effect, and says that it waits
  for flooper.
- **Did:** in the trial, gave each press at the same block on both sides. In the crate as it is, a press takes effect when it
  is taken out of the queue, so a slow message makes a longer loop.
- **Would serve:** `At<C, T>`: a value with the time of `C` at which it holds, and a queue whose reader takes each value as of
  its time. This is lalia's 12 on another clock: there a press has no instant, here it has no sample.

### 7. A time does not say whose it is

- **Wanted:** to sample a reading of the audio clock at a frame.
- **Looked:** `scene::Time`. It is "a time in seconds from the start of the run", for every clock.
- **Did:** nothing yet. The Linux window has the fault already: it stamps a reading with the time since the first sample
  and samples it at the time since the window was made. The compiler has nothing to object, and the meter and the hand stand
  still between two readings when the window began later.
- **Would serve:** `Time<C>`, made from a tick of `C`, and one way from `Time<A>` to `Time<B>`: a pair of readings of both
  clocks at one moment, which is what a browser's `getOutputTimestamp` gives.

### 8. No law says that a block may be cut anywhere

- **Wanted:** to say in the kit's words why 128 samples at a time are the same as 256.
- **Looked:** `clocked::laws`. Each law steps one tick at a time or runs a whole input. A machine may override `run`, and
  nothing checks that its override ignores where the blocks end.
- **Did:** compared the two outputs in the trial.
- **Would serve:** `laws::blocks_join(make, input, cuts)`: running the parts one after another is running the whole.

### 9. A module for a worklet has another shape than a module for a page

- **Wanted:** a second, small module and a second script.
- **Looked:** `wasmOf` and `pageOf` in `flake.nix`, and `web/tsconfig.json`. `wasmOf` always runs `wasm-bindgen`, which this
  module does not need. `pageOf` bundles `main.ts` alone, and its types do not know `AudioWorkletProcessor`.
- **Did:** in the trial, compiled with cargo and wrote plain JavaScript. The page compiles the module and hands it to the
  worklet, which has no `fetch` and no `TextDecoder`.
- **Would serve:** `pageOf { scripts = [ "main.ts" "worklet.ts" ] }`, and the worklet's few types in the framework.

### 10. A scene has no line at an angle

- **Wanted:** a ring of 180 bars round a button.
- **Looked:** `scene::Item`: a rectangle that stands upright, a layer, or a group. A group turns its rectangle, and is a box on
  the heap with a scene of its own, for each bar in each frame.
- **Did:** nothing yet. The design makes the ring one typeset layer, named by the loop that it draws, and only the hand is a
  group.
- **Would serve:** `Item::Fill` with a `Frame`, as a group has it. The documents could also say that a drawing which changes
  seldom is a layer, whether or not it is text.

## What this adds to the list of lalia

- **Its 8, a button that is quiet.** The looper has one act that is large and two that are beside it. All three would be
  equally strong with `components::button`.
- **Its 27, a program's state on the device.** Lalia keeps a thousand short texts. A looper keeps up to eleven megabytes
  for each layer, so the place has to take bytes as well as texts, and must not hold them in the page to do so.
