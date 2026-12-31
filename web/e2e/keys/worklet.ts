// The audio thread of `web/e2e/keys.test.ts`: it plays one of three works and times each block. An audio thread has no fine
// clock of its own, so it reads one that a worker writes into shared memory.

import { BLOCK, type Hands, Player, type Plan } from "../../string/player"

declare const currentFrame: number
declare class AudioWorkletProcessor {
  readonly port: MessagePort
}
declare function registerProcessor(name: string, processor: new (options: { readonly processorOptions: Options }) => AudioWorkletProcessor): void

type Work =
  /** Each stroke is a sample and the key that is struck there. `tuner.rs` gives the numbers, in the state with this place. */
  | { readonly type: "Circuit"; readonly module: WebAssembly.Module; readonly plan: Plan; readonly speed: number; readonly strokes: readonly (readonly [number, number])[]; readonly tuner: WebAssembly.Module; readonly rows: readonly number[]; readonly sounds: number; readonly state: number }
  /** `looper.rs`, in the state with this place in `State::ALL`. */
  | { readonly type: "Looper"; readonly module: WebAssembly.Module; readonly state: number }
  /** The same sums at each sample. Where they take long, the machine did something else meanwhile. */
  | { readonly type: "Sums"; readonly each: number }

type Options = { readonly work: Work; readonly blocks: number; readonly clock: SharedArrayBuffer }

/** Makes the block with this number. */
type Block = (out: Float32Array, number: number) => void

const begun = (work: Work): Block => {
  switch (work.type) {
    case "Circuit": {
      const { module, plan, speed, strokes, rows, sounds, state } = work
      const player = new Player(module, plan)
      const tuner = new WebAssembly.Instance(work.tuner, {}).exports as {
        readonly memory: WebAssembly.Memory
        readonly begin: (state: number, size: number) => void
        readonly row: (n: number, at: number) => void
        readonly numbers: () => number
        readonly sounded: () => number
        readonly next: (most: number) => number
      }
      tuner.begin(state, plan.numbers.length)
      rows.forEach((at, n) => tuner.row(n, at))
      const laid = new Uint8Array(tuner.memory.buffer, tuner.numbers(), plan.numbers.length)
      // A word for each of the 88 keys, which stands after the sample to hear.
      const sounded = new Uint8Array(tuner.memory.buffer, tuner.sounded(), 88 * 4)
      const hands: Hands = (most, numbers, gave) => {
        sounded.set(gave.subarray(sounds, sounds + sounded.length))
        const told = tuner.next(most)
        const samples = told >> 2
        if ((told & 3) === 2) numbers.set(laid)
        return (told & 3) === 0 ? samples : -samples
      }
      // A `Player` strikes at the first sample of a block.
      const acts = new Map<number, Float64Array>()
      for (const [sample, key] of strokes) {
        const block = Math.floor(sample / BLOCK)
        const speeds = acts.get(block) ?? new Float64Array(plan.takes / 8)
        speeds[key] = speed
        acts.set(block, speeds)
      }
      return (out, number) => {
        const speeds = acts.get(number)
        player.block(speeds === undefined ? undefined : new Uint8Array(speeds.buffer), hands)
        player.hear(out)
      }
    }
    case "Looper": {
      const looper = new WebAssembly.Instance(work.module, {}).exports as { readonly begin: (state: number) => void; readonly block: () => number }
      looper.begin(work.state)
      return out => void out.fill(looper.block())
    }
    case "Sums":
      return out => {
        let sum = 1
        for (let n = 0; n < BLOCK * work.each; n++) sum = sum * 0.999999 + 1e-6
        out.fill(sum * 1e-3)
      }
  }
}

registerProcessor(
  "keys",
  class extends AudioWorkletProcessor {
    readonly #block: Block
    readonly #now: () => number
    readonly #times: Float32Array
    #number = 0
    #next: number | null = null
    #missing = 0

    constructor({ processorOptions: { work, blocks, clock } }: { readonly processorOptions: Options }) {
      super()
      const micros = new Int32Array(clock)
      this.#now = () => Atomics.load(micros, 0)
      this.#times = new Float32Array(blocks)
      this.#block = begun(work)
    }

    process(_: unknown, [[out]]: readonly [readonly [Float32Array]]): boolean {
      if (this.#next !== null) this.#missing += (currentFrame - this.#next) / BLOCK
      this.#next = currentFrame + BLOCK
      const from = this.#now()
      this.#block(out, this.#number)
      this.#times[this.#number++] = this.#now() - from
      if (this.#number < this.#times.length) return true
      this.port.postMessage({ times: this.#times, missing: this.#missing })
      return false
    }
  },
)
