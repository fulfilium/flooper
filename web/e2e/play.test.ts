// The whole way of a loop on the built page, with a file as the microphone: press, record, close, hear it come round, add
// to it, stop, clear, put back. What is heard is read from the output's samples and compared with the microphone's. Then
// each state that a person can meet, pictured, and nothing in it has moved.

import assert from "node:assert/strict"
import { join } from "node:path"
import { SHOTS, serveSite, suite } from "../harness/harness"

const site = process.env["FLOOPER_SITE"]
if (site === undefined) throw new Error("FLOOPER_SITE names no built page: run scripts/scene.sh")
const address = await serveSite(site)
const { page, scene } = await suite("play")

// Beside the looper, on the same clock: what goes into it and what comes out, block by block.
const TAP = `registerProcessor("tap", class extends AudioWorkletProcessor {
  process([[microphone], [out]]) {
    const block = x => x === undefined ? new Float32Array(128) : x.slice()
    if (this.next === undefined) this.port.postMessage(this.next = currentFrame)
    // A block that the browser left out.
    for (; this.next < currentFrame; this.next += 128) this.port.postMessage([block(), block()])
    this.next += 128
    this.port.postMessage([block(microphone), block(out)])
    return true
  }
})`
await page.beforeEveryDocument(`
  const added = AudioWorklet.prototype.addModule
  AudioWorklet.prototype.addModule = async function (url) {
    await added.call(this, URL.createObjectURL(new Blob([${JSON.stringify(TAP)}], { type: "text/javascript" })))
    return added.call(this, url)
  }
  // The sample that is heard when the finger comes down, as the browser's clock counts them.
  addEventListener("pointerdown", e => {
    if (window.sounding === undefined) return
    const { contextTime, performanceTime } = sounding.getOutputTimestamp()
    window.pressed = (contextTime + (e.timeStamp - performanceTime) / 1000) * sounding.sampleRate
  }, true)
  const Clock = AudioContext
  window.AudioContext = class extends Clock {
    constructor(...options) {
      super(...options)
      window.sounding = this
      this.addEventListener("statechange", e => window.unsaid && e.stopImmediatePropagation())
    }
  }
  const connect = AudioNode.prototype.connect
  AudioNode.prototype.connect = function (to, ...rest) {
    if (this instanceof MediaStreamAudioSourceNode) {
      window.track = this.mediaStream.getAudioTracks()[0]
      window.tapped = []
      window.tap = new AudioWorkletNode(this.context, "tap", { numberOfInputs: 2, numberOfOutputs: 0, channelCount: 1, channelCountMode: "explicit" })
      window.tap.port.onmessage = first => {
        window.tapBegan = first.data
        window.tap.port.onmessage = e => window.tapped.push(e.data)
      }
      connect.call(this, window.tap, 0, 0)
    }
    if (to instanceof AudioDestinationNode) {
      connect.call(this, window.tap, 0, 1)
      if (window.air !== undefined) connect.call(this, window.air)
    }
    return connect.call(this, to, ...rest)
  }`)

const says = (words: string): Promise<void> => page.waitFor(`document.body.innerText.includes(${JSON.stringify(words)})`)
// A button that acts when the finger comes down is another one before the finger leaves, so the harness, which looks for the
// click, says that it missed. The finger is put down on it by hand.
const press = async (words: string): Promise<void> => {
  await page.waitFor(`[...document.querySelectorAll("button")].some(button => button.textContent.trim() === ${JSON.stringify(words)})`)
  const at = await page.evaluate<readonly [number, number] | null>(`(() => {
    const button = [...document.querySelectorAll(".now button")].find(button => button.textContent.trim() === ${JSON.stringify(words)})
    if (button === undefined) return null
    const { x, y, width, height } = button.getBoundingClientRect()
    return [x + width / 2, y + height / 2]
  })()`)
  if (at === null) return page.clickText("button", words)
  await page.pointer("Down", at, "Mouse")
  await page.pointer("Up", at, "Mouse")
}
const pass = (ms: number): Promise<void> => page.evaluate(`new Promise(passed => setTimeout(passed, ${ms}))`)

