// Plays the module of a circuit of numbers with two clocks, a block at a time: on the audio thread for the ear, and on the
// page for the eye. The first clock is that of the samples, and the second ticks once, before them. The player knows one number
// of a record: the sample to hear.

/** What `circuits::wasm::Compiled` says of the module. */
export type Plan = {
  /** How many bytes the circuit remembers. They stand first in the memory. */
  readonly remembers: number
  /** What goes in at the one tick of the second clock. */
  readonly numbers: Uint8Array
  /** Where the blocks of input and output may begin, after the state and the rows that a tick works in. */
  readonly free: number
  /** How many bytes go in and come out at a sample. */
  readonly takes: number
  readonly gives: number
  /** Where in what comes out the sample to hear stands. */
  readonly heard: number
  /** What goes in at a sample where nothing happens. */
  readonly rest: Uint8Array
}

/** The samples of a block, as a browser asks for them. */
export const BLOCK = 128

/** Ticks one clock, with a record for each tick. */
type Ticks = (input: number, output: number, ticks: number) => void

const PAGE = 65536
const aligned = (at: number): number => Math.ceil(at / 16) * 16

export class Player {
  /** What came out at each sample of the last block. */
  readonly given: Uint8Array
  readonly #state: Uint8Array
  readonly #first: Uint8Array
  readonly #samples: Float32Array
  readonly #run: () => void

  constructor(module: WebAssembly.Module, readonly plan: Plan) {
    const exports = new WebAssembly.Instance(module, {}).exports as {
      readonly memory: WebAssembly.Memory
      readonly 0: Ticks
      readonly 1: Ticks
    }
    const input = plan.free
    const output = aligned(input + Math.max(BLOCK * plan.takes, plan.numbers.length))
    const { memory } = exports
    memory.grow(Math.max(0, Math.ceil((output + BLOCK * plan.gives - memory.buffer.byteLength) / PAGE)))
    const { buffer } = memory
    this.#state = new Uint8Array(buffer, 0, plan.remembers)
    this.#first = new Uint8Array(buffer, input, plan.takes)
    this.given = new Uint8Array(buffer, output, BLOCK * plan.gives)
    this.#samples = new Float32Array(buffer, output, (BLOCK * plan.gives) / 4)
    this.#run = () => exports[0](input, output, BLOCK)
    new Uint8Array(buffer, input).set(plan.numbers)
    exports[1](input, output, 1)
    for (let n = 0; n < BLOCK; n++) new Uint8Array(buffer, input + n * plan.takes, plan.takes).set(plan.rest)
  }

  /** What the circuit remembers now. */
  state(): Uint8Array {
    return this.#state.slice()
  }

  from(state: Uint8Array): void {
    this.#state.set(state)
  }

  /** The next block, with `act` at its first sample. */
  block(act: Uint8Array = this.plan.rest): void {
    this.#first.set(act)
    this.#run()
  }

  /** Writes the samples of the last block to `out`. */
  hear(out: Float32Array): void {
    const { heard, gives } = this.plan
    for (let n = 0; n < BLOCK; n++) out[n] = this.#samples[(n * gives + heard) / 4]!
  }
}
