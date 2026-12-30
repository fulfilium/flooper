// How long the audio thread of a browser takes for a block of all 88 keys: the circuit in the page's own `Player`, and
// directly before it the looper's strings and body. `scripts/scene.sh keys` prints it, a minute for each; CI does not run it.

import { BLOCK } from "../string/player"
import { built } from "./built"

const { address, page, scene } = await built("keys", ["--autoplay-policy=no-user-gesture-required"])

/** What `all.json` says of all works. */
type All = { readonly rate: number; readonly seconds: number; readonly states: readonly { readonly name: string }[] }
type Timed = { readonly times: readonly number[]; readonly missing: number }

/** `work` is a script that gives what the audio thread shall play. */
const timed = ({ rate, seconds }: All, work: string): Promise<Timed> =>
  page.evaluate<Timed>(
    `(async () => {
      const clock = new SharedArrayBuffer(4)
      const ticking = new Worker(URL.createObjectURL(new Blob(["onmessage = ({ data }) => { const at = new Int32Array(data); postMessage(0); for (;;) Atomics.store(at, 0, performance.now() * 1000) }"])))
      const ticks = new Promise(ready => (ticking.onmessage = ready))
      ticking.postMessage(clock)
      await ticks
      const context = new AudioContext({ sampleRate: ${rate}, latencyHint: "interactive" })
      await context.audioWorklet.addModule("worklet.js")
      const work = await (${work})()
      const node = new AudioWorkletNode(context, "keys", { numberOfInputs: 0, outputChannelCount: [1], processorOptions: { work, blocks: ${Math.floor((seconds * rate) / BLOCK)}, clock } })
      const done = new Promise((ready, broke) => {
        node.port.onmessage = ({ data }) => ready(data)
        node.onprocessorerror = broke
      })
      node.connect(context.destination)
      const { times, missing } = await done
      await context.close()
      ticking.terminate()
      return { times: [...times], missing }
    })()`,
    (seconds + 60) * 1000,
  )

const print = ({ rate }: All, name: string, { times, missing }: Timed): void => {
  const each = (time: number | undefined): string => ((time ?? 0) / BLOCK).toFixed(2)
  const sorted = (some: readonly number[]): readonly number[] => [...some].sort((a, b) => a - b)
  /** The time that a block lasts, in microseconds. */
  const lasts = (BLOCK / rate) * 1e6
  const over = (part: number): number => times.filter(time => time > part * lasts).length
  // The browser compiles the module anew while it first plays.
  const second = rate / BLOCK
  const [early, later] = [sorted(times.slice(0, second)), sorted(times.slice(second))]
  console.log(
    `${name}: ${each(sorted(times)[times.length >> 1])} us a sample; the slowest block ${each(early.at(-1))} in the first second and ${each(later.at(-1))} after it; of ${times.length} blocks ${over(0.5)} took more than half their time and ${over(1)} more than all; ${missing} were left out`,
  )
}

const module = (name: string): string => `await WebAssembly.compileStreaming(fetch("${name}.wasm"))`
const sums = `async () => ({ type: "Sums", each: 1050 })`

scene("a minute of each", async () => {
  await page.navigate(`${address}keys/`)
  await page.evaluate(`navigator.serviceWorker.register("isolated.js").then(() => navigator.serviceWorker.ready)`)
  await page.navigate(`${address}keys/`)
  await page.waitFor("crossOriginIsolated")
  await page.evaluate(`(async () => { window.all = await (await fetch("all.json")).json(); all.plan.numbers = new Uint8Array(await (await fetch("all.numbers")).arrayBuffer()); all.plan.rest = new Uint8Array(all.plan.takes) })()`)
  const all = await page.evaluate<All>("(({ rate, seconds, states }) => ({ rate, seconds, states: states.map(({ name }) => ({ name })) }))(all)")
  const play = async (name: string, work: string): Promise<void> => print(all, name, await timed(all, work))
  await play("the same sums", sums)
  for (const [state, { name }] of all.states.entries()) {
    await play(`the looper's strings and body, ${name}`, `async () => ({ type: "Looper", module: ${module("looper")}, state: ${state} })`)
    await play(`the circuit, ${name}`, `async () => ({ type: "Circuit", module: ${module("all")}, plan: all.plan, speed: all.speed, strokes: all.states[${state}].strokes })`)
  }
  await play("the same sums", sums)
})
