// The strings on the built page, on a phone: what a person sees of them in each state, by day and by night, and what is heard of
// the fingers, the letters and the MIDI keyboards, read from the output's samples. No keyboard is on this machine, so the scene
// stands in for the browser's list of them; the messages and the changes of the list are events of the browser's own kinds.

import assert from "node:assert/strict"
import { join } from "node:path"
import { SHOTS } from "../harness/harness"
import { built } from "./built"
import { named } from "./named"
import { TAPPED, TAPS } from "./tap"

// A finger is all that this browser believes to have.
const { address, microphone, middle, page, scene } = await built("hands", ["--blink-settings=primaryHoverType=1,availableHoverTypes=1,primaryPointerType=2,availablePointerTypes=2"])

await page.beforeEveryDocument(TAPS)
await page.beforeEveryDocument(`
  const input = (id, name) => Object.assign(Object.create(MIDIInput.prototype, { id: { value: id }, name: { value: name }, manufacturer: { value: "" }, state: { value: "connected", writable: true },
    onmidimessage: { value: null, writable: true } }))
  const midi = window.midi = {
    input,
    access: { inputs: new Map(), onstatechange: null },
    say: (from, ...data) => from.onmidimessage?.(new MIDIMessageEvent("midimessage", { data: Uint8Array.from(data) })),
    unplug: port => {
      midi.access.inputs.delete(port.id)
      Object.defineProperty(port, "state", { value: "disconnected" })
      midi.change(port)
    },
    change: port => midi.access.onstatechange(Object.assign(new Event("statechange"), { port })),
  }
  // What the hands say to the audio thread.
  window.said = []
  const post = MessagePort.prototype.postMessage
  MessagePort.prototype.postMessage = function (message, ...rest) {
    if (message?.told !== undefined) for (let at = 0; at < message.told.length; at += 4) said.push([...message.told.subarray(at, at + 4)])
    return post.call(this, message, ...rest)
  }`)

const says = (words: string): Promise<void> => page.waitFor(`document.body.innerText.includes(${JSON.stringify(words)})`)
const press = (words: string): Promise<void> => page.clickNode(named(words))
const choose = (words: string): Promise<void> => page.clickText("[role=option]", words)
const pass = (ms: number): Promise<void> => page.evaluate(`new Promise(passed => setTimeout(passed, ${ms}))`)
const said = (): Promise<(readonly number[])[]> => page.evaluate("said.splice(0)")
const midi = (answer: string): Promise<void> => page.evaluate(`void Object.defineProperty(navigator, "requestMIDIAccess", { configurable: true, value: ${answer} })`)

// Where all that is pressed under the ring stands, which is the same in every state of the strings.
const PLACED = `JSON.stringify([".places", ".plays", ".hands"].map(part => {
  const { x, y, width, height } = document.querySelector(part)?.getBoundingClientRect() ?? {}
  return [x, y, width, height].map(at => at?.toFixed(1))
}))`
let placed: string | null = null

// By day and by night.
const picture = async (name: string): Promise<void> => {
  await pass(300)
  if (await page.evaluate("document.querySelector('.hands') !== null")) {
    const now = await page.evaluate<string>(PLACED)
    placed ??= now
    assert.equal(now, placed, `${name}: something that is pressed has moved`)
  }
  for (const scheme of ["light", "dark"] as const) {
    await page.colorScheme(scheme)
    await page.screenshot(join(SHOTS, `strings-${name}-${scheme}.png`))
  }
  await page.colorScheme(null)
}

type Point = readonly [x: number, y: number]
// A place on a key: how far down it is, from 0 to 1.
const on = (note: number, down = 0.8): Promise<Point> =>
  page.evaluate(`(({ x, y, width, height }) => [x + width / 2, y + ${down} * height])(document.querySelector('.key[data-note="${note}"]').getBoundingClientRect())`)
const strike = async (note: number, ms: number): Promise<void> => {
  const at = await on(note)
  await page.pointer("Down", at, "Finger")
  await pass(ms)
  await page.pointer("Up", at, "Finger")
}

