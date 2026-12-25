// The strings of `crates/strings` in Chromium: the same samples of the hard performance as on this machine, bit for bit, and
// how long each block took. Then the same through the looper, which adds what it hears to a loop. `scripts/scene.sh strings` prints it.

import assert from "node:assert/strict"
import { built } from "./built"

const { address, page, scene } = await built("strings")

type Run = { readonly samples: number; readonly differ: number; readonly loud: number; readonly modes: number; readonly times: readonly number[] }

const spread = (times: readonly number[]): string => {
  const sorted = [...times].sort((a, b) => a - b)
  const [median, most, worst] = [0.5, 0.999, 1].map(part => sorted[Math.floor((sorted.length - 1) * part)]?.toFixed(0))
  return `median ${median} us, 99.9th ${most} us, worst ${worst} us, of 2667 us`
}

const mean = (times: readonly number[]): number => times.reduce((sum, time) => sum + time, 0) / times.length

scene("the strings make the same samples in the browser", async () => {
  await page.navigate(address)
  const runs = await page.evaluate<readonly Run[]>(`(async () => {
    const want = new Uint32Array(await (await fetch("strings/hard.bits")).arrayBuffer())
    const module = await WebAssembly.compileStreaming(fetch("strings/browser.wasm"))
    const run = async () => {
      const { exports: strings } = await WebAssembly.instantiate(module)
      strings.start()
      const times = []
      let [differ, loud, modes] = [0, 0, 0]
      for (let at = 0; at < want.length; at += 256) {
        const from = performance.now()
        const out = strings.block()
        times.push(1000 * (performance.now() - from))
        modes = Math.max(modes, strings.modes())
        new Uint32Array(strings.memory.buffer, out, 256).forEach((bits, n) => {
          differ += Number(bits !== want[at + n])
          loud += Number(bits !== 0)
        })
      }
      return { samples: want.length, differ, loud, modes, times }
    }
    // The browser compiles the module in haste at first, and again, better, while the first run goes.
    return [await run(), await run(), await run(), await run()]
  })()`)
  for (const [n, { samples, differ, loud, modes, times }] of runs.entries()) {
    console.log(`run ${n + 1}: ${spread(times)}; ${modes} modes at once`)
    assert.equal(samples, 2 * 16 * 48_000)
    assert.ok(loud > samples * 0.99, `${loud} samples sound`)
    assert.equal(differ, 0)
  }
  const least = Math.min(...runs.map(({ times }) => mean(times)))
  console.log(`${least.toFixed(0)} us in the mean of the fastest run, so ${(((runs[0]?.modes ?? 0) * 1333) / least).toFixed(0)} modes fit in half a block`)
  // What the machine did beside the browser is not in all of them.
  const [, ...warm] = runs.map(({ times }) => times)
  console.log(`each block at its best after the first run: ${spread(warm[0]!.map((_, n) => Math.min(...warm.map(times => times[n]!))))}`)
  const pooled = await page.evaluate<number>(`(async () => {
    const { instance: { exports: strings } } = await WebAssembly.instantiateStreaming(fetch("strings/browser.wasm"))
    const [blocks, times] = [100, []]
    for (let n = 0; n < 10; n++) {
      const from = performance.now()
      const modes = strings.pooled(blocks)
      times.push((performance.now() - from) * 1e6 / (modes * blocks * 128))
    }
    return Math.min(...times)
  })()`)
  console.log(`through Pool, a mode takes ${pooled.toFixed(2)} ns for a sample`)
})

const ORDER = `
    const order = (at, press) => {
      const bytes = new DataView(new ArrayBuffer(13))
      bytes.setBigUint64(0, BigInt(at), true)
      bytes.setUint8(8, press)
      bytes.setUint32(9, 0xffffffff, true)
      return new Uint8Array(bytes.buffer)
    }
    const [RECORD, OVERDUB, PLAY] = [0, 2, 3]`

type Together = { readonly times: readonly number[]; readonly loud: number }

