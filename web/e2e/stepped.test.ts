// The law of the drivers: the browser's audio thread and the stepped driver of `crates/flooper` make the same samples of
// the same microphone and the same decisions, bit for bit, when the decisions arrive late by the same, and when the browser
// leaves out some blocks after the first, as Chromium does.

import assert from "node:assert/strict"
import { serveSite, suite } from "../harness/harness"

const site = process.env["FLOOPER_SITE"]
if (site === undefined) throw new Error("FLOOPER_SITE names no built page: run scripts/scene.sh")
const address = await serveSite(site)
const { page, scene } = await suite("stepped")

// Every message is answered, so that the page knows that the audio thread has it before the sound goes on.
const ANSWERS = `
  const register = globalThis.registerProcessor
  globalThis.registerProcessor = (name, Processor) => register(name, class extends Processor {
    constructor(options) {
      super(options)
      this.port.addEventListener("message", () => this.port.postMessage("here"))
      this.blocks = 0
    }
    process(...block) {
      const left = this.blocks++ in { 1: 0, 2: 0, 3: 0, 4: 0 }
      return left || super.process(...block)
    }
  })`

type Compared = { readonly samples: number; readonly differ: number; readonly loud: number }

scene("the worklet and the stepped driver make the same samples", async () => {
  await page.navigate(address)
  const compared = await page.evaluate<Compared>(`(async () => {
    const read = async name => (await fetch("stepped/" + name)).arrayBuffer()
    const [microphone, want] = [new Float32Array(await read("microphone.f32")), new Uint32Array(await read("out.f32"))]
    const decisions = await (await fetch("stepped/decisions.json")).json()
    const context = new OfflineAudioContext(1, microphone.length, 48000)
    await context.audioWorklet.addModule(URL.createObjectURL(new Blob([${JSON.stringify(ANSWERS)}], { type: "text/javascript" })))
    await context.audioWorklet.addModule("worklet.js")
    const module = await WebAssembly.compileStreaming(fetch("worklet.wasm"))
    const looper = new AudioWorkletNode(context, "looper", { processorOptions: { module }, channelCount: 1, channelCountMode: "explicit" })
    const buffer = context.createBuffer(1, microphone.length, 48000)
    buffer.copyToChannel(microphone, 0)
    const source = Object.assign(context.createBufferSource(), { buffer })
    source.connect(looper).connect(context.destination)
    source.start()
    for (const { arrives, bytes } of decisions)
      void context.suspend(arrives / 48000).then(async () => {
        const here = new Promise(found => looper.port.addEventListener("message", e => e.data === "here" && found()))
        looper.port.start()
        looper.port.postMessage(Uint8Array.from(bytes))
        await here
        await context.resume()
      })
    const out = (await context.startRendering()).getChannelData(0)
    const got = new Uint32Array(out.buffer, out.byteOffset, out.length)
    return { samples: got.length, differ: got.filter((bits, n) => bits !== want[n]).length, loud: out.filter(x => x !== 0).length }
  })()`)
  assert.equal(compared.samples, 960_000)
  assert.ok(compared.loud > 400_000, `${compared.loud} samples sound`)
  assert.equal(compared.differ, 0)
})