// The fingers that are down, and at the end those that are lifted.
const touch = (step: "Start" | "Move" | "End", ...fingers: readonly (readonly [id: number, at: Point])[]): Promise<void> =>
  page.touch(step, fingers.map(([id, [x, y]]) => [id, x, y]))
const lit = (): Promise<readonly number[]> => page.evaluate(`[...document.querySelectorAll(".key[data-down]")].map(key => Number(key.dataset.note))`)

const strings = async (): Promise<void> => {
  await page.navigate(`${address}worklet.js`)
  await page.evaluate(`new Promise(done => (indexedDB.deleteDatabase("kept flooper").onsuccess = () => done()))`)
  await page.navigate(address)
  await choose("Strings")
  await says("Touch the keys.")
}

type Turns = { readonly length: number; readonly loud: number; readonly differ: number }

// The strings alone were recorded from `from` on, so what went out then is the loop, as the tape holds it. The length of the loop is read
// off the last samples, which come round when the strings are silent. Each place of the last turn is looked at but those
// where its two ends fade into each other.
const TURNS = `(() => {${TAPPED}
  const held = x => Math.trunc(x * 2 ** 23) / 2 ** 23
  const from = Math.round(recorded - tapBegan) + 1000
  const last = out.length - 3000
  const agrees = back => { for (let n = last; n < out.length; n++) if (out[n] !== out[n - back]) return false; return true }
  let length = 20000
  while (length < last && !agrees(length)) length++
  let [loud, differ] = [0, 0]
  for (let n = from; n < from + length - 2000; n++) {
    const now = n + Math.floor((out.length - 1 - n) / length) * length
    if (Math.abs(out[n]) > 0.01) loud++
    if (out[now] !== held(out[n])) differ++
  }
  return { length: length / sounding.sampleRate, loud: loud / sounding.sampleRate, differ }
})()`
// Until the strings are silent.
const SILENT = 9_000

scene("a person plays the strings into the loop with a finger, and undo takes a layer out", async () => {
  await strings()
  await picture("nothing-plugged-in")
  const at = await on(60)
  await page.pointer("Down", at, "Finger")
  await picture("playing")
  await page.pointer("Up", at, "Finger")
  await press("Press to record")
  await page.evaluate("void (window.recorded = pressed)")
  await says("Recording")
  await strike(48, 500)
  await picture("recording")
  await strike(55, 400)
  await press("Press to loop")
  await says("Playing")
  await pass(SILENT)
  const first = await page.evaluate<Turns>(TURNS)
  assert.ok(first.length > 1 && first.length < 6 && first.loud > 0.5, JSON.stringify(first))
  assert.equal(first.differ, 0, "what was heard of the strings comes round")
  await press("Press to add")
  await says("Adding")
  await strike(62, 700)
  await picture("adding")
  await press("Press to finish")
  await says("Playing")
  await pass(SILENT)
  await picture("with-a-layer")
  assert.ok((await page.evaluate<Turns>(TURNS)).differ > 10_000, "the layer is in the loop")
  // One hand holds a note, and the other presses "Undo", which acts while the note sounds.
  const [key, undo] = [await on(60), await middle(named("Undo"))]
  const notes = async (): Promise<(readonly (number | undefined)[])[]> =>
    (await said()).map(([, status = 0, note]) => [status >> 4, note]).filter(([what]) => what === 8 || what === 9)
  await said()
  await touch("Start", [1, key])
  await touch("Start", [1, key], [2, undo])
  await picture("undo-beside-a-note")
  await touch("End", [2, undo])
  await says("Put it back")
  assert.deepEqual(await notes(), [[9, 60]])
  assert.deepEqual(await lit(), [60])
  await touch("End", [1, key])
  assert.deepEqual(await notes(), [[8, 60]])
  assert.deepEqual(await lit(), [])
  await pass(SILENT)
  assert.equal((await page.evaluate<Turns>(TURNS)).differ, 0, "undo takes the layer out")
  await picture("undone")
  for (const [name, width, height] of [["low", 390, 664], ["small", 320, 568], ["side", 844, 390]] as const) {
    await page.viewport(width, height)
    await pass(200)
    await page.screenshot(join(SHOTS, `strings-${name}.png`))
    assert.ok(await page.evaluate(`document.documentElement.scrollWidth <= ${width}`), `${name}: the page is wider than the window`)
  }
  await page.viewport(390, 844)
})