// Where the disc and the places stand, which is the same in every state, so that no finger finds another button.
const PLACES = `JSON.stringify([".disc", ".place", ".place.now", ".corner"].map(part => {
  const { x, y, width, height } = document.querySelector(part).getBoundingClientRect()
  return [x, y + scrollY, width, height].map(Math.round)
}))`
let places: string | null = null
const picture = async (name: string): Promise<void> => {
  const now = await page.evaluate<string>(PLACES)
  places ??= now
  assert.equal(now, places, `${name}: a part has moved`)
  await page.screenshot(join(SHOTS, `${name}.png`))
}

// The same state at night, on a small phone, on a phone on its side, and wide. Nothing is cut off at the sides.
const elsewhere = async (): Promise<void> => {
  await page.colorScheme("dark")
  await page.screenshot(join(SHOTS, "dark.png"))
  await page.colorScheme(null)
  for (const [name, width, height] of [["small", 320, 568], ["side", 844, 390], ["wide", 1280, 800]] as const) {
    await page.viewport(width, height)
    await pass(100)
    await page.screenshot(join(SHOTS, `${name}.png`))
    assert.ok(await page.evaluate(`document.documentElement.scrollWidth <= ${width}`), `${name}: the page is wider than the window`)
    assert.ok(await page.evaluate(`document.querySelector(".place.now button").getBoundingClientRect().bottom <= ${height}`), `${name}: "Stop" is out of reach`)
  }
  await page.viewport(390, 844)
  await pass(100)
}

type Heard = {
  readonly rate: number
  readonly length: number
  readonly late: number
  readonly closed: number
  readonly laterTurns: number
  readonly wrong: number
}

const TAPPED = `
  const join = side => { const all = new Float32Array(128 * tapped.length); tapped.forEach((pair, n) => all.set(pair[side], 128 * n)); return all }
  // The tape keeps the microphone in steps of 24 bits.
  const [microphone, out] = [join(0).map(x => Math.trunc(x * 2 ** 23) / 2 ** 23), join(1)]
  const RAMP = 256`

// A loop of a length, on a device that is late, gives at sample n of its k-th turn what the microphone gave k lengths
// before, and so much after. The noise never repeats, so both can be read off the first turn and the second. In the first
// places of a turn its two ends fade into each other.
const LISTEN = `(() => {${TAPPED}
  const first = out.findIndex(x => x !== 0) + RAMP
  const back = from => {
    const agrees = back => { for (let n = from; n < from + 600; n++) if (out[n] !== microphone[n - back]) return false; return true }
    let back = 1
    while (back <= from && !agrees(back)) back++
    return back
  }
  const once = back(first)
  let turn = first
  while (turn < out.length && out[turn] === microphone[turn - once]) turn++
  // The fade begins with a weight of nothing.
  turn--
  const length = back(turn + RAMP) - once
  const late = length - once
  let wrong = 0
  for (let n = turn + 1; n < out.length; n++) {
    const [turns, place] = [2 + Math.floor((n - turn) / length), (n - turn) % length]
    const heard = microphone[n - turns * length + late]
    const up = Math.min(place, RAMP) / RAMP
    const faded = up * heard + (1 - up) * microphone[n - (turns - 1) * length + late]
    if (up === 1 ? out[n] !== heard : Math.abs(out[n] - faded) > 1e-6) wrong++
  }
  return { rate: sounding.sampleRate, length, late, closed: tapBegan + turn - length - pressed, laterTurns: (out.length - turn) / length, wrong }
})()`

// Every place of the loop gives what it gave before, or that and what was played while a layer was added, or a part of that
// where the layer fades in and out.
const LAYER = `((length, late) => {${TAPPED}
  const first = out.findIndex(x => x !== 0) + 2 * RAMP
  const last = out.length - 2 * length
  let [same, more, fading] = [0, 0, 0]
  for (let n = last; n < last + length; n++) {
    const turns = Math.floor((n - first) / length)
    const before = out[n - turns * length]
    if (out[n] === before) { same++; continue }
    let found = false
    for (let k = 1; k <= turns && !found; k++) found = out[n] === Math.fround(before + microphone[n - k * length + late])
    if (found) more++
    else fading++
  }
  return { same, more, fading }
})`

