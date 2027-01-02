// The page to try many circles, played on a phone and in a wide window: each state that a person can meet, pictured, and what
// has to stand still. What the circles mean is tested in `crates/circles`; here a press is heard, at once.

import assert from "node:assert/strict"
import { join } from "node:path"
import { SHOTS } from "../harness/harness"
import { built } from "./built"
import { named } from "./named"
import { TAPPED, TAPS } from "./tap"

// A phone, and beside it a browser with a mouse, where each button has its key on it.
const { address, microphone, page, scene } = await built("circles", ["--blink-settings=primaryHoverType=1,availableHoverTypes=1,primaryPointerType=2,availablePointerTypes=2"])

await page.beforeEveryDocument(TAPS)
const desk = await built("circles on a desk", ["--blink-settings=primaryHoverType=2,availableHoverTypes=2,primaryPointerType=4,availablePointerTypes=4"])

const circles = `${address}circles/`
const pass = (ms: number): Promise<void> => page.evaluate(`new Promise(passed => setTimeout(passed, ${ms}))`)
const press = (name: string, on = page): Promise<void> => on.clickNode(named(name))
/** Until a button has this name. */
const can = (name: string, on = page): Promise<void> => on.waitFor(`${named(name)} !== undefined`, { timeout: 15_000 })
const cannot = async (name: string): Promise<void> => assert.ok(await page.evaluate(`${named(name)} === undefined`), `${name} is not offered`)
/** Until the line says this. */
const line = (words: string): Promise<void> => page.waitFor(`document.querySelector(".words").textContent === ${JSON.stringify(words)}`, { timeout: 15_000 })
const starting = async (many: string, on = page): Promise<void> => {
  await on.navigate("about:blank")
  await on.navigate(`${circles}#${many}`)
  await on.waitFor("document.querySelector('.cell') !== null")
}
const playing = async (many: string, on = page): Promise<void> => {
  await starting(many, on)
  await press("Play again", on)
  await can("Stop all", on)
}
/** A tune on the strings, with the letters. */
const tune = async (keys: string): Promise<void> => {
  for (const key of keys) {
    await page.key("Down", key)
    await pass(180)
    await page.key("Up", key)
    await pass(60)
  }
}

/** The strings again. The choice that is made already cannot be pressed, so it waits until this one is. */
const strings = async (): Promise<void> => {
  await press("Strings")
  await page.waitFor("document.querySelector('.keys') !== null")
}

/** Nothing is cut off at the sides, and no circle is smaller than a finger. */
const picture = async (name: string, on = page): Promise<void> => {
  await on.screenshot(join(SHOTS, `circles-${name}.png`))
  assert.ok(await on.evaluate("document.documentElement.scrollWidth <= innerWidth"), `${name}: the page is wider than the window`)
  const least = await on.evaluate<number>("Math.min(...[...document.querySelectorAll('.cell button')].map(one => one.getBoundingClientRect().width))")
  assert.ok(least >= 44, `${name}: a circle is ${least} wide`)
}

/** Where the things under the circles stand. */
const under = (): Promise<string> =>
  page.evaluate(`[".cells", ".about", ".can", ".instrument"].map(part => { const { x, y, width } = document.querySelector(part).getBoundingClientRect(); return [part, x, y, width].join(" ") }).join()`)
/** Where a circle stands, once it has come to rest. */
const stands = (nth: number): Promise<string> =>
  page.evaluate(`(() => { const { style } = document.querySelectorAll(".cell")[${nth}]; return [style.left, style.top, style.width].join(" ") })()`)
/** How loud the last tenth of a second was. */
const loud = (): Promise<number> =>
  page.evaluate(`(() => {${TAPPED}
    return out.subarray(-4800).reduce((most, x) => Math.max(most, Math.abs(x)), 0)
  })()`)

scene("somebody new makes two circles and silences one", async () => {
  await starting("0")
  await line("Empty circle")
  await picture("1-empty")
  const before = await under()

  await press("Record a new circle")
  await line("Recording circle 1")
  await tune("adghg")
  await picture("2-records")
  await press("Finish circle 1")
  await line("Circle 1 plays · 100 %")
  await can("Record a new circle")
  await pass(700)
  await picture("3-plays")

  await press("Record a new circle")
  await line("Recording circle 2")
  const stood = await stands(1)
  await tune("gh")
  await picture("4-records-second")
  assert.equal(await stands(1), stood, "nothing moves while a circle is recorded")
  await press("Finish circle 2")
  await picture("5-fills")
  await line("Circle 2 plays · 100 %")
  await pass(700)
  await picture("6-two")

  await press("Silence circle 1")
  await line("Circle 1 is silent · 100 %")
  await pass(300)
  await picture("7-silent")
  await press("Silence circle 2")
  await pass(300)
  assert.ok((await loud()) < 0.001, "both are silent at once")
  await press("Play circle 1")
  await pass(1500)
  assert.ok((await loud()) > 0.001, "the first is heard again")
  assert.equal(await under(), before, "nothing under the circles has moved")
})