// The keyboard of the page is line 0, and its first finger has channel 1.
scene("each finger holds its own key, and presses nothing else wherever it goes", async () => {
  await strings()
  // The keys have only just come, and the page drops a raw press on what is new for half a second.
  await page.waitFor("document.querySelector('.keys') !== null")
  await pass(500)
  await said()
  const [low, high] = [await on(48), await on(60)]
  const [disc, stop] = [await middle('document.querySelector(".disc")'), await middle('document.querySelector(".place + .place")')]
  await touch("Start", [1, low])
  await touch("Start", [1, low], [2, high])
  await page.waitFor("document.querySelectorAll('.key[data-down]').length === 2")
  // The other hand presses the disc while both notes sound.
  await touch("Start", [1, low], [2, high], [3, disc])
  await says("Recording")
  await touch("End", [3, disc])
  // One slides over "Stop" and is lifted there.
  await touch("Move", [1, low], [2, stop])
  await touch("End", [2, stop])
  await pass(300)
  await says("Recording")
  assert.deepEqual(await lit(), [48])
  await touch("End", [1, low])
  assert.deepEqual(await lit(), [])
  const told = await said()
  assert.ok(told.every(([line]) => line === 0))
  assert.deepEqual(told.filter(([, status = 0]) => status >> 4 === 9).map(([, , note]) => note), [48, 60])
  assert.equal(told.filter(([, status = 0]) => status >> 4 === 8).length, 2)
  // A finger over the whole page moves it nowhere.
  await page.drag([low, [low[0], low[1] - 200], [low[0], low[1] - 500]], "Finger")
  assert.deepEqual(await page.evaluate("[scrollX, scrollY, visualViewport.scale]"), [0, 0, 1])
})

scene("the letters play by their places, and nothing is heard of them with the microphone", async () => {
  await strings()
  await said()
  await page.key("Down", "a")
  await page.key("Repeat", "a")
  await page.key("Down", "w")
  assert.deepEqual(await lit(), [48, 49])
  // The keys are those of a higher octave now, and what is held is let go as what it was.
  await press("Higher")
  await page.key("Up", "a")
  await page.key("Up", "w")
  await page.press("a")
  const notes = (await said()).map(([, status = 0, note]) => [status >> 4, note]).filter(([what]) => what === 8 || what === 9)
  assert.deepEqual(notes, [[9, 48], [9, 49], [8, 48], [8, 49], [9, 60], [8, 60]])
  // A Mac does not tell of a letter that comes up while the command key is down.
  await page.key("Down", "a")
  await page.evaluate('void dispatchEvent(new KeyboardEvent("keyup", { key: "Meta", code: "MetaLeft" }))')
  assert.deepEqual(await lit(), [])
  await page.key("Up", "a")
  // Space presses the disc, and not the button that was clicked last.
  await page.press(" ")
  await says("Recording")
  assert.equal(await page.evaluate("document.querySelector('.plays [role=option]')"), null, "the choice is there while something is recorded")
  // A recording has a tenth of a second at least: a "Stop" that comes sooner is a slip, and what was begun goes on.
  await page.key("Down", "a")
  await pass(300)
  await page.key("Up", "a")
  await press("Stop")
  await choose("Microphone")
  await page.waitFor("document.querySelector('.keys') === null")
  await said()
  await page.press("a")
  assert.deepEqual(await said(), [])
})