// What the last whole turn gave at each place of the loop.
const turnOf = (length: number): Promise<number[]> => page.evaluate(`(() => {${TAPPED}
  const turn = new Array(${length})
  for (let n = out.length - ${length}; n < out.length; n++) turn[n % ${length}] = out[n]
  return turn
})()`)

const LATE = /From a sound to the microphone: ([0-9.]+) s/
const read = async (line: RegExp): Promise<number> => Number(line.exec(await page.evaluate<string>("document.body.innerText"))?.[1])

scene("a person records, hears it come round exactly, adds to it, stops, clears and puts it back", async () => {
  await page.navigate(address)
  await says("press again to hear it come round")
  await picture("first-open")
  await press("Press to record")
  await says("Recording")
  await pass(1_500)
  await picture("recording")
  await press("Press to loop")
  await says("Playing")
  await pass(4_500)
  await picture("playing")
  const heard = await page.evaluate<Heard>(LISTEN)
  assert.ok(heard.length > 1.3 * heard.rate && heard.length < 4 * heard.rate, `a loop of ${heard.length} samples`)
  assert.ok(Math.abs(heard.closed) < 0.006 * heard.rate, `the loop closes ${heard.closed} samples from where it was pressed`)
  assert.ok(heard.laterTurns > 0.5, `${heard.laterTurns} later turns`)
  assert.equal(heard.wrong, 0)

  const bare = await turnOf(heard.length)

  await press("Press to add")
  await says("Adding")
  await pass(700)
  await picture("adding")
  await press("Press to finish")
  await says("Playing")
  await pass((3_000 * heard.length) / heard.rate)
  await picture("playing-with-a-layer")
  const layer = await page.evaluate<{ same: number; more: number; fading: number }>(`${LAYER}(${heard.length}, ${heard.late})`)
  assert.ok(layer.same > 4_800 && layer.more > 24_000, `${layer.same} places as before, ${layer.more} with a layer`)
  assert.ok(layer.fading <= 512, `${layer.fading} places are neither`)

  await elsewhere()

  // A turn, once what was pressed has reached the output.
  const nextTurn = async (): Promise<number[]> => {
    await pass((1_000 * heard.length) / heard.rate + 500)
    return turnOf(heard.length)
  }
  const layered = await turnOf(heard.length)
  await press("Undo")
  await says("Put it back")
  assert.deepEqual(await nextTurn(), bare, "without the layer, the loop is what it was")
  await picture("layer-undone")
  await press("Put it back")
  await says("Undo")
  assert.deepEqual(await nextTurn(), layered, "put back, the layer is what it was")

  // By ear: each press moves the layer by five milliseconds, and leaves the loop under it.
  await press("Do layers sound late?")
  const step = Math.floor(heard.rate / 200)
  const moved = async (by: number): Promise<void> => {
    const turn = await nextTurn()
    const at = (n: number): number => (n + heard.length) % heard.length
    const added = (all: readonly number[], n: number): number => (all[n] ?? NaN) - (bare[n] ?? NaN)
    const wrong = turn.filter((_, n) => added(turn, at(n + by)) !== added(layered, n)).length
    assert.equal(wrong, 0, `${wrong} places of a layer that was moved by ${by} samples`)
  }
  for (let n = 0; n < 3; n++) await press("Earlier")
  await moved(-3 * step)
  await says("This device remembers how late it is.")
  await picture("moved-by-ear")
  assert.ok(Math.abs((await read(LATE)) - (heard.late + 3 * step) / heard.rate) < 0.001, "the device is as late as the layer was moved")
  for (let n = 0; n < 3; n++) await press("Later")
  await moved(0)
  await press("Do layers sound late?")

  await press("Stop")
  await says("Stopped")
  await pass(300)
  await picture("stopped")
  assert.ok(await page.evaluate("tapped.slice(-20).every(([, out]) => out.every(x => x === 0))"), "nothing sounds after a stop")
  await press("Do layers sound late?")
  await says(`The loop: ${(heard.length / heard.rate).toFixed(3)} s`)
  assert.ok(Math.abs((await read(LATE)) - heard.late / heard.rate) < 0.001, "the page says how late it takes the microphone to be")
  await picture("timing")
  await press("Do layers sound late?")

  await press("Clear")
  await says("The loop is cleared.")
  await picture("cleared")
  await press("Put it back")
  await says("Stopped")
  await press("Press to play")
  await says("Playing")
  await pass((1_500 * heard.length) / heard.rate)
  const again = await page.evaluate<number>(`(length => {${TAPPED}
    const [turn, before] = [out.slice(-length), new Set(out.slice(0, -length))]
    return turn.filter(x => !before.has(x)).length
  })(${heard.length})`)
  assert.equal(again, 0, "each sample of the loop was heard before it was cleared")
})