scene("all that can be done with one circle stands in the line, and the focus moves without a sound of it", async () => {
  await starting("5")
  await picture("stopped")
  await press("Play again")
  await press("The circle after")
  await line("Circle 2 plays · 70 %")
  await press("The circle after")
  await line("Circle 3 plays · 100 %")
  await can("Silence circle 3")
  await picture("line")

  await press("Softer")
  await line("Circle 3 plays · 90 %")
  await press("Louder")
  await line("Circle 3 plays · 100 %")
  await press("Add a layer")
  await line("Recording a layer on circle 3")
  await cannot("Louder")
  await cannot("Stop all")
  await tune("dgh")
  await picture("layer")
  await press("Done")
  await can("Undo layer")
  await pass(600)
  await picture("layered")
  await press("Undo layer")
  await can("Redo layer")
  await picture("undone")
  await press("Redo layer")
  await can("Undo layer")

  await press("Clear")
  // The empty circle stands where the cleared one stood, and so does the way back.
  await line("Empty circle")
  await pass(400)
  await picture("cleared")
  await press("Bring back")
  await can("Silence circle 3")

  await press("Stop all")
  await pass(300)
  assert.ok((await loud()) < 0.001, "nothing is heard")
})

scene("the keys do all that the buttons do", async () => {
  await starting("5")
  await page.press("p")
  await can("Stop all")
  await page.press("2")
  await line("Circle 2 plays · 70 %")
  await page.press(" ")
  await line("Circle 2 is silent · 70 %")
  // On and off is as quick as the fingers are.
  await page.press(" ")
  await page.press(" ")
  await page.press(" ")
  await line("Circle 2 plays · 70 %")
  await page.press("+")
  await line("Circle 2 plays · 80 %")
  await page.press("-")
  await line("Circle 2 plays · 70 %")
  await page.press("r")
  await line("Recording a layer on circle 2")
  await page.press("Escape")
  await line("Circle 2 plays · 70 %")
  await cannot("Undo layer")
  await page.press("ArrowRight")
  await line("Circle 3 plays · 100 %")
  await page.press("x")
  await line("Empty circle")
  await cannot("Silence circle 3")
  await page.press("b")
  await can("Silence circle 3")
  for (let times = 0; times < 9; times++) await page.press("ArrowRight")
  await page.press("Enter")
  await line("Recording circle 6")
  await page.press("Escape")
  await cannot("Silence circle 6")
  await page.press("p")
  await can("Play again")
})

scene("there is no more room, and then there is", async () => {
  await playing("almost-full")
  for (let times = 0; times < 12 && (await page.evaluate(`${named("No new circle now")} === undefined`)); times++) {
    await press("Record a new circle")
    await can("Done")
    await press("Done")
    await page.waitFor(`${named("Done")} === undefined`, { timeout: 15_000 })
  }
  await can("No new circle now")
  for (let times = 0; times < 20; times++) await page.press("ArrowRight")
  await line("No room for another circle. Clear one to make room.")
  await picture("full")
  await page.press("1")
  await page.press("x")
  await can("Record a new circle")
})

scene("the microphone, and when there is none", async () => {
  await starting("0")
  const before = await under()
  await press("Microphone")
  await page.waitFor("document.querySelector('.note').textContent.startsWith('Sing or play')")
  await pass(300)
  await picture("microphone")
  assert.equal(await under(), before, "nothing has moved for the microphone")

  // The person chooses the strings while the browser asks, and says yes after that.
  await strings()
  await microphone("new Promise(allow => (window.allow = allow))")
  await press("Microphone")
  await page.waitFor("window.allow !== undefined")
  await strings()
  const left = await page.evaluate(`(async () => {
    const stream = new AudioContext().createMediaStreamDestination().stream
    allow(stream)
    await new Promise(passed => setTimeout(passed, 100))
    return stream.getTracks().map(track => track.readyState).join()
  })()`)
  assert.equal(left, "ended", "nobody listens to it")
  await microphone("Promise.reject(new DOMException('no', 'NotAllowedError'))")
  await press("Microphone")
  await page.waitFor("document.querySelector('.note').textContent.startsWith('No microphone. Allow it')")
  await picture("refused")
  assert.equal(await under(), before, "nothing has moved for the answer")
})

