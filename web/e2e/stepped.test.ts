// The law of the drivers, and what a person hears of the strings. The browser's audio thread and the stepped driver of `crates/flooper` make the same samples of
// the same microphone and the same decisions, bit for bit, when the decisions arrive late by the same, and when the browser
// leaves out some blocks after the first, as Chromium does.

import assert from "node:assert/strict"
import { built } from "./built"

const { address, page, scene } = await built("stepped")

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

const PLAY = `
  const read = async name => (await fetch("stepped/" + name)).arrayBuffer()
  const microphone = new Float32Array(await read("microphone.f32"))
  // What the looper makes of this microphone when these messages arrive, each before the block that begins at its sample.
  const played = async (microphone, all) => {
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
    for (const { arrives, messages } of all)
      void context.suspend(arrives / 48000).then(async () => {
        let left = messages.length
        const here = new Promise(found => looper.port.addEventListener("message", e => e.data === "here" && --left === 0 && found()))
        looper.port.start()
        for (const message of messages) looper.port.postMessage("told" in message ? { told: Uint8Array.from(message.told) } : Uint8Array.from(message))
        await here
        await context.resume()
      })
    return (await context.startRendering()).getChannelData(0)
  }
  const all = await (await fetch("stepped/messages.json")).json()`

type Compared = { readonly samples: number; readonly differ: number; readonly loud: number }

scene("the worklet and the stepped driver make the same samples", async () => {
  await page.navigate(address)
  const compared = await page.evaluate<Compared>(`(async () => {
    ${PLAY}
    const want = new Uint32Array(await read("out.f32"))
    const out = await played(microphone, all)
    const got = new Uint32Array(out.buffer, out.byteOffset, out.length)
    return { samples: got.length, differ: got.filter((bits, n) => bits !== want[n]).length, loud: out.filter(x => x !== 0).length }
  })()`)
  assert.equal(compared.samples, 960_000)
  assert.ok(compared.loud > 400_000, `${compared.loud} samples sound`)
  assert.equal(compared.differ, 0)
})

type Judged = { readonly first: number; readonly layer: number; readonly undone: number; readonly loud: readonly number[] }

// The strings are played into a loop of 32,000 samples from 8,000 on, and again from 50,000 to 82,000. Then that layer is undone. The microphone
// hears a noise all the while.
scene("what was heard of the strings comes round, and undo takes it out bit for bit", async () => {
  await page.navigate(address)
  const judged = await page.evaluate<Judged>(`(async () => {
    ${PLAY}
    const LEN = 32000
    const [RECORD, OVERDUB, PLAY, UNDO] = [0, 2, 3, 5]
    // The sample, the press, and the strings, which are never late. It arrives two blocks after its sample at least.
    const order = (at, press) => {
      const bytes = new DataView(new ArrayBuffer(13))
      bytes.setBigUint64(0, BigInt(at), true)
      bytes.setUint8(8, press)
      bytes.setUint32(9, 0xffffffff, true)
      return { arrives: Math.ceil(at / 128 + 2) * 128, messages: [[...new Uint8Array(bytes.buffer)]] }
    }
    const says = (block, ...told) => ({ arrives: block * 128, messages: [{ told: [0, ...told] }] })
    const notes = [says(70, 0x91, 60, 100), says(200, 0x81, 60, 64), says(430, 0x92, 67, 110), says(560, 0x82, 67, 64)]
    const presses = [order(8000, RECORD), order(40000, PLAY), order(50000, OVERDUB), order(82000, PLAY), order(120000, UNDO)]
    const room = microphone.subarray(0, 170000)
    const alone = await played(room, notes)
    const out = await played(room, [...notes, ...presses])
    // A sample as the tape holds it.
    const held = n => Math.trunc(alone[n] * 2 ** 23)
    // The sample at which the layer went over a place of the loop.
    const over = place => place < 10000 ? 72000 + place : 40000 + place
    const differ = (from, until, loop) => {
      let differ = 0
      for (let n = from; n < until; n++) {
        const place = (n - 40000) % LEN
        // Where two ends of a recording meet, one fades into the other.
        if (place < 256 || (place >= 10000 && place < 10256)) continue
        if (out[n] !== Math.fround(Math.fround(loop(place) / 2 ** 23) + alone[n])) differ++
      }
      return differ
    }
    const loud = from => alone.subarray(from, from + LEN).filter(x => Math.abs(x) > 0.01).length
    return {
      first: differ(41000, 72000, place => held(8000 + place)),
      layer: differ(83000, 120000, place => held(8000 + place) + held(over(place))),
      undone: differ(121000, 170000, place => held(8000 + place)),
      loud: [loud(8000), loud(50000)],
    }
  })()`)
  assert.ok(Math.min(...judged.loud) > 10_000, `${judged.loud} samples were loud`)
  assert.deepEqual([judged.first, judged.layer, judged.undone], [0, 0, 0])
})
