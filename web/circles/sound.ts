// The browser's side of the sound: the audio clock, the microphone and the port to the worklet.

import type { Heard, Listens } from "./circles.js"
import { microphone } from "./lack"

export namespace sound {
  /** How loud the tape is from its share of this number on. */
  export type Levels = { readonly first: number; readonly levels: Float32Array }

  export type Sound = {
    readonly press: (pressed: Uint8Array) => void
    /** What the hands do on the strings. */
    readonly tell: (told: Uint8Array) => void
    /** Hears the person's microphone in place of the strings. Call it in a press: the browser asks. `gone` is called when it is unplugged. Where the strings were chosen or the sound was closed meanwhile, nothing listens, and the program does not ask for the answer. */
    readonly listen: (gone: () => void) => Promise<Listens>
    /** Hears the strings again. */
    readonly strings: () => void
    /** What is heard now, and when by the wall clock. */
    readonly heard: () => Heard
    /** The sample that is heard at a time of the page, in milliseconds. */
    readonly at: (moment: number) => number
    readonly close: () => void
    /** Comes when the audio thread ends by itself. */
    readonly ended: Promise<unknown>
  }

  // The circles are made for this rate, `circles::RATE`.
  const RATE = 48_000

  const file = (name: string): URL => new URL(`./${name}`, import.meta.url)

  // It is fetched while the person looks at the page, so that the first press has to wait for the browser's sound alone.
  const module = WebAssembly.compileStreaming(fetch(file("worklet.wasm")))
  // Who opens the sound is told when it fails.
  module.catch(() => {})

  // The one that was opened last. A touch is a press to a browser only when the finger goes up, which can be before the sound is there.
  let latest: AudioContext | null = null

  /** Lets the sound go on that the browser held. Call it in a press. */
  export const wake = (): void => void (latest?.state === "suspended" && latest.resume())

  /** Starts the audio thread with a start of `circles::start`. A browser lets no page sound before a press. */
  export const open = async (start: number, played: (levels: Levels) => void): Promise<Sound> => {
    const context = (latest = new AudioContext({ latencyHint: "interactive", sampleRate: RATE }))
    await Promise.all([context.audioWorklet.addModule(file("worklet.js")), context.resume()])
    const circles = new AudioWorkletNode(context, "circles", {
      processorOptions: { module: await module, start },
      channelCount: 1,
      channelCountMode: "explicit",
      outputChannelCount: [1],
    })
    const ended = new Promise(end => (circles.onprocessorerror = end))
    void ended.then(() => context.close())
    circles.connect(context.destination)
    const origin = await new Promise<number>((began, never) => {
      circles.port.onmessage = ({ data }: MessageEvent<number>) => began(data)
      void ended.then(never)
    })
    circles.port.onmessage = ({ data }: MessageEvent<Levels>) => played(data)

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

    // The microphone that is heard, and the last time that one was asked for, until something else is chosen.
    let heard: MediaStreamAudioSourceNode | null = null
    let asked: object | null = null
    const end = (stream: MediaStream): void => stream.getTracks().forEach(track => track.stop())
    const leave = (): void => {
      asked = null
      heard?.disconnect()
      if (heard !== null) end(heard.mediaStream)
      heard = null
    }
    // Firefox joins no microphone to a clock of another rate.
    const join = (stream: MediaStream): MediaStreamAudioSourceNode | null => {
      try {
        return context.createMediaStreamSource(stream)
      } catch {
        return null
      }
    }
    return {
      press: pressed => circles.port.postMessage({ pressed }),
      tell: told => circles.port.postMessage({ told }),
      listen: async gone => {
        leave()
        const asking = (asked = {})
        const stream = await microphone()
        if (asked !== asking) {
          if (typeof stream !== "string") end(stream)
          return { type: "Listens" }
        }
        if (typeof stream === "string") return { type: "Lacks", lack: stream }
        heard = join(stream)
        if (heard === null) {
          end(stream)
          return { type: "Lacks", lack: "Apart" }
        }
        heard.connect(circles)
        stream.getAudioTracks()[0]!.addEventListener("ended", gone)
        // A person plays to what they hear, and what they play then comes in with what is made later: by the way to the speaker,
        // and by that from the microphone.
        const out = context.currentTime - (at(performance.now()) + origin) / RATE
        const { latency = 0 } = stream.getAudioTracks()[0]!.getSettings() as MediaTrackSettings & { readonly latency?: number }
        circles.port.postMessage({ late: Math.round((out + latency) * RATE) })
        return { type: "Listens" }
      },
      strings: () => {
        leave()
        circles.port.postMessage({ late: null })
      },
      heard: () => ({ sample: at(performance.now()), ms: Date.now() }),
      at,
      close: () => {
        leave()
        void context.close()
      },
      ended,
    }
  }
}

export default sound
