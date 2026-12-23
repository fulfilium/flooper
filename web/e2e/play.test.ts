// The whole way of a loop on the built page, with a file as the microphone: press, record, close, hear it come round, add
// to it, stop. What is heard is read from the output's samples and compared with the microphone's. Then each state that a
// person can meet, pictured.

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
    if (this.began === undefined) this.port.postMessage(this.began = currentFrame)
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
  const connect = AudioNode.prototype.connect
  AudioNode.prototype.connect = function (to, ...rest) {
    if (this instanceof MediaStreamAudioSourceNode) {
      window.sounding = this.context
      window.tapped = []
      window.tap = new AudioWorkletNode(this.context, "tap", { numberOfInputs: 2, numberOfOutputs: 0, channelCount: 1, channelCountMode: "explicit" })
      window.tap.port.onmessage = first => {
        window.tapBegan = first.data
        window.tap.port.onmessage = e => window.tapped.push(e.data)
      }
      connect.call(this, window.tap, 0, 0)
    }
    if (to instanceof AudioDestinationNode) connect.call(this, window.tap, 0, 1)
    return connect.call(this, to, ...rest)
  }`)

const says = (words: string): Promise<void> => page.waitFor(`document.body.innerText.includes(${JSON.stringify(words)})`)
const press = (words: string): Promise<void> => page.clickText("button", words)
const pass = (ms: number): Promise<void> => page.evaluate(`new Promise(passed => setTimeout(passed, ${ms}))`)
const picture = (name: string): Promise<void> => page.screenshot(join(SHOTS, `${name}.png`))

type Heard = {
  readonly rate: number
  readonly silence: boolean
  readonly length: number
  readonly closed: number
  readonly entered: number
  readonly firstTurn: number
  readonly laterTurns: number
  readonly wrong: number
}

// A loop that was recorded from `from` gives at sample n what the microphone gave at n less one length, in its first
// turn, and n less k lengths in the k-th. The noise never repeats, so the length can be read off.
const LISTEN = `(() => {
  const join = side => { const all = new Float32Array(128 * tapped.length); tapped.forEach((pair, n) => all.set(pair[side], 128 * n)); return all }
  const [microphone, out] = [join(0), join(1)]
  const first = out.findIndex(x => x !== 0)
  const agrees = back => { for (let n = first; n < first + 600; n++) if (out[n] !== microphone[n - back]) return false; return true }
  let length = 1
  while (length <= first && !agrees(length)) length++
  let turn = first
  while (turn < out.length && out[turn] === microphone[turn - length]) turn++
  let wrong = 0
  for (let n = turn; n < out.length; n++) if (out[n] !== microphone[n - length * (2 + Math.floor((n - turn) / length))]) wrong++
  return { rate: sounding.sampleRate, silence: first > 0, length, closed: tapBegan + turn - length - pressed, entered: length - (turn - first), firstTurn: turn - first, laterTurns: (out.length - turn) / length, wrong }
})()`

// Every place of the loop gives what it gave before, or that and what was played while a layer was added.
const LAYER = `(length => {
  const join = side => { const all = new Float32Array(128 * tapped.length); tapped.forEach((pair, n) => all.set(pair[side], 128 * n)); return all }
  const [microphone, out] = [join(0), join(1)]
  const first = out.findIndex(x => x !== 0)
  const last = out.length - 2 * length
  let [same, more, wrong] = [0, 0, 0]
  for (let n = last; n < last + length; n++) {
    const turns = Math.floor((n - first) / length)
    const before = out[n - turns * length]
    if (out[n] === before) { same++; continue }
    let found = false
    for (let k = 1; k <= turns && !found; k++) found = out[n] === Math.fround(before + microphone[n - k * length])
    if (found) more++
    else wrong++
  }
  return { same, more, wrong }
})`

scene("a person records, hears it come round exactly, adds to it, and stops", async () => {
  await page.navigate(address)
  await says("Record what you play.")
  await picture("ready")
  await press("Record")
  await says("Recording")
  await picture("recording")
  await pass(1_500)
  await press("Play it")
  await says("Playing")
  await picture("playing")
  await pass(4_500)
  const heard = await page.evaluate<Heard>(LISTEN)
  assert.ok(heard.silence, "nothing sounds before the loop is closed")
  assert.ok(heard.length > 1.3 * heard.rate && heard.length < 4 * heard.rate, `a loop of ${heard.length} samples`)
  assert.ok(Math.abs(heard.closed) < 0.006 * heard.rate, `the loop closes ${heard.closed} samples from where it was pressed`)
  assert.ok(heard.entered > 0 && heard.entered < heard.rate / 2, `the loop enters ${heard.entered} samples late`)
  assert.ok(heard.laterTurns > 0.5, `${heard.laterTurns} later turns`)
  assert.equal(heard.wrong, 0)

  await press("More")
  await says(`The loop: ${(heard.length / heard.rate).toFixed(3)} s`)
  await picture("measured")
  await press("More")

  await press("Add to it")
  await says("Adding")
  await picture("adding")
  await pass(700)
  await press("Stop adding")
  await says("Playing")
  await pass((3_000 * heard.length) / heard.rate)
  const layer = await page.evaluate<{ same: number; more: number; wrong: number }>(`${LAYER}(${heard.length})`)
  assert.equal(layer.wrong, 0)
  assert.ok(layer.same > 4_800 && layer.more > 24_000, `${layer.same} places as before, ${layer.more} with a layer`)

  await press("Stop")
  await says("Stopped")
  await picture("stopped")
  await pass(300)
  assert.ok(await page.evaluate("tapped.slice(-20).every(([, out]) => out.every(x => x === 0))"), "nothing sounds after a stop")
  await press("More")
  await says("Record a new loop")
  await picture("stopped-more")
})

const microphone = (answer: string): Promise<void> => page.evaluate(`void (navigator.mediaDevices.getUserMedia = () => ${answer})`)

scene("the browser asks, and there is no microphone", async () => {
  await page.navigate(address)
  await microphone("new Promise(() => {})")
  await press("Record")
  await says("Say yes, and it records at once.")
  await picture("asking")
  await page.navigate(`${address}?refused`)
  await microphone('Promise.reject(new DOMException("no", "NotAllowedError"))')
  await press("Record")
  await says("does not let this page use the microphone")
  await picture("refused")
  await page.navigate(`${address}?missing`)
  await microphone('Promise.reject(new DOMException("none", "NotFoundError"))')
  await press("Record")
  await says("No microphone answers.")
  await picture("missing")
})

scene("the sound is held up, falls behind, and ends", async () => {
  await page.navigate(`${address}?trouble`)
  await press("Record")
  await says("Recording")
  await page.evaluate("sounding.suspend()")
  // There are permissions for 64 presses, and the one after them is not decided.
  await press("Play it")
  for (let n = 0; n < 31; n++) {
    await press("Add to it")
    await press("Stop adding")
  }
  await press("Stop")
  await says("Stopped")
  await press("Play it")
  await says("this press was not taken")
  await says("Stopped")
  await picture("held-up")
  await page.evaluate("sounding.resume()")
  await pass(300)
  await press("Play it")
  await says("Playing")
  assert.ok(await page.evaluate(`!document.body.innerText.includes("this press was not taken")`))
  await press("Stop")
  await says("Stopped")

  // A message that waits for longer than the audio thread remembers.
  await page.evaluate(`void (window.at_once = MessagePort.prototype.postMessage, MessagePort.prototype.postMessage = function (...message) {
    setTimeout(() => at_once.apply(this, message), 1500)
  })`)
  await press("More")
  await press("Record a new loop")
  await says("Recording")
  await says("The sound fell behind")
  await picture("behind")

  await page.evaluate("void (MessagePort.prototype.postMessage = function () { at_once.call(this, new Uint8Array(9).fill(255)) })")
  await press("Play it")
  await says("The sound broke")
  await page.waitFor("sounding.state === 'closed'")
  await picture("broken")
})

