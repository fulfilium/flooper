// The audio thread: a block of the circuit for each block of sound. A message to it is what goes in at one sample. It
// answers with the first sample that heard it, and with what the circuit remembered before.

import { Player, type Plan } from "./player"

declare const currentFrame: number
declare class AudioWorkletProcessor {
  readonly port: MessagePort
}
declare function registerProcessor(name: string, processor: new (options: { readonly processorOptions: Options }) => AudioWorkletProcessor): void

/** `eye` is the plan of the module that the page draws from, which also gives the values inside the calls. */
export type Options = { readonly module: WebAssembly.Module; readonly plan: Plan; readonly eye: Plan }
export type Heard = { readonly frame: number; readonly state: Uint8Array; readonly act: Uint8Array }

registerProcessor(
  "circuit",
  class extends AudioWorkletProcessor {
    readonly #player: Player
    readonly #acts: Uint8Array[] = []

    constructor({ processorOptions: { module, plan } }: { readonly processorOptions: Options }) {
      super()
      this.#player = new Player(module, plan)
      this.port.onmessage = ({ data }: MessageEvent<Uint8Array>) => this.#acts.push(data)
    }

    process(_: unknown, [[out]]: readonly [readonly [Float32Array]]): boolean {
      const act = this.#acts.shift()
      if (act !== undefined) this.port.postMessage({ frame: currentFrame, state: this.#player.state(), act } satisfies Heard)
      this.#player.block(act)
      this.#player.hear(out)
      return true
    }
  },
)
