// The browser's side of the sound: the audio clock, the port to the worklet, and the microphone where one is asked for.

import { type Held, type News, Watch } from "./flooper.js"
import type keeping from "./keeping"
import { type Lack, lack } from "./lack"

export namespace sound {
  /** What the audio thread answers an order with. */
  export type Report = { readonly popped: number; readonly reading: readonly number[]; readonly missed: number | null }

  export type Sound = {
    /** The rate, the wall time of sample 0, the sample heard now, and how many samples late the microphone is. */
    readonly begun: { readonly rate: number; readonly began: number; readonly heard: number; readonly late: number }
    readonly heard: (moment: number) => number
    /** Posts an order; the answer comes when the audio thread has taken it, and is the permission for another. */
    readonly send: (order: Uint8Array) => Promise<Report>
    /** Gives what is news to `told`. */
    readonly tell: (told: (news: News) => void) => void
    /** Keeps how many samples late this device is for the next time, and answers whether the browser did. */
    readonly keep: (late: number) => boolean
    /** The ring that follows the sound. */
    readonly watch: Watch
    readonly piece: keeping.Piece
    /** Joins a microphone to the sound that runs, and answers which sample is heard then, and how many samples late it is. */
    readonly join: () => Promise<{ readonly heard: number; readonly late: number } | Lack>
    /** Gives the strings what the hands say. */
    readonly play: (told: Uint8Array) => void
    /** Whether the browser lets the sound run. */
    readonly runs: () => boolean
    /** Goes on where the browser held the sound. */
    readonly wake: () => void
    /** Comes when the audio thread ends by itself, which may be at once. */
    readonly ended: Promise<unknown>
  }

  // The browser counts how often it had no sound ready; not every browser does.
  type Counting = { readonly playbackStats?: { readonly underrunEvents: number } }

  // What the audio thread says: that it has taken orders or was asked how it goes, and a piece of the tapes, if they lie still.
  type Told = { readonly popped: number; readonly asked: boolean; readonly reading: Uint8Array }
  type Piece = { readonly begun: number; readonly samples: Uint8Array | null }

  // How late this device is, in seconds, from one visit to the next. A browser may keep nothing for a page, and throws then:
  // it holds until the page is closed.
  const LATE = "flooper-late"
  let measured: number | null = null
  const remembered = (): number | null => {
    if (measured !== null) return measured
    try {
      const late = localStorage.getItem(LATE)
      return late === null ? null : Number(late)
    } catch {
      return null
    }
  }

  const keep = (late: number): boolean => {
    measured = late
    try {
      localStorage.setItem(LATE, String(late))
      return true
    } catch {
      return false
    }
  }

  // How long the page waits before it asks again for a piece of the tapes that are still written, in milliseconds.
  const AGAIN = 100