scene("a button acts when the finger comes down, and what stands under the finger then is not pressed", async () => {
  await page.navigate(`${address}?down`)
  await press("Press to record")
  await says("Recording")
  await pass(300)
  const middle = async (part: string): Promise<readonly [number, number]> =>
    page.evaluate(`(({ x, y, width, height }) => [x + width / 2, y + height / 2])(document.querySelector(${JSON.stringify(part)}).getBoundingClientRect())`)
  const [disc, stop] = [await middle(".disc"), await middle(".place.now")]
  await page.pointer("Down", disc, "Finger")
  await says("Playing")
  await page.pointer("Up", disc, "Finger")
  await pass(300)
  await says("Playing")
  await page.pointer("Down", stop, "Finger")
  await says("Stopped")
  await page.pointer("Up", stop, "Finger")
  // With no button in focus, the keys press the disc.
  await page.evaluate("document.activeElement.blur()")
  await page.press(" ")
  await says("Playing")
})

const microphone = (answer: string): Promise<void> => page.evaluate(`void (navigator.mediaDevices.getUserMedia = () => ${answer})`)

scene("the browser asks, and there is no microphone", async () => {
  await page.navigate(address)
  await microphone("new Promise(() => {})")
  await press("Press to record")
  await says("Recording starts when you allow it.")
  await picture("asking")
  await page.navigate(`${address}?refused`)
  await microphone('Promise.reject(new DOMException("no", "NotAllowedError"))')
  await press("Press to record")
  await says("does not let this page use the microphone")
  await picture("refused")
  await page.navigate(`${address}?missing`)
  await microphone('Promise.reject(new DOMException("none", "NotFoundError"))')
  await press("Press to record")
  await says("No microphone answers.")
  await picture("no-microphone")
  // A fault that is not the microphone's is not called one.
  await page.navigate(`${address}?fault`)
  await page.evaluate('void (WebAssembly.compileStreaming = () => Promise.reject(new DOMException("no", "NotAllowedError")))')
  await press("Press to record")
  await says("The sound broke")
})

// The microphone hears what went out a tenth of a second before, and a person who plays.
const ROOM = `void (navigator.mediaDevices.getUserMedia = async () => {
  const room = sounding.createMediaStreamDestination()
  window.air = sounding.createDelay(1)
  air.delayTime.value = 0.1
  const speaker = sounding.createGain()
  speaker.gain.value = 0.8
  air.connect(speaker).connect(room)
  const noise = sounding.createBuffer(1, 10 * sounding.sampleRate, sounding.sampleRate)
  noise.getChannelData(0).forEach((_, n, all) => (all[n] = 0.3 * Math.random() - 0.15))
  window.person = Object.assign(sounding.createBufferSource(), { buffer: noise, loop: true })
  person.connect(room)
  person.start()
  return room.stream
})`

