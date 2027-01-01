// The whole way of a loop on the built page, with a file as the microphone: press, record, close, hear it come round, add
// to it, stop, clear, put back. What is heard is read from the output's samples and compared with the microphone's. Then
// each state that a person can meet, pictured, and nothing in it has moved.

import assert from "node:assert/strict"
import { join } from "node:path"
import { SHOTS } from "../harness/harness"
import { built } from "./built"
import { NAMED, named } from "./named"
import { TAPPED, TAPS } from "./tap"

const { address, microphone, middle, page, scene } = await built("play")

await page.beforeEveryDocument(TAPS)
// A device with no room, for as long as the scene says so, from before the page's first script.
await page.beforeEveryDocument(`
  if (localStorage.getItem("full") && !location.pathname.endsWith("worklet.js")) IDBObjectStore.prototype.put = () => { throw new DOMException("no", "QuotaExceededError") }`)

const says = (words: string): Promise<void> => page.waitFor(`document.body.innerText.includes(${JSON.stringify(words)})`)
const press = (words: string): Promise<void> => page.clickNode(named(words))
const pass = (ms: number): Promise<void> => page.evaluate(`new Promise(passed => setTimeout(passed, ${ms}))`)

// Where the disc and the places stand, which is the same in every state, so that no finger finds another button.
const PLACES = `JSON.stringify([".disc", ".place", ".place + .place", ".corner"].map(part => {
  const { x, y, width, height } = document.querySelector(part).getBoundingClientRect()
  return [x, y + scrollY, width, height].map(Math.round)
}))`
let places: string | null = null
const picture = async (name: string): Promise<void> => {
  // A press draws the disc in, and it takes a moment to come back.
  await page.evaluate(`Promise.all(document.getAnimations().filter(a => a instanceof CSSTransition).map(a => a.finished.catch(() => {})))`)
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
    assert.ok(await page.evaluate(`document.querySelector(".place + .place button").getBoundingClientRect().bottom <= ${height}`), `${name}: "Stop" is out of reach`)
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


// A loop of a length, on a device that is late, gives at sample n of its k-th turn what the microphone gave k lengths
// before, and so much after. The noise never repeats, so both can be read off the first turn and the second. In the first
// places of a turn its two ends fade into each other. A microphone that has just begun may give silence for some blocks, and
// silence is the same everywhere, so the second turn is looked at a tenth of a second after it begins.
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
  const length = back(turn + sounding.sampleRate / 10) - once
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

// The page on a device that keeps nothing of it yet. The things are deleted from another page of the same address, for a set
// that is open cannot be.
const fresh = async (): Promise<void> => {
  await page.navigate(`${address}worklet.js`)
  await page.evaluate(`Promise.all(["kept flooper", "kept flooper 0", "kept flooper 1"].map(name => new Promise((done, failed) => {
    const gone = indexedDB.deleteDatabase(name)
    gone.onsuccess = done
    gone.onerror = failed
  }))).then(() => {})`)
  await page.navigate(address)
}

const LATE = /From a sound to the microphone: ([0-9.]+) s/
const read = async (line: RegExp): Promise<number> => Number(line.exec(await page.evaluate<string>("document.body.innerText"))?.[1])

scene("a person records, hears it come round exactly, adds to it, stops, clears and puts it back", async () => {
  await fresh()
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
  const ring = (): Promise<string> => page.evaluate(`document.querySelector(".ring canvas").toDataURL()`)
  const moment = await ring()
  await pass(400)
  assert.notEqual(await ring(), moment, "the ring moves")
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
  // The fold opens slowly.
  await pass(500)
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

// Another tab of the same device.
const TAB = `void document.body.append(Object.assign(document.createElement("iframe"), { src: location.href, allow: "microphone", hidden: true }))`
const tab = async (words: string, presses = true): Promise<void> => {
  await page.waitFor(`[...document.querySelector("iframe").contentDocument.querySelectorAll("button")].some(button => (${NAMED})(button) === ${JSON.stringify(words)})`)
  if (!presses) return
  await page.evaluate(`(tab => {
    const button = [...tab.document.querySelectorAll("button")].find(button => (${NAMED})(button) === ${JSON.stringify(words)})
    if (button.closest(".press, .place + .place") && (${NAMED})(button) !== "Press to play") button.dispatchEvent(new tab.PointerEvent("pointerdown", { bubbles: true, isPrimary: true }))
    else button.click()
  })(document.querySelector("iframe").contentWindow)`)
}

// Holds the questions for pieces after the first, until they are released. What is kept of a loop is then still to be read.
const HOLDS = `void (() => {
  const post = MessagePort.prototype.postMessage
  let asked = 0
  window.held = []
  window.released = () => { MessagePort.prototype.postMessage = post; held.forEach(send => send()) }
  MessagePort.prototype.postMessage = function (...message) {
    if (typeof message[0] !== "number" || asked++ === 0) return post.apply(this, message)
    held.push(() => post.apply(this, message))
  }
})()`
const REFUSES = (name: string): string =>
  `void (window.put ??= IDBObjectStore.prototype.put, IDBObjectStore.prototype.put = () => { throw new DOMException("no", "${name}") })`
const TAKES = "void (IDBObjectStore.prototype.put = put)"

scene("a microphone that went away is asked for again by the press that needs it, and the loop goes on", async () => {
  const lost = async (name: string): Promise<void> => {
    await picture(`lost-${name}-light`)
    await page.colorScheme("dark")
    await picture(`lost-${name}-dark`)
    await page.colorScheme(null)
  }
  const unplug = async (): Promise<void> => {
    await page.evaluate('void track.dispatchEvent(new Event("ended"))')
    await says("The microphone went away.")
  }
  const ASKS = "new Promise((answer, no) => (window.answer = answer, window.no = no))"
  const REAL = "delete navigator.mediaDevices.getUserMedia"
  await fresh()
  await press("Press to record")
  await says("Recording")
  await pass(1_000)
  await press("Press to loop")
  await says("This device keeps your loop.")
  await unplug()
  await lost("playing")
  await microphone(ASKS)
  await press("Press to add")
  await says("Recording starts when you allow it.")
  await lost("asked")
  await page.evaluate('no(new DOMException("no", "NotAllowedError"))')
  await says("then press again")
  await says("Playing")
  await lost("refused")
  await microphone('Promise.reject(new DOMException("no", "NotFoundError"))')
  await press("Press to add")
  await says("No microphone answers.")
  await lost("missing")
  // Who stops while the browser asks does not record when it is allowed, and who then chooses the strings keeps them.
  await microphone(ASKS)
  await press("Press to add")
  await says("Waiting")
  await press("Stop")
  await says("Stopped")
  await page.clickText("[role=option]", "Strings")
  await page.waitFor("document.querySelector('.keys') !== null")
  await page.evaluate("void (window.before = track)")
  await page.evaluate(`(${REAL}, navigator.mediaDevices.getUserMedia({ audio: true }).then(answer))`)
  await page.waitFor("track !== before")
  await pass(300)
  await says("Stopped")
  assert.ok(await page.evaluate("document.querySelector('.keys') !== null"), "the strings stay")
  await page.clickText("[role=option]", "Microphone")
  await page.waitFor("document.querySelector('.keys') === null")
  // What records nothing needs no microphone.
  await unplug()
  await microphone(ASKS)
  await press("Press to play")
  await says("Playing")
  await page.evaluate(REAL)
  await page.evaluate("void (window.before = track)")
  await press("Press to add")
  await says("Adding")
  assert.ok(await page.evaluate("track !== before && track.readyState === 'live'"), "another microphone is heard")
  await pass(500)
  await lost("given")
  // A loop that is not kept is worse to lose than the microphone.
  await page.evaluate(REFUSES("QuotaExceededError"))
  await press("Press to finish")
  await says("This device has no room to keep your loop.")
  await page.evaluate('void track.dispatchEvent(new Event("ended"))')
  await pass(300)
  await says("This device has no room to keep your loop.")
  await page.evaluate(TAKES)
  await press("Stop")
  await says("Stopped")
  await press("Clear")
  await says("Put it back")
  await unplug()
  await press("Press to record")
  await says("Recording")
  await pass(500)
  await unplug()
  await says("End what you are recording")
  await lost("recording")
  await press("Press to loop")
  await says("Playing")
})

const KEPT = "This device keeps your loop."
const PRIVATE = "No sound leaves this device."

// Two turns of a loop as two clocks counted them: one begins somewhere in the other, and goes on as it does.
const same = (one: readonly number[], other: readonly number[]): boolean => {
  const at = (n: number): number | undefined => other[n % other.length]
  return other.some((_, from) => one.every((x, n) => x === at(from + n)))
}
const nextTurnOf = async (length: number, rate: number): Promise<number[]> => {
  await pass((1_000 * length) / rate + 500)
  return turnOf(length)
}
// The first turn that is heard after an opening, from where its fade is over.
const firstTurnOf = async (length: number, rate: number): Promise<number[]> => {
  await pass((1_000 * length) / rate + 500)
  return page.evaluate(`(() => {${TAPPED}
    const first = out.findIndex(x => x !== 0) + RAMP
    return [...out.slice(first, first + ${length})]
  })()`)
}
const DB = `const got = request => new Promise((done, failed) => { request.onsuccess = () => done(request.result); request.onerror = failed })`
// How many things the database of this name has, which is there. A thing's first piece is at place 0. The other keys are its
// next pieces, and whose it is.
const thingsIn = (name: string): Promise<number> => page.evaluate(`(async () => {
  ${DB}
  const keys = await got((await got(indexedDB.open(${JSON.stringify(name)}))).transaction("things").objectStore("things").getAllKeys())
  return keys.filter(([, , place]) => place === 0).length
})()`)

scene("a loop is there again after the page was closed", async () => {
  const again = async (words: string): Promise<void> => {
    await page.navigate(address)
    await says("Your loop is still here.")
    await press(words)
  }
  await fresh()
  await press("Press to record")
  await says("Recording")
  await pass(1_000)
  // The first piece is read, and the others wait until another tab has opened.
  await page.evaluate(HOLDS)
  await press("Press to loop")
  await says("Playing")
  await page.waitFor("held.length > 0")
  await page.evaluate(TAB)
  await tab("Press to record", false)
  await pass(300)
  await page.evaluate("void (document.querySelector('iframe').remove(), released())")
  await says(KEPT)
  await pass(3_500)
  const { length, rate, wrong } = await page.evaluate<Heard>(LISTEN)
  assert.equal(wrong, 0)
  const turn = (): Promise<number[]> => nextTurnOf(length, rate)
  const firstTurn = (): Promise<number[]> => firstTurnOf(length, rate)
  const things = (): Promise<number> => thingsIn("kept flooper")
  const bare = await turn()
  assert.ok(new Set(bare).size > length / 2, "the loop is noise")
  await again("Press to play")
  await says("Playing")
  assert.ok(same(bare, await firstTurn()), "the loop that comes back is the one that was kept")

  await press("Press to add")
  await says("Adding")
  await pass(500)
  await press("Press to finish")
  await says("Playing")
  await says(KEPT)
  await picture("kept")
  const layered = await turn()
  assert.ok(!same(bare, layered))
  await page.navigate(address)
  await says("Your loop is still here.")
  await picture("back-after-closing")
  await press("Press to play")
  await says("Playing")
  assert.ok(same(layered, await firstTurn()), "and with its layer")
  await press("Undo")
  await says("Put it back")
  await says(KEPT)
  await again("Put it back")
  await says("Stopped")
  await says(KEPT)
  await press("Press to play")
  await says("Playing")
  assert.ok(same(layered, await firstTurn()), "a layer that was taken away can be put back after closing")

  // The device throws away what it had before: one loop, its few heads, and no other.
  const held = await things()
  assert.ok(held <= 2 * Math.ceil(length / 14_400) + 4, `${held} things are kept of a loop of ${length} samples`)

  // No room, and then room.
  await page.evaluate(REFUSES("QuotaExceededError"))
  await press("Press to add")
  await says("Adding")
  await pass(500)
  await press("Press to finish")
  await says("This device has no room to keep your loop.")
  await picture("no-room")
  await page.evaluate(TAKES)
  await press("Stop")
  await says(KEPT)
  await page.evaluate(REFUSES("InvalidStateError"))
  await press("Undo")
  await says("Your browser does not keep your loop.")
  await picture("not-kept")
  await page.evaluate(TAKES)
  await press("Put it back")
  await says(KEPT)

  // Another tab of the same device, which goes on from the loop and keeps its own.
  await page.evaluate(TAB)
  await tab("Press to play")
  await tab("Press to add")
  await pass(500)
  await tab("Press to finish")
  await says("Another tab changed what this device keeps")
  await picture("another-tab")
  await press("Press to play")
  await says(KEPT)
  await press("Stop")
  await says("Stopped")
  await says(KEPT)

  // Who clears the loop in front of them does not mean the one that the other tab keeps.
  await tab("Press to add")
  await pass(500)
  await tab("Press to finish")
  await says("Another tab changed what this device keeps")
  const theirs = await things()
  await press("Clear")
  await says("The loop is cleared.")
  await pass(500)
  await picture("cleared-beside-another-tab")
  assert.equal(await things(), theirs, "the loop of the other tab is as it was")
  assert.ok(!(await page.evaluate<string>("document.body.innerText")).includes("Another tab"), "nothing is said of a loop that is cleared")
  assert.ok(await page.evaluate(`document.querySelector("iframe").contentDocument.body.textContent.includes(${JSON.stringify(KEPT)})`), "the other tab keeps its loop")
  await page.navigate(address)
  await says("Your loop is still here.")
  await press("Press to play")
  await says("Playing")
  await press("Stop")
  await says("Stopped")
  await press("Clear")
  await says("The loop is cleared.")
  await pass(300)
  await page.navigate(address)
  await says("press again to hear it come round")
  await picture("forgotten")
  assert.equal(await things(), 1, "of a loop that was cleared the device has only that it is over")
  await page.navigate(address)
  await says("press again to hear it come round")
  await pass(300)
  assert.equal(await things(), 1, "and it says so once")
})

scene("a button acts when the finger comes down, and what stands under the finger then is not pressed", async () => {
  await fresh()
  await press("Press to record")
  await says("Recording")
  await pass(300)
  const [disc, stop] = [await middle('document.querySelector(".disc")'), await middle('document.querySelector(".place + .place")')]
  await page.pointer("Down", disc, "Finger")
  await says("Playing")
  await page.pointer("Up", disc, "Finger")
  await pass(300)
  await says("Playing")
  await page.pointer("Down", stop, "Finger")
  await says("Stopped")
  await page.pointer("Up", stop, "Finger")
  await page.press(" ")
  await says("Playing")
})

// Each way holds the disc down long after it lands: a loop that closed as it was let go would be that much too long.
const HELD = 600

scene("the loop closes as the finger lands or the key goes down, and what is held acts once", async () => {
  const held = (key: string) => async (): Promise<() => Promise<void>> => {
    await page.key("Down", key)
    // As a held key repeats.
    for (let n = 0; n < 4; n++) {
      await pass(HELD / 4)
      await page.key("Repeat", key)
    }
    return () => page.key("Up", key)
  }
  const focus = async (): Promise<void> => {
    const reached = 'document.activeElement.matches(".press :focus-visible")'
    for (let n = 0; n < 8 && !(await page.evaluate<boolean>(reached)); n++) await page.press("Tab")
    assert.ok(await page.evaluate(reached), "Tab does not reach the disc")
  }
  const ways = {
    finger: async (): Promise<() => Promise<void>> => {
      const disc = await middle('document.querySelector(".disc")')
      await page.pointer("Down", disc, "Finger")
      await pass(HELD)
      return () => page.pointer("Up", disc, "Finger")
    },
    space: held(" "),
    enter: held("Enter"),
    // The disc has the keyboard's focus, and so the key is the button's own.
    "space on the focused disc": async (): Promise<() => Promise<void>> => (await focus(), held(" ")()),
    "enter on the focused disc": async (): Promise<() => Promise<void>> => (await focus(), held("Enter")()),
  }
  for (const [name, down] of Object.entries(ways)) {
    await fresh()
    await press("Press to record")
    await says("Recording")
    await pass(1_500)
    const up = await down()
    await says("Press to add")
    await up()
    await pass(4_000)
    const heard = await page.evaluate<Heard>(LISTEN)
    assert.ok(Math.abs(heard.closed) < 0.006 * heard.rate, `${name}: the loop closes ${heard.closed} samples from where it was pressed`)
    assert.ok(heard.laterTurns > 0.5, `${name}: ${heard.laterTurns} later turns`)
    // A second press would have added a layer.
    assert.equal(heard.wrong, 0, name)
    await says("Press to add")
  }
  // The browser asks for the microphone only at a whole press, so on a silent page the finger acts as it is lifted.
  await fresh()
  await page.waitFor('document.querySelector(".disc") !== null')
  const disc = await middle('document.querySelector(".disc")')
  await page.pointer("Down", disc, "Finger")
  await pass(HELD)
  assert.equal(await page.evaluate("window.sounding === undefined"), true, "the sound began before the finger was lifted")
  await page.pointer("Up", disc, "Finger")
  await says("Recording")
  // A held key asks once, also where it was refused and the disc can be pressed again while the key is still down.
  for (const [key, focused] of [[" ", false], ["Enter", false], [" ", true], ["Enter", true]] as const) {
    await fresh()
    await page.waitFor('document.querySelector(".disc") !== null')
    await microphone('(window.asks = (window.asks ?? 0) + 1, Promise.reject(new DOMException("no", "NotAllowedError")))')
    if (focused) await focus()
    const up = await held(key)()
    await up()
    await says("does not let this page use the microphone")
    assert.equal(await page.evaluate("window.asks"), 1, `${JSON.stringify(key)}${focused ? " on the focused disc" : ""} asked again`)
  }
})

// Raw presses, which nothing aims again: each comes as soon as a hand would give it, the first as soon as the page is open.
scene("presses on the disc in quick succession are all taken, the first one on the page too", async () => {
  await fresh()
  await page.waitFor('document.querySelector(".disc") !== null')
  const disc = await middle('document.querySelector(".disc")')
  const tap = async (): Promise<void> => {
    await page.pointer("Down", disc, "Finger")
    await pass(80)
    await page.pointer("Up", disc, "Finger")
  }
  await tap()
  for (const comes of ["Press to loop", "Press to add", "Press to finish", "Press to add", "Press to finish"]) {
    await says(comes)
    // A recording has a tenth of a second at least.
    await pass(150)
    await tap()
  }
  await says("Press to add")
})

scene("the browser asks, and there is no microphone", async () => {
  await fresh()
  await microphone("new Promise(() => {})")
  await press("Press to record")
  await says("Recording starts when you allow it.")
  await picture("asking")
  assert.deepEqual((await page.heard(".face")).filter(words => words === "Waiting"), ["Waiting"])
  await fresh()
  await microphone('Promise.reject(new DOMException("no", "NotAllowedError"))')
  await press("Press to record")
  await says("does not let this page use the microphone")
  await picture("refused")
  await fresh()
  await microphone('Promise.reject(new DOMException("none", "NotFoundError"))')
  await press("Press to record")
  await says("No microphone answers.")
  await picture("no-microphone")
  // A fault that is not the microphone's is not called one.
  await fresh()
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
  await fresh()
  await page.evaluate(ROOM)
  await press("Press to record")
  await says("Recording")
  await pass(1_000)
  await press("Press to loop")
  await says("The microphone hears the loop.")
  await picture("speaker-leaks")
  // The strings bring no old layers with them.
  await page.clickText("[role=option]", "Strings")
  await says("Use a MIDI keyboard")
  assert.ok(!(await page.evaluate<boolean>('document.body.innerText.includes("hears the loop")')), "the warning stands beside the strings")
  await page.clickText("[role=option]", "Microphone")
  await says("The microphone hears the loop.")
  await press("Stop")
  await says("Stopped")
  await page.evaluate("person.stop()")
  await press("Do layers sound late?")
  await pass(500)
  await page.evaluate("void (tapped.length = 0)")
  await press("Play five clicks")
  await says("Listening for five clicks.")
  assert.equal(await page.evaluate("document.querySelector('[role=option]')"), null, "the strings can be chosen among the clicks")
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

  await fresh()
  await press("Press to record")
  await says("Recording")
  await pass(300)
  await press("Stop")
  await press("Do layers sound late?")
  assert.ok(Math.abs((await read(LATE)) - found) < 0.001, "the device is remembered")
  await page.evaluate("localStorage.clear()")
})

scene("the page is away, the sound is held up, falls behind, and ends", async () => {
  await fresh()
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
  await page.evaluate("void (MessagePort.prototype.postMessage = function () { at_once.call(this, new Uint8Array(13).fill(255)) })")
  await press("Stop")
  await says("The sound broke")
  await page.waitFor("sounding.state === 'closed'")
  await picture("broken")
})

scene("a press that is late beyond the limit and lost nothing says nothing of a loss", async () => {
  await fresh()
  // A device this late gives a recording that much longer to be told of.
  await page.evaluate(`localStorage.setItem("flooper-late", "0.3")`)
  await page.navigate(address)
  await page.evaluate(`void (window.at_once = MessagePort.prototype.postMessage, MessagePort.prototype.postMessage = function (...message) {
    setTimeout(() => at_once.apply(this, message), 1150)
  })`)
  await press("Press to record")
  await says("Recording")
  await pass(2_000)
  await page.evaluate("void (MessagePort.prototype.postMessage = at_once)")
  assert.ok(await page.evaluate(`!document.body.innerText.includes("fell behind")`))
  await press("Stop")
  await says("Stopped")
  await press("Do layers sound late?")
  const [worst, limit] = [await read(/worst ([0-9.]+) s/), await read(/limit ([0-9.]+) s/)]
  assert.ok(worst > limit && worst < limit + 0.3, `the press was ${worst} s late, and the limit is ${limit} s`)
  await page.evaluate("localStorage.clear()")
})

scene("a recording that nobody ends loops after a minute, and the page says so when it is heard", async () => {
  await fresh()
  await press("Press to record")
  await says("Recording")
  // The sound stands for a while and nobody says so, and the page's clock runs on.
  await page.evaluate("void (window.unsaid = true, sounding.suspend())")
  await pass(1_500)
  await page.evaluate("void sounding.resume()")
  await page.waitFor(`document.body.innerText.includes("Playing")`, { timeout: 90_000 })
  const at = await page.evaluate<number>("heardAt(performance.now()) - tapBegan")
  assert.ok(at >= 60 * 48_000, `it plays when ${at} samples were heard`)
  // The longest loop is kept too, and comes back.
  const [asked, underruns] = [Date.now(), "sounding.playbackStats?.underrunEvents"]
  const before = await page.evaluate<number>(underruns)
  await page.waitFor(`document.body.innerText.includes("This device keeps your loop.")`, { timeout: 30_000 })
  console.log(`a loop of a minute is kept in ${Date.now() - asked} ms, and the sound was not ready ${(await page.evaluate<number>(underruns)) - before} times`)
  const closed = Date.now()
  await page.navigate(address)
  await page.waitFor(`document.body.innerText.includes("Your loop is still here.")`, { timeout: 30_000 })
  console.log(`and is there ${Date.now() - closed} ms after the page is opened`)
})

// What the set of now holds, written as the pages before this one wrote it, under `name`: the same things, under its one
// mark. The set of now is then gone, or empty as on a device that has opened it, or stays as where a page ended after it kept
// the root and before it emptied the old one.
const writtenBefore = async (name: string, now_: "Gone" | "Empty" | "Stays" = "Gone"): Promise<void> => {
  await page.navigate(`${address}worklet.js`)
  await page.evaluate(`(async () => {
    ${DB}
    const now = await got(indexedDB.open("kept flooper"))
    const read = now.transaction(["things", "mark"])
    const [mark, keys, values] = await Promise.all([got(read.objectStore("mark").get("set")), got(read.objectStore("things").getAllKeys()), got(read.objectStore("things").getAll())])
    if (${JSON.stringify(now_)} === "Empty") {
      const emptied = now.transaction(["things", "mark"], "readwrite")
      emptied.objectStore("things").clear()
      emptied.objectStore("mark").delete(IDBKeyRange.bound([], [[]]))
      await new Promise(done => (emptied.oncomplete = done))
    }
    now.close()
    const request = indexedDB.open(${JSON.stringify(name)})
    request.onupgradeneeded = () => ["things", "mark"].forEach(store => request.result.createObjectStore(store))
    const before = await got(request)
    const write = before.transaction(["things", "mark"], "readwrite")
    write.objectStore("mark").put(mark, "mark")
    keys.forEach((key, n) => write.objectStore("things").put(values[n], key))
    await new Promise(done => (write.oncomplete = done))
    before.close()
    if (${JSON.stringify(now_)} === "Gone") await got(indexedDB.deleteDatabase("kept flooper"))
  })()`)
  await page.navigate(address)
}

scene("a loop in a set of before is heard, becomes the root once, and nothing of it is lost", async () => {
  await fresh()
  await press("Press to record")
  await says("Recording")
  await pass(1_000)
  await press("Press to loop")
  await says("Playing")
  await pass(3_000)
  const { length, rate } = await page.evaluate<Heard>(LISTEN)
  await press("Press to add")
  await says("Adding")
  await pass(500)
  await press("Press to finish")
  await says("Playing")
  await says(KEPT)
  const layered = await nextTurnOf(length, rate)
  const kept = await thingsIn("kept flooper")
  const heardAgain = async (): Promise<void> => {
    await says("Your loop is still here.")
    await press("Press to play")
    await says("Playing")
    assert.ok(same(layered, await firstTurnOf(length, rate)), "the loop is the one that was kept, with its layer")
  }
  const carriedTo = async (before: string, inRoot = kept): Promise<void> => {
    await page.waitFor(`(async () => {
      ${DB}
      const keys = async name => (await got((await got(indexedDB.open(name))).transaction("things").objectStore("things").getAllKeys())).filter(([, , place]) => place === 0).length
      return (await keys(${JSON.stringify(before)})) === 0
    })()`)
    if (inRoot > 0) assert.equal(await thingsIn("kept flooper"), inRoot, "the root has all of the loop")
  }

  // Only the second set is there. Keys play it, as they play any loop.
  await writtenBefore("kept flooper 1")
  await says("Your loop is still here.")
  await carriedTo("kept flooper 1")
  await picture("old-loop")
  await page.press(" ")
  await says("Playing")
  await picture("old-loop-after-a-key")
  assert.ok(same(layered, await firstTurnOf(length, rate)), "the loop is the one that was kept, with its layer")

  // The device has no room, to open a set or to keep in one: the loop is heard, and stays where it was until there is.
  for (const now of ["Gone", "Empty"] as const) {
    await page.evaluate('void localStorage.setItem("full", "full")')
    await writtenBefore("kept flooper 0", now)
    await heardAgain()
    assert.equal(await thingsIn("kept flooper 0"), kept, "nothing is taken from the old set")
    await page.evaluate('void localStorage.removeItem("full")')
    await page.navigate(address)
    await carriedTo("kept flooper 0")
    await heardAgain()
  }

  // The page ended between the root and the emptying.
  await writtenBefore("kept flooper 1", "Stays")
  await carriedTo("kept flooper 1")
  await heardAgain()

  // Cleared, and nothing comes back.
  await press("Stop")
  await says("Stopped")
  await press("Clear")
  await says("The loop is cleared.")
  await says(PRIVATE)
  await pass(500)
  // It needs no room to be forgotten, also where it was cleared the old way.
  await page.evaluate('void localStorage.setItem("full", "full")')
  await writtenBefore("kept flooper 0")
  await says("press again to hear it come round")
  await carriedTo("kept flooper 0", 0)
  await page.evaluate('void localStorage.removeItem("full")')
})