scene("12 and 30 circles, and the dark", async () => {
  for (const many of ["12", "30"]) {
    await playing(many)
    await page.press("4")
    await page.press(" ")
    await pass(600)
    await picture(many)
  }
  await page.colorScheme("dark")
  await playing("5")
  await pass(600)
  await picture("dark")
  await page.colorScheme(null)
})

desk.scene("a wide window", async () => {
  const { page } = desk
  await page.viewport(1280, 800)
  for (const [scheme, suffix] of [["light", ""], ["dark", "-dark"]] as const) {
    await page.colorScheme(scheme)
    await starting("0", page)
    await picture(`wide-0${suffix}`, page)
    for (const many of ["5", "30"]) {
      await playing(many, page)
      await page.press("3")
      await pass(600)
      await picture(`wide-${many}${suffix}`, page)
    }
  }
})

scene("the sound ends", async () => {
  await starting("2")
  await page.evaluate("(() => { const Plays = AudioWorkletNode; window.AudioWorkletNode = class extends Plays { constructor(...given) { super(...given); window.player ??= this } } })()")
  await press("Play again")
  await can("Stop all")
  const before = await under()
  await page.waitFor("window.player !== undefined")
  await page.evaluate("player.onprocessorerror(new Event('processorerror'))")
  await line("The sound ended. Open this page again.")
  await cannot("Microphone")
  await picture("broke")
  assert.equal(await under(), before, "nothing has moved for the words")
  // The keys have nothing to do either.
  await page.press("p")
  await page.press(" ")
  await line("The sound ended. Open this page again.")
})

/** The line says `words`, whatever page it is on. */
const says = (words: string, on: typeof page): Promise<void> => on.waitFor(`document.querySelector(".words").textContent === ${JSON.stringify(words)}`, { timeout: 15_000 })
/** Two circles are played, then a third is made of them: the first is silenced while it is recorded. */
const composite = async (on: typeof page, suffix: string): Promise<void> => {
  const play = async (keys: string): Promise<void> => {
    for (const key of keys) {
      await on.key("Down", key)
      await pass(180)
      await on.key("Up", key)
      await pass(60)
    }
  }
  await starting("0", on)
  for (const [nth, keys] of [[1, "adghg"], [2, "gh"]] as const) {
    await press("Record a new circle", on)
    await says(`Recording circle ${nth}`, on)
    await play(keys)
    await press(`Finish circle ${nth}`, on)
    await can("Record a new circle", on)
  }
  await pass(2000)
  await press("Record a new circle", on)
  await says("Recording circle 3", on)
  await pass(300)
  await press("Silence circle 1", on)
  await can("Play circle 1", on)
  await pass(500)
  await press("Play circle 1", on)
  await can("Silence circle 1", on)
  await play("k")
  await picture(`in-1-records${suffix}`, on)
  await press("Finish circle 3", on)
  await picture(`in-2-on-its-way${suffix}`, on)
  await says("Circle 3 plays · 100 %", on)
  await can("Play circle 1", on)
  await pass(1500)
  await picture(`in-3-done${suffix}`, on)
  assert.ok((await on.evaluate<number>("document.querySelectorAll('.has .one').length")) === 1, "circle 3 has one circle in it")
  await press("Take 1 out", on)
  await can("Silence circle 1", on)
  await pass(1000)
  await picture(`in-8-taken-out${suffix}`, on)
  await press("Put 1 in", on)
  await can("Play circle 1", on)
  await press("Open", on)
  await says("In circle 3", on)
  await pass(500)
  await picture(`in-4-open${suffix}`, on)
  await press("Silence the part of circle 1", on)
  await can("Play the part of circle 1", on)
  await pass(500)
  await picture(`in-5-silent-part${suffix}`, on)
  await press("Record the taps again", on)
  await says("Tap circle 3’s circles", on)
  await press("Play the part of circle 1", on)
  await picture(`in-6-taps${suffix}`, on)
  await can("Record the taps again", on)
  await pass(500)
  await picture(`in-7-tapped${suffix}`, on)
  await press("All circles", on)
  await says("Circle 3 plays · 100 %", on)
}

scene("a circle made of circles", async () => {
  await composite(page, "")
})

desk.scene("a circle made of circles, in a wide window", async () => {
  await desk.page.viewport(1280, 800)
  await composite(desk.page, "-wide")
})