// The module of the audio thread, on the page's own thread, for a page cannot measure the other. A loop of two seconds is recorded from the
// strings, and a layer goes over it to the end. The decisions arrive a tenth of a second late.
scene("the looper and the strings together", async () => {
  await page.navigate(address)
  const runs = await page.evaluate<readonly Together[]>(`(async () => {
    const said = await (await fetch("stepped/hard.json")).json()
    const blocks = Map.groupBy(said, ([block]) => block)
    const module = await WebAssembly.compileStreaming(fetch("worklet.wasm"))
    ${ORDER}
    const orders = new Map([[100, RECORD], [850, PLAY], [900, OVERDUB]])
    const run = async () => {
      const { exports: looper } = await WebAssembly.instantiate(module)
      if (looper.open(48000, 0n) === 0) throw new Error("no such rate")
      const samples = new Float32Array(looper.memory.buffer, looper.samples(), 128)
      const message = new Uint8Array(looper.memory.buffer, looper.message(), 13)
      const [times, loud] = [[], []]
      for (let block = 0; block < 16 * 375; block++) {
        const [told, press] = [blocks.get(block) ?? [], orders.get(block - 38)]
        samples.fill(0.01)
        const from = performance.now()
        for (const [, bytes] of told) {
          message.set(bytes)
          if (looper.hear() === 0) throw new Error("it was not taken")
        }
        if (press !== undefined) {
          message.set(order((block - 38) * 128, press))
          if (looper.arrive() === 0) throw new Error("it was no order")
        }
        looper.block()
        times.push(1000 * (performance.now() - from))
        loud.push(samples.some(x => Math.abs(x) > 0.01))
      }
      return { times, loud: loud.filter(loud => loud).length }
    }
    return [await run(), await run(), await run(), await run()]
  })()`)
  for (const [n, { times, loud }] of runs.entries()) {
    console.log(`together, run ${n + 1}: ${spread(times)}`)
    assert.ok(loud > 0.9 * times.length, `${loud} blocks sound`)
  }
  const [, ...warm] = runs.map(({ times }) => times)
  const best = warm[0]!.map((_, n) => Math.min(...warm.map(times => times[n]!)))
  console.log(`together, each block at its best after the first run: ${spread(best)}`)
  const slow = best.map((time, block) => ({ time, block })).sort((a, b) => b.time - a.time)
  console.log(`the slowest: ${slow.slice(0, 8).map(({ time, block }) => `${time.toFixed(0)} us at ${(block / 375).toFixed(2)} s`).join(", ")}`)
})

type Live = { readonly blocks: number; readonly missed: number | null }

// The same on the audio thread, in time, for the fourteen seconds that somebody plays. The browser says how often it had no sound ready.
scene("the looper and the strings in time", async () => {
  await page.navigate(address)
  await page.click(".foot")
  const live = await page.evaluate<Live>(`(async () => {
    ${ORDER}
    const said = await (await fetch("stepped/hard.json")).json()
    const context = new AudioContext({ sampleRate: 48000, latencyHint: "interactive" })
    await context.audioWorklet.addModule("worklet.js")
    await context.resume()
    const module = await WebAssembly.compileStreaming(fetch("worklet.wasm"))
    const looper = new AudioWorkletNode(context, "looper", { processorOptions: { module }, outputChannelCount: [1] })
    let broke = false
    // The browser's sample at which the looper's clock began.
    const origin = new Promise(began => (looper.port.onmessage = ({ data }) => began(data)))
    looper.onprocessorerror = () => (broke = true)
    looper.connect(context.destination)
    const started = await origin
    const now = () => Math.round(context.currentTime * 48000) - started
    const press = number => looper.port.postMessage(order(now(), number))
    const orders = [[1, RECORD], [3, PLAY], [3.2, OVERDUB]]
    const [began, before] = [context.currentTime + 0.1, context.playbackStats?.underrunEvents]
    for (let at = 0; at < said.length; await new Promise(passed => setTimeout(passed, 4))) {
      if (broke) throw new Error("the audio thread ended")
      const told = []
      for (; at < said.length && began + said[at][0] * 128 / 48000 <= context.currentTime; at++) told.push(...said[at][1])
      while (orders.length > 0 && began + orders[0][0] <= context.currentTime) press(orders.shift()[1])
      if (told.length > 0) looper.port.postMessage({ told: Uint8Array.from(told) })
    }
    const missed = context.playbackStats === undefined ? null : context.playbackStats.underrunEvents - before
    return { blocks: Math.round((context.currentTime - began) * 375), missed }
  })()`)
  console.log(`in time: ${live.missed ?? "nobody counts how many"} times the sound was not ready, in ${live.blocks} blocks`)
})