scene("the microphone hears the loop, and the clicks find how late it does", async () => {
  await page.navigate(`${address}?room`)
  await page.evaluate(ROOM)
  await press("Press to record")
  await says("Recording")
  await pass(1_000)
  await press("Press to loop")
  await says("The microphone hears the loop.")
  await picture("speaker-leaks")
  await press("Stop")
  await says("Stopped")
  await page.evaluate("person.stop()")
  await press("Do layers sound late?")
  await pass(500)
  await page.evaluate("void (tapped.length = 0)")
  await press("Play five clicks")
  await says("Listening for five clicks.")
  await says("The clicks came back after")
  await picture("timing-heard")
  const [found, was] = [
    await read(/came back after ([0-9.]+) s/),
    await page.evaluate<number>(`(() => {${TAPPED}
      const loud = side => side.findIndex(x => Math.abs(x) > 0.3)
      return (loud(microphone) - loud(out)) / sounding.sampleRate
    })()`),
  ]
  assert.ok(was > 0.1 && Math.abs(found - was) < 0.001, `the clicks are ${was} s late, and the page says ${found} s`)
  await page.evaluate("air.disconnect()")
  await press("Play five clicks")
  await says("The clicks were not heard.")
  await picture("timing-not-heard")

  await page.navigate(`${address}?later`)
  await press("Press to record")
  await says("Recording")
  await pass(300)
  await press("Stop")
  await press("Do layers sound late?")
  assert.ok(Math.abs((await read(LATE)) - found) < 0.001, "the device is remembered")
  await page.evaluate("localStorage.clear()")
})

scene("the page is away, the sound is held up, falls behind, and ends", async () => {
  await page.navigate(`${address}?trouble`)
  await press("Press to record")
  await says("Recording")
  await pass(500)
  await press("Press to loop")
  await says("Playing")
  // What a browser says that had no sound ready.
  await page.evaluate('void Object.defineProperty(sounding, "playbackStats", { value: { underrunEvents: 1_000 }, configurable: true })')
  await says("the sound had a gap")
  await picture("missed")
  await page.evaluate("sounding.suspend()")
  await says("The sound was stopped while this page was away.")
  await says("Stopped")
  await picture("was-away")
  await press("Press to play")
  await says("Playing")
  await page.waitFor("sounding.state === 'running'")

  // The audio thread hears nothing. There are permissions for 64 orders, and the press after them is not decided.
  await page.evaluate(`void (window.at_once = MessagePort.prototype.postMessage, window.held = [], MessagePort.prototype.postMessage = function (...message) {
    held.push(() => at_once.apply(this, message))
  })`)
  await pass(200)
  for (let n = 0; n < 32; n++) {
    await press("Stop")
    await press("Press to play")
  }
  await press("Stop")
  await says("this press was not taken")
  await says("Playing")
  await picture("held-up")
  await page.evaluate("void (MessagePort.prototype.postMessage = at_once, held.forEach(send => send()))")
  await pass(300)
  await press("Stop")
  await says("Stopped")
  assert.ok(await page.evaluate(`!document.body.innerText.includes("this press was not taken")`))

  // A message that waits for longer than the audio thread remembers.
  await press("Clear")
  await page.evaluate(`void (MessagePort.prototype.postMessage = function (...message) {
    setTimeout(() => at_once.apply(this, message), 1500 + 1000 * parseFloat(localStorage.getItem("flooper-late") ?? "0.1"))
  })`)
  await press("Press to record")
  await says("Recording")
  await says("The sound fell behind")
  await picture("behind")
  await page.evaluate('void track.dispatchEvent(new Event("ended"))')
  await says("The microphone went away.")
  await picture("unplugged")

  await page.evaluate("void (MessagePort.prototype.postMessage = function () { at_once.call(this, new Uint8Array(13).fill(255)) })")
  await press("Stop")
  await says("The sound broke")
  await page.waitFor("sounding.state === 'closed'")
  await picture("broken")
})

scene("a recording that nobody ends loops after a minute, and the page says so when it is heard", async () => {
  await page.navigate(`${address}?full`)
  await press("Press to record")
  await says("Recording")
  // The sound stands for a while and nobody says so, and the page's clock runs on.
  await page.evaluate("void (window.unsaid = true, sounding.suspend())")
  await pass(1_500)
  await page.evaluate("void sounding.resume()")
  const heard = "sounding.getOutputTimestamp().contextTime * sounding.sampleRate - tapBegan"
  await page.waitFor(`document.body.innerText.includes("Playing")`, { timeout: 90_000 })
  const at = await page.evaluate<number>(heard)
  assert.ok(at >= 60 * 48_000, `it plays when ${at} samples were heard`)
})
