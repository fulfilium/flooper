// The strings of `crates/strings` in Chromium: the same samples of the hard performance as on this machine, bit for bit, and
// how long each block took. `scripts/scene.sh strings` prints it.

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
    // After the header of the file: 32-bit floats, left and right in turn.
    const want = new Uint32Array(await (await fetch("strings/hard.wav")).arrayBuffer(), 44)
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
