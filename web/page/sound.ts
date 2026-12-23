// The browser's side of the sound: the microphone, the audio clock, and the port to the worklet.

import { Heard } from "./flooper.js"

export namespace sound {
  /** What the audio thread answers a decision with. */
  export type Report = { readonly reading: readonly number[]; readonly missed: number | null }

  export type Sound = {
    /** The rate, the wall time of sample 0, and the sample heard now. */
    readonly begun: { readonly rate: number; readonly began: number; readonly heard: number }
    readonly heard: (moment: number) => number
    /** Posts a decision; the answer comes when the audio thread has taken it, and is the permission for another. */
    readonly send: (decision: readonly number[]) => Promise<Report>
    /** Comes when the audio thread ends by itself, which may be at once. */
    readonly ended: Promise<unknown>
  }

  // The browser counts how often it had no sound ready; not every browser does.
  type Counting = { readonly playbackStats?: { readonly underrunEvents: number } }

  /** Asks for the microphone, and starts the audio thread with it. Call it in a press: a browser lets no page sound before. */
  export const open = async (): Promise<Sound> => {
    // The rate is the browser's own: not every browser joins a microphone to a clock of another rate.
    const context: AudioContext & Counting = new AudioContext({ latencyHint: "interactive" })
    const { sampleRate: rate } = context
    const file = (name: string): URL => new URL(`./${name}`, import.meta.url)
    const microphone = navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false } })
    // Nothing listens on after the sound has ended.
    const close = (): void => {
      void context.close()
      void microphone.then(stream => stream.getTracks().forEach(track => track.stop()), () => {})
    }
    try {
      const [stream, module] = await Promise.all([
        microphone,
        WebAssembly.compileStreaming(fetch(file("worklet.wasm"))),
        context.audioWorklet.addModule(file("worklet.js")),
        context.resume(),
      ])
      const looper = new AudioWorkletNode(context, "looper", {
        processorOptions: { module },
        channelCount: 1,
        channelCountMode: "explicit",
        outputChannelCount: [1],
      })
      // Chromium 154 tells this handler, and tells no listener that is added.
      const ended = new Promise(end => (looper.onprocessorerror = end))
      void ended.then(close)
      context.createMediaStreamSource(stream).connect(looper).connect(context.destination)
      // The looper's sample 0 is the first that it made, and the browser's clock ran before that.
      const origin = await new Promise<number>((began, never) => {
        looper.port.onmessage = ({ data }: MessageEvent<number>) => began(data)
        void ended.then(never)
      })
      const waiting: ((report: Report) => void)[] = []
      looper.port.onmessage = ({ data }: MessageEvent<{ readonly back: number; readonly reading: Uint8Array }>) => {
        const report = { reading: [...data.reading], missed: context.playbackStats?.underrunEvents ?? null }
        for (const answer of waiting.splice(0, data.back)) answer(report)
      }

      const map = new Heard(rate)
      // The sample that left the speaker, and when. Where the browser does not say, it is the one made now, less the time
      // that the way to the speaker takes.
      const sample = (time: number): number => time * rate - origin
      const said = (): readonly [number, number] => {
        const { contextTime = 0, performanceTime = 0 } = context.getOutputTimestamp()
        if (performanceTime > 0) return [sample(contextTime), performanceTime]
        return [sample(context.currentTime - (context.outputLatency || context.baseLatency || 0)), performance.now()]
      }
      const heard = (moment: number): number => map.at(...said(), sample(context.currentTime), moment)
      return {
        begun: { rate, began: Math.round(Date.now() - (sample(context.currentTime) / rate) * 1000), heard: heard(performance.now()) },
        heard,
        send: decision =>
          new Promise(answer => {
            waiting.push(answer)
            looper.port.postMessage(Uint8Array.from(decision))
          }),
        ended,
      }
    } catch (refused) {
      close()
      throw refused
    }
  }
}
export default sound