  /** Asks for the person's microphone, as it is: what makes a voice clear spoils an instrument. */
  export const microphone = (): Promise<MediaStream | Lack> =>
    navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false } }).catch(lack)

  /** Starts the audio thread with what `listen` gives, `microphone` or nothing, on the loop that was kept, whose ring is in `watch`. Where `listen` lacks it, that is the answer. Call it in a press: a browser lets no page sound before. */
  export const open = async <L extends Lack>(listen: () => Promise<MediaStream | L | null>, kept?: { readonly held: Held; readonly watch: Watch }): Promise<Sound | L> => {
    // The rate is that of the loop, which would sound higher or lower at another. For a new one it is the browser's own: not
    // every browser joins a microphone to a clock of another rate.
    const rated = kept === undefined ? {} : { sampleRate: kept.held.rate }
    const context: AudioContext & Counting = new AudioContext({ latencyHint: "interactive", ...rated })
    const { sampleRate: rate } = context
    const file = (name: string): URL => new URL(`./${name}`, import.meta.url)
    const first = listen()
    const streams: Promise<MediaStream | Lack | null>[] = [first]
    // Nothing listens on after the sound has ended.
    const close = (): void => {
      void context.close()
      for (const stream of streams) void stream.then(stream => stream instanceof MediaStream && stream.getTracks().forEach(track => track.stop()))
    }
    try {
      const [stream, module] = await Promise.all([
        first,
        WebAssembly.compileStreaming(fetch(file("worklet.wasm"))),
        context.audioWorklet.addModule(file("worklet.js")),
        context.resume(),
      ])
      if (typeof stream === "string") {
        close()
        return stream
      }
      const looper = new AudioWorkletNode(context, "looper", {
        processorOptions: { module, ...(kept === undefined ? {} : { kept: { looped: kept.held.looped(), places: kept.held.places(), samples: kept.held.samples() } }) },
        channelCount: 1,
        channelCountMode: "explicit",
        outputChannelCount: [1],
      })
      // Chromium 154 tells this handler, and tells no listener that is added.
      const ended = new Promise(end => (looper.onprocessorerror = end))
      void ended.then(close)
      if (stream !== null) context.createMediaStreamSource(stream).connect(looper)
      looper.connect(context.destination)
      // The looper's sample 0 is the first that it made, and the browser's clock ran before that.
      const origin = await new Promise<number>((began, never) => {
        looper.port.onmessage = ({ data }: MessageEvent<number>) => began(data)
        void ended.then(never)
      })

      const watch = kept?.watch ?? new Watch(rate)
      // The time of the sound that left the speaker, and when. Where the browser does not say, it is what is made now, less the time
      // that the way to the speaker takes.
      const since = (time: number): number => time - origin / rate
      const made = (): number => since(context.currentTime)
      const said = (): readonly [number, number] => {
        const { contextTime = 0, performanceTime = 0 } = context.getOutputTimestamp()
        if (performanceTime > 0) return [since(contextTime), performanceTime]
        return [made() - (context.outputLatency || context.baseLatency || 0), performance.now()]
      }
      const heard = (moment: number): number => watch.at(...said(), made(), moment)

      let tell = (_: News): void => {}
      const waiting: ((report: Report) => void)[] = []
      let answered = 0
      let given = (_: Piece): void => {}
      const piece: keeping.Piece = async (begun, place) => {
        for (;;) {
          const got = await new Promise<Piece>(give => {
            given = give
            looper.port.postMessage(place)
          })
          if (got.begun > begun) return null
          if (got.begun === begun && got.samples !== null) return got.samples
          await new Promise(passed => setTimeout(passed, AGAIN))
        }
      }
      // One question for a reading is out at a time.
      let asked = false
      looper.port.onmessage = ({ data }: MessageEvent<Piece | Told>) => {
        if ("samples" in data) return given(data)
        const missed = context.playbackStats?.underrunEvents
        asked &&= !data.asked
        // The module's count is a wasm number, which has a sign here.
        const popped = data.popped >>> 0
        for (const answer of waiting.splice(0, (popped - answered) >>> 0)) answer({ popped, reading: [...data.reading], missed: missed ?? null })
        answered = popped
        watch.hear(data.reading, missed).forEach(news => tell(JSON.parse(news) as News))
      }
      // How loud it is and what went wrong is asked at each frame, so not while nobody sees the page.
      const ask = (): void => {
        if (!asked) looper.port.postMessage(new Uint8Array())
        asked = true
        requestAnimationFrame(ask)
      }
      requestAnimationFrame(ask)
      context.addEventListener("statechange", () => {
        if (context.state === "suspended" || (context.state as string) === "interrupted")
          tell({ type: "Held", at: heard(performance.now()) })
        if (runs()) tell({ type: "Runs" })
      })
      const runs = (): boolean => context.state === "running"
      // How many samples late what comes in by `stream` is. Until it is measured, that is what the browser says: the way to the
      // speaker, and the way from the microphone.
      const late = (stream: MediaStream | null): number => {
        const [track] = stream?.getAudioTracks() ?? []
        track?.addEventListener("ended", () => tell({ type: "Unplugged" }))
        const { latency = 0 }: MediaTrackSettings & { readonly latency?: number } = track?.getSettings() ?? {}
        return Math.round((remembered() ?? made() - heard(performance.now()) / rate + latency) * rate)
      }
      return {
        begun: { rate, began: Math.round(Date.now() - made() * 1000), heard: heard(performance.now()), late: late(stream) },
        heard,
        send: order => {
          watch.follow(order)
          looper.port.postMessage(order)
          return new Promise(answer => waiting.push(answer))
        },
        piece,
        tell: told => (tell = told),
        keep: late => keep(late / rate),
        watch,
        join: async () => {
          const later = microphone()
          streams.push(later)
          const stream = await later
          if (typeof stream === "string") return stream
          try {
            context.createMediaStreamSource(stream).connect(looper)
          } catch (fault) {
            // This browser does not join a microphone of another rate. Nobody listens to it.
            stream.getTracks().forEach(track => track.stop())
            throw fault
          }
          return { heard: heard(performance.now()), late: late(stream) }
        },
        play: told => looper.port.postMessage({ told }),
        runs,
        wake: () => {
          if (!runs()) void context.resume()
        },
        ended,
      }
    } catch (fault) {
      close()
      throw fault
    }
  }
}
export default sound
