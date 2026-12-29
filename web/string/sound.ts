// The sound of the page, and the same circuit once more for what is drawn: it starts from what the audio thread remembered
// before a stroke and goes as far as the stroke was heard.

import { BLOCK, Player, type Plan } from "./player"
import { type Greatest, Played } from "./string.js"
import type { Heard, Options } from "./worklet"

export namespace sound {
  export type Sound = {
    readonly played: Played
    /** Strikes as a keyboard with this velocity. It comes when the audio thread is awake and has the stroke. */
    readonly strike: (velocity: number) => Promise<void>
    /** Gives `told` the greatest values of the last stroke whenever they change. */
    readonly tell: (told: (greatest: readonly Greatest[]) => void) => void
    /** A browser wakes a sound only in a press. */
    readonly wake: () => void
    /** Comes when the audio thread ends by itself. */
    readonly ended: Promise<unknown>
  }

  // For how many seconds a stroke is drawn: `signal::WINDOWS`.
  const DRAWN = 3

  /** Makes the sound ready. It sleeps until the first press. */
  export const open = async (): Promise<Sound | "NoSound" | "NoCircuit"> => {
    let context: AudioContext
    try {
      context = new AudioContext({ latencyHint: "interactive" })
      if (context.audioWorklet === undefined) return "NoSound"
    } catch {
      return "NoSound"
    }
    const { sampleRate: rate } = context
    const played = new Played(rate)
    const plan: Plan = { state: played.state(), takes: played.takes(), gives: played.gives(), heard: played.heard(), rest: played.rest() }
    const [module] = await Promise.all([
      WebAssembly.compile(played.module()).catch(() => null),
      context.audioWorklet.addModule(new URL("./worklet.js", import.meta.url)),
    ])
    if (module === null) return "NoCircuit"
    const node = new AudioWorkletNode(context, "circuit", {
      processorOptions: { module, plan } satisfies Options,
      numberOfInputs: 0,
      outputChannelCount: [1],
    })
    // Chromium 154 tells this handler, and tells no listener that is added.
    const ended = new Promise(end => (node.onprocessorerror = end))
    node.connect(context.destination)

    const again = new Player(module, plan)
    let stroke: { readonly heard: Heard; blocks: number } | null = null
    let tell = (_: readonly Greatest[]): void => {}
    let said = ""
    node.port.onmessage = ({ data }: MessageEvent<Heard>) => {
      stroke = { heard: data, blocks: 0 }
      again.from(data.state)
      played.begin(data.act)
    }
    const follow = (): void => {
      requestAnimationFrame(follow)
      if (stroke === null) return
      const now = (context.currentTime - (context.outputLatency || context.baseLatency || 0)) * rate - stroke.heard.frame
      const upto = Math.min(now, DRAWN * rate)
      if (stroke.blocks * BLOCK >= upto) return
      for (; stroke.blocks * BLOCK < upto; stroke.blocks++) {
        again.block(stroke.blocks === 0 ? stroke.heard.act : undefined)
        played.hear(again.given)
      }
      const greatest = played.greatest()
      if (greatest !== said) tell(JSON.parse(greatest) as readonly Greatest[])
      said = greatest
    }
    requestAnimationFrame(follow)

    let next: Uint8Array | null = null
    return {
      played,
      strike: async velocity => {
        next = played.stroke(velocity)
        // Chromium may leave out some blocks just after the first, so a stroke goes to a thread that runs. While a call has
        // the sound of the phone there is none, and a stroke is lost.
        await context.resume().catch(() => {})
        if (next !== null && context.state === "running") node.port.postMessage(next)
        next = null
      },
      tell: told => (tell = told),
      wake: () => {
        if (context.state !== "running") context.resume().catch(() => {})
      },
      ended,
    }
  }
}
export default sound
