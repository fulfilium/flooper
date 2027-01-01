// The audio thread: a block of the circuit for each block of sound. A message to it is what goes in at one sample, or the number
// of the form of the circuit that plays from then on. It answers with the first sample that heard it, and to a stroke with what
// the circuit remembered before.

import { type Form, Forms, type Plan } from "./player"

declare const currentFrame: number
declare class AudioWorkletProcessor {
  readonly port: MessagePort
}
declare function registerProcessor(name: string, processor: new (options: { readonly processorOptions: Options }) => AudioWorkletProcessor): void

/** `eye` is the plan of the module that the page draws from, which also gives the values inside the calls. */
export type Options = { readonly forms: readonly Form[]; readonly eye: Plan }
/** A stroke, or a number: another form. */
export type Act = Uint8Array | number
export type Struck = { readonly type: "Struck"; readonly frame: number; readonly form: number; readonly state: Uint8Array; readonly act: Uint8Array }
export type Changed = { readonly type: "Changed"; readonly frame: number; readonly form: number }

registerProcessor(
  "circuit",
  class extends AudioWorkletProcessor {
    readonly #forms: Forms
    readonly #acts: Act[] = []

    constructor({ processorOptions: { forms } }: { readonly processorOptions: Options }) {
      super()
      this.#forms = new Forms(forms)
      this.port.onmessage = ({ data }: MessageEvent<Act>) => this.#acts.push(data)
    }

    process(_: unknown, [[out]]: readonly [readonly [Float32Array]]): boolean {
      // The changes before the next stroke are made before this block, and the stroke falls at its first sample.
      let stroke: Uint8Array | undefined
      while (stroke === undefined && this.#acts[0] !== undefined) {
        const act = this.#acts.shift()!
        if (typeof act === "number") {
          this.#forms.change(act)
          this.port.postMessage({ type: "Changed", frame: currentFrame, form: act } satisfies Changed)
        } else {
          stroke = act
          const { form, player } = this.#forms
          this.port.postMessage({ type: "Struck", frame: currentFrame, form, state: player.state(), act } satisfies Struck)
        }
      }
      const { player } = this.#forms
      player.block(stroke)
      player.hear(out)
      return true
    }
  },
)
