// Plays the module of a circuit of numbers with two clocks, a block at a time: on the audio thread for the ear, and on the
// page for the eye. The first clock is that of the samples, and the second ticks before the first of them, and then whenever the
// caller says. The player knows one number of a record: the sample to hear.

/** What `circuits::wasm::Compiled` says of the module. */
export type Plan = {
  /** How many bytes the circuit remembers. They stand first in the memory. */
  readonly remembers: number
  /** What goes in at the tick of the second clock before the first sample. */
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

/**
 * What goes from the state of one form of a circuit into that of another: where it stands in the one and in the other, and
 * how many bytes it has.
 */
export type Rows = readonly (readonly [from: number, to: number, length: number])[]

/** A form of the circuit: its module, and what goes into its state from each form that it takes the place of. */
export type Form = { readonly module: WebAssembly.Module; readonly plan: Plan; readonly after: readonly Rows[] }

/** The players of some forms of one circuit, of which one plays at a time. Each is made before the first sample. */
export class Forms {
  readonly #players: readonly Player[]
  readonly #goes: readonly (readonly (() => void)[])[]
  #now = 0

  constructor(forms: readonly Form[]) {
    const players = forms.map(({ module, plan }) => new Player(module, plan))
    this.#players = players
    this.#goes = forms.map(({ after }, form) => after.map((rows, old) => players[form]!.after(players[old]!, rows)))
  }

  /** The number of the form that plays. */
  get form(): number {
    return this.#now
  }

  get player(): Player {
    return this.#players[this.#now]!
  }

  /** This form goes on from what the one that plays remembers. */
  change(form: number): void {
    if (form !== this.#now) this.#goes[form]![this.#now]!()
    this.#now = form
  }

  /** This form plays from `state` on. */
  from(form: number, state: Uint8Array): void {
    this.#now = form
    this.player.from(state)
  }
}

/** The samples of a block, as a browser asks for them. */
export const BLOCK = 128

/**
 * Says how many of the next samples, at most `most`, come before the second clock can tick again: below zero if it ticks
 * before the first of them, and then `numbers` holds what goes in. `gave` is what came out at the sample before, all zero
 * before the first.
 */
export type Hands = (most: number, numbers: Uint8Array, gave: Uint8Array) => number

const still: Hands = most => most

/** Ticks one clock, with a record for each tick. */
type Ticks = (input: number, output: number, ticks: number) => void

const PAGE = 65536
const aligned = (at: number): number => Math.ceil(at / 16) * 16

export class Player {
  /** What came out at each sample of the last block. */
  readonly given: Uint8Array
  readonly #state: Uint8Array
  /** What it remembered before its first sample. */
  readonly #begins: Uint8Array
  readonly #first: Uint8Array
  readonly #samples: Float32Array
  readonly #numbers: Uint8Array
  readonly #run: (from: number, samples: number) => void
  readonly #tune: () => void

  constructor(module: WebAssembly.Module, readonly plan: Plan) {
    const exports = new WebAssembly.Instance(module, {}).exports as {
      readonly memory: WebAssembly.Memory
      readonly 0: Ticks
      readonly 1: Ticks
    }
    const input = plan.free
    const output = aligned(input + BLOCK * plan.takes)
    // The numbers stand apart from the samples, which a tick in the middle of a block must not change.
    const tuning = aligned(output + BLOCK * plan.gives)
    const { memory } = exports
    memory.grow(Math.max(0, Math.ceil((tuning + plan.numbers.length - memory.buffer.byteLength) / PAGE)))
    const { buffer } = memory
    this.#state = new Uint8Array(buffer, 0, plan.remembers)
    this.#first = new Uint8Array(buffer, input, plan.takes)
    this.given = new Uint8Array(buffer, output, BLOCK * plan.gives)
    this.#samples = new Float32Array(buffer, output, (BLOCK * plan.gives) / 4)
    this.#numbers = new Uint8Array(buffer, tuning, plan.numbers.length)
    this.#run = (from, samples) => exports[0](input + from * plan.takes, output + from * plan.gives, samples)
    this.#tune = () => exports[1](tuning, output, 1)
    this.#numbers.set(plan.numbers)
    this.#tune()
    this.#begins = this.#state.slice()
    for (let n = 0; n < BLOCK; n++) new Uint8Array(buffer, input + n * plan.takes, plan.takes).set(plan.rest)
  }

  /** What the circuit remembers now. */
  state(): Uint8Array {
    return this.#state.slice()
  }

  from(state: Uint8Array): void {
    this.#state.set(state)
  }

  /**
   * What makes this player go on from `old`, which plays another form of the circuit: each of the `rows` of its state goes
   * here, and the rest begins. It is called between two blocks, and it copies and does nothing else.
   */
  after(old: Player, rows: Rows): () => void {
    const kept = rows.map(([from, to, length]) => ({ to: this.#state.subarray(to, to + length), from: old.#state.subarray(from, from + length) }))
    return () => {
      this.#state.set(this.#begins)
      for (let n = 0; n < kept.length; n++) kept[n]!.to.set(kept[n]!.from)
    }
  }

  /** The next block, with `act` at its first sample, and the numbers that the `hands` give. */
  block(act: Uint8Array = this.plan.rest, hands: Hands = still): void {
    this.#first.set(act)
    for (let from = 0; from < BLOCK; ) {
      const last = (from || BLOCK) - 1
      const gave = this.given.subarray(last * this.plan.gives, (last + 1) * this.plan.gives)
      const told = hands(BLOCK - from, this.#numbers, gave)
      if (told < 0) this.#tune()
      const samples = Math.abs(told)
      this.#run(from, samples)
      from += samples
    }
  }

  /** Writes the samples of the last block to `out`. */
  hear(out: Float32Array): void {
    const { heard, gives } = this.plan
    for (let n = 0; n < BLOCK; n++) out[n] = this.#samples[(n * gives + heard) / 4]!
  }
}
