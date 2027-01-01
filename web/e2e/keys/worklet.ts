// The audio thread of `web/e2e/keys.test.ts`: it plays one of the works of `works.ts` and times each block. An audio thread has no fine
// clock of its own, so it reads one that a worker writes into shared memory.

import { BLOCK } from "../../string/player"
import { type Block, begun, type Work } from "./works"

declare const currentFrame: number
declare class AudioWorkletProcessor {
  readonly port: MessagePort
}
declare function registerProcessor(name: string, processor: new (options: { readonly processorOptions: Options }) => AudioWorkletProcessor): void

type Options = { readonly work: Work; readonly blocks: number; readonly clock: SharedArrayBuffer }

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
