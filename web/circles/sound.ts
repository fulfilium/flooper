// The browser's side of the sound: the audio clock and the port to the worklet.

import type { Heard } from "./circles.js"

export namespace sound {
  export type Sound = {
    readonly press: (pressed: Uint8Array) => void
    /** What is heard now, and when by the wall clock. */
    readonly heard: () => Heard
    /** The sample that is heard at a time of the page, in milliseconds. */
    readonly at: (moment: number) => number
    readonly close: () => void
    /** Goes on where the browser held the sound. */
    readonly wake: () => void
    /** Comes when the audio thread ends by itself. */
    readonly ended: Promise<unknown>
  }

  // The circles are made for this rate, `circles::RATE`.
  const RATE = 48_000

  /** Starts the audio thread with a start of `circles::start`. Call it in a press: a browser lets no page sound before. */
  export const open = async (start: number): Promise<Sound> => {
    const context = new AudioContext({ latencyHint: "interactive", sampleRate: RATE })
    const file = (name: string): URL => new URL(`./${name}`, import.meta.url)
    const [module] = await Promise.all([
      WebAssembly.compileStreaming(fetch(file("worklet.wasm"))),
      context.audioWorklet.addModule(file("worklet.js")),
      context.resume(),
    ])
    const circles = new AudioWorkletNode(context, "circles", { processorOptions: { module, start }, outputChannelCount: [1] })
    const ended = new Promise(end => (circles.onprocessorerror = end))
    void ended.then(() => context.close())
    circles.connect(context.destination)
    const origin = await new Promise<number>((began, never) => {
      circles.port.onmessage = ({ data }: MessageEvent<number>) => began(data)
      void ended.then(never)
    })

    // The time of the sound that left the speaker, and when. Where the browser does not say, it is what is made now, less the
    // time that the way to the speaker takes.
    const said = (): readonly [number, number] => {
      const { contextTime = 0, performanceTime = 0 } = context.getOutputTimestamp()
      if (performanceTime > 0) return [contextTime, performanceTime]
      return [context.currentTime - (context.outputLatency || context.baseLatency || 0), performance.now()]
    }
    const at = (moment: number): number => {
      // While the browser holds the sound, nothing goes on.
      const [time, when] = context.state === "running" ? said() : [context.currentTime, moment]
      return Math.max(0, Math.round((time + (moment - when) / 1000) * RATE - origin))
    }
    return {
      press: pressed => circles.port.postMessage(pressed),
      heard: () => ({ sample: at(performance.now()), ms: Date.now() }),
      at,
      close: () => void context.close(),
      wake: () => void context.resume(),
      ended,
    }
  }
}

export default sound
