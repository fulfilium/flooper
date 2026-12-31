// How long the audio thread of a browser takes for a block of all 88 keys: the circuit in the page's own `Player`, and
// beside it the looper's strings and body, in turns for ROUNDS rounds. `scripts/scene.sh keys` prints it; CI does not run it.

import { BLOCK } from "../string/player"
import { built } from "./built"

const { address, page, scene } = await built("keys", ["--autoplay-policy=no-user-gesture-required"])

const ROUNDS = Number(process.env["ROUNDS"] ?? 5)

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

/** The times in the order of their size. */
const sorted = (some: readonly number[]): readonly number[] => [...some].sort((a, b) => a - b)
const median = (some: readonly number[]): number => sorted(some)[some.length >> 1] ?? 0
/** The time of a block, in microseconds a sample. */
const each = (time: number): string => (time / BLOCK).toFixed(2)

/** What all turns of one work took. The browser compiles the module anew while it first plays, so the first second of each turn stands apart. */
const print = ({ rate }: All, name: string, turns: readonly Timed[]): void => {
  /** The time that a block lasts, in microseconds. */
  const lasts = (BLOCK / rate) * 1e6
  const second = rate / BLOCK
  const times = turns.flatMap(turn => turn.times)
  const later = turns.map(turn => turn.times.slice(second))
  const over = (part: number): number => times.filter(time => time > part * lasts).length
  const slowest = (some: readonly number[]): string => each(some.reduce((most, time) => Math.max(most, time), 0))
  console.log(
    `${name}: ${each(median(later.flat()))} us a sample (turns: ${later.map(turn => each(median(turn))).join(" ")}); the slowest block ${slowest(turns.flatMap(turn => turn.times.slice(0, second)))} in a first second and ${slowest(later.flat())} after it; of ${times.length} blocks ${over(0.5)} took more than half their time and ${over(1)} more than all; ${turns.reduce((missing, turn) => missing + turn.missing, 0)} were left out`,
  )
}

const module = (name: string): string => `await WebAssembly.compileStreaming(fetch("${name}.wasm"))`
const sums = `async () => ({ type: "Sums", each: 1050 })`

scene("each in turn", async () => {
  await page.navigate(`${address}keys/`)
  await page.evaluate(`navigator.serviceWorker.register("isolated.js").then(() => navigator.serviceWorker.ready)`)
  await page.navigate(`${address}keys/`)
  await page.waitFor("crossOriginIsolated")
  await page.evaluate(`(async () => { window.all = await (await fetch("all.json")).json(); const numbers = await (await fetch("all.numbers")).arrayBuffer(); const size = numbers.byteLength / all.states.length; all.states.forEach((state, n) => (state.numbers = new Uint8Array(numbers, n * size, size))); all.plan.rest = new Uint8Array(all.plan.takes) })()`)
  const all = await page.evaluate<All>("(({ rate, seconds, states }) => ({ rate, seconds, states: states.map(({ name }) => ({ name })) }))(all)")
  // The states and, in each, the looper and the circuit take turns, so a machine that slows down slows all of them.
  const works = [
    { name: "the same sums", work: sums },
    ...all.states.flatMap(({ name }, state) => [
      { name: `the looper's strings and body, ${name}`, work: `async () => ({ type: "Looper", module: ${module("looper")}, state: ${state} })` },
      { name: `the circuit, ${name}`, work: `async () => ({ type: "Circuit", module: ${module("all")}, plan: { ...all.plan, numbers: all.states[${state}].numbers }, speed: all.speed, strokes: all.states[${state}].strokes, tuner: ${module("tuner")}, rows: all.rows, sounds: all.sounds, state: ${state} })` },
    ]),
  ].map(work => ({ ...work, turns: [] as Timed[] }))
  for (let round = 0; round < ROUNDS; round++) for (const { work, turns } of works) turns.push(await timed(all, work))
  for (const { name, turns } of works) print(all, name, turns)
})