scene("a MIDI keyboard is heard with the strings alone, and lets go when the browser holds the sound", async () => {
  await strings()
  await page.evaluate(`void (window.osmose = midi.input("1", "Osmose"), midi.access.inputs.set("1", osmose))`)
  await midi("async () => midi.access")
  await press("Use a MIDI keyboard")
  await says("Osmose plays.")
  await said()
  await page.evaluate("midi.say(osmose, 0x91, 60, 90)")
  assert.deepEqual(await said(), [[1, 0x91, 60, 90]])
  // A key is held when the person goes back to the microphone, and struck after that.
  await choose("Microphone")
  await page.waitFor("document.querySelector('.keys') === null")
  await page.evaluate("midi.say(osmose, 0x81, 60, 0, 0x91, 62, 90)")
  await pass(SILENT)
  assert.ok(await page.evaluate(`(() => {${TAPPED}
    return out.slice(-3000).every(x => x === 0)})()`), "the strings still sound")

  await choose("Strings")
  await says("Osmose plays.")
  await page.evaluate("midi.say(osmose, 0x91, 60, 90)")
  await said()
  await page.evaluate("sounding.suspend()")
  await says("The sound sleeps. Touch a key to wake it.")
  await picture("held")
  await page.evaluate("midi.say(osmose, 0x91, 64, 90)")
  const held = await said()
  assert.ok(held.length > 0 && held.every(([, status]) => status === 1), JSON.stringify(held))
  // The touch that wakes it is not heard, and the next one is.
  await strike(48, 50)
  await page.waitFor("sounding.state === 'running'")
  assert.ok((await said()).every(([, status]) => status === 1))
  await strike(48, 50)
  assert.ok((await said()).some(([line, status = 0]) => line === 0 && status >> 4 === 9))
  await page.evaluate("midi.unplug(osmose)")
  await says("Plug a MIDI keyboard in, and it plays.")
  assert.deepEqual(await said(), [[1, 0, 0, 0]])
})

scene("the browser is asked for MIDI keyboards", async () => {
  await strings()
  await midi("() => new Promise(answer => (window.answer = answer))")
  await press("Use a MIDI keyboard")
  await says("The browser asks for your MIDI keyboards.")
  await picture("midi-asked")
  await page.evaluate("answer(midi.access)")
  await says("Plug a MIDI keyboard in, and it plays.")
  await picture("midi-allowed")
  await page.evaluate(`void (window.osmose = midi.input("1", "Osmose"), midi.change(osmose))`)
  await says("Osmose plays.")
  await picture("midi-plays")
  // The page's keys and three keyboards play at once, and a fourth when one of them goes.
  await page.evaluate(`void ["2", "3", "4"].forEach(id => {
    const port = midi.input(id, "Any " + id)
    midi.access.inputs.set(id, port)
    midi.change(port)
  })`)
  await says("Osmose, Any 2 and Any 3 play.")
  await page.evaluate("midi.unplug(osmose)")
  await says("Any 2, Any 3 and Any 4 play.")
})

scene("there is no way to a MIDI keyboard", async () => {
  await strings()
  await midi('() => Promise.reject(new DOMException("no", "NotAllowedError"))')
  await press("Use a MIDI keyboard")
  await says("does not let this page use MIDI keyboards")
  await picture("midi-refused")
  await midi("undefined")
  await press("Use a MIDI keyboard")
  await says("This browser has no way to a MIDI keyboard.")
  await picture("midi-missing")
})

scene("the microphone is chosen, refused and allowed", async () => {
  await page.navigate(address)
  await microphone('Promise.reject(new DOMException("no", "NotAllowedError"))')
  await press("Press to record")
  await says("does not let this page use the microphone")
  await picture("microphone-refused")
  await choose("Strings")
  await says("Touch the keys.")
  await microphone("new Promise((answer, no) => (window.answer = answer, window.no = no))")
  await choose("Microphone")
  await says("The browser asks for the microphone.")
  await picture("microphone-asked")
  await page.evaluate('no(new DOMException("no", "NotAllowedError"))')
  await says("does not let this page use the microphone")
  await picture("microphone-refused-beside")
  // A key is held when it is allowed.
  const at = await on(60)
  await page.evaluate("delete navigator.mediaDevices.getUserMedia")
  await page.pointer("Down", at, "Finger")
  await choose("Microphone")
  await page.waitFor("document.querySelector('.keys') === null")
  await page.pointer("Up", at, "Finger")
  await picture("microphone-again")
})
