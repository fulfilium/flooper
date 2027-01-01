// The works that all 88 keys are timed with: the circuit in the page's own `Player`, the looper's strings and body, and fixed
// sums. The audio thread plays them in `worklet.ts`, and node in `node.ts`.

import { BLOCK, type Hands, Player, type Plan } from "../../string/player"

/** What `all.json` says of all works. */
export type All = {
  /** `rest` and each state's `numbers` are put in by `read`. */
  readonly plan: Omit<Plan, "numbers">
  readonly sounds: number
  readonly rows: readonly number[]
  readonly rate: number
  readonly seconds: number
  readonly speed: number
  readonly states: readonly { readonly name: string; readonly strokes: readonly (readonly [number, number])[]; numbers: Uint8Array }[]
}

/** `all` as the scene's page and node read it, with the numbers of each state, which stand one after another. */
export const read = (all: All, numbers: ArrayBuffer): All => {
  const size = numbers.byteLength / all.states.length
  all.states.forEach((state, n) => (state.numbers = new Uint8Array(numbers, n * size, size)))
  return { ...all, plan: { ...all.plan, rest: new Uint8Array(all.plan.takes) } }
}

export const median = (some: readonly number[]): number => [...some].sort((a, b) => a - b)[some.length >> 1] ?? NaN

export type Work =
  /** Each stroke is a sample and the key that is struck there. `tuner.rs` gives the numbers, in the state with this place. */
  | { readonly type: "Circuit"; readonly module: WebAssembly.Module; readonly plan: Plan; readonly speed: number; readonly strokes: readonly (readonly [number, number])[]; readonly tuner: WebAssembly.Module; readonly rows: readonly number[]; readonly sounds: number; readonly state: number }
  /** `looper.rs`, in the state with this place in `State::ALL`. */
  | { readonly type: "Looper"; readonly module: WebAssembly.Module; readonly state: number }
  /** The same sums at each sample. Where they take long, the machine did something else meanwhile. */
  | { readonly type: "Sums"; readonly each: number }

/** The circuit in the state with this place. */
export const circuit = (all: All, state: number, module: WebAssembly.Module, tuner: WebAssembly.Module): Work => {
  const { numbers, strokes } = all.states[state]!
  const { speed, rows, sounds } = all
  return { type: "Circuit", module, plan: { ...all.plan, numbers }, speed, strokes, tuner, rows, sounds, state }
}

/** Makes the block with this number. */
export type Block = (out: Float32Array, number: number) => void

export const begun = (work: Work): Block => {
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

