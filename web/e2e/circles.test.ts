// The page to try many circles, played on a phone: each state that a person can meet, pictured, and what has to stand still.
// What the circles mean is tested in `crates/circles`; here the page's words are those of the same circles, and there is sound.

import assert from "node:assert/strict"
import { join } from "node:path"
import { SHOTS } from "../harness/harness"
import { built } from "./built"
import { NAMED, named } from "./named"
import { TAPPED, TAPS } from "./tap"

const { address, page, scene } = await built("circles")

await page.beforeEveryDocument(TAPS)

const circles = `${address}circles/`
const pass = (ms: number): Promise<void> => page.evaluate(`new Promise(passed => setTimeout(passed, ${ms}))`)
const press = (name: string): Promise<void> => page.clickNode(named(name))
/** Until a button has this name. */
const can = (name: string): Promise<void> => page.waitFor(`${named(name)} !== undefined`, { timeout: 15_000 })
const word = (words: string): Promise<void> => page.waitFor(`document.querySelector(".word").textContent === ${JSON.stringify(words)}`, { timeout: 15_000 })
const starting = async (many: string): Promise<void> => {
  await page.navigate("about:blank")
  await page.navigate(`${circles}#${many}`)
  await page.waitFor(`document.querySelector(".disc") !== null`)
}

/** Nothing is cut off at the sides. */
const picture = async (name: string): Promise<void> => {
  await page.screenshot(join(SHOTS, `circles-${name}.png`))
  assert.ok(await page.evaluate("document.documentElement.scrollWidth <= innerWidth"), `${name}: the page is wider than the window`)
}

/** Where everything that can be pressed stands, by its place in the page and not by its words. */
const places = (): Promise<readonly string[]> =>
  page.evaluate(`[".press button", ".makes > *", ".cell"].flatMap(part => [...document.querySelectorAll(part)].map((one, n) => { const { x, y, width, height } = one.getBoundingClientRect(); return [part, n, x, y, width, height].join(" ") }))`)
/** How loud the last tenth of a second was. */
const loud = (): Promise<number> =>
  page.evaluate(`(() => {${TAPPED}
    return out.subarray(-4800).reduce((most, x) => Math.max(most, Math.abs(x)), 0)
  })()`)

scene("the first circle is the page of today, and a second one is cut to the turn", async () => {
  await starting("0")
  await picture("nothing")
  const before = await page.evaluate("document.querySelectorAll('.cell').length")
  assert.equal(before, 0)
  // What is pressed before the sound has begun is recorded from its beginning on. Until then nothing ends it.
  await page.evaluate("(() => { const real = window.fetch; window.fetch = (...what) => new Promise(goes => (window.goes = () => goes(real(...what)))) })()")
  await press("Press to record")
  await word("Soon")
  await pass(400)
  await picture("begins")
  await page.press("n")
  await word("Soon")
  await page.evaluate("goes()")
  await can("Press to finish")
  await pass(1900)
  await picture("first")
  const disc = (await places())[0]
  await press("Press to finish")
  await can("New")
  await pass(300)
  await picture("one")
  assert.ok((await loud()) > 0.01, "it is heard")

  const stood = await places()
  assert.equal(stood[0], disc, "the disc did not move when the shelf came")
  await press("New")
  await can("Finish")
  await pass(700)
  await picture("new")
  await can("Press for 2 turns")
  await picture("new-longer")
  assert.deepEqual(await places(), stood, "nothing moved while it recorded")
  await press("Finish")
  await word("Recording")
  await picture("filling")
  await press("New")
  await word("Soon")
  await picture("soon")
  await press("The turn fills first")
  await word("Recording")
  await can("Press to add a layer")
  await picture("two")
  assert.deepEqual((await places()).slice(0, stood.length), stood, "what was there before stands where it was")
})

scene("one circle: off and on at the turn, louder, a layer, undo, clear, put back", async () => {
  await starting("5")
  await picture("five-before")
  await press("Press to play all")
  await word("Playing")
  await pass(500)
  await picture("five")
  await press("Circle 3, 4 turns, on")
  await can("Circle 3, 4 turns, turns off at the turn")
  await pass(200)
  await picture("off-soon")
  // Before the turn a second press takes the first one back.
  await press("Circle 3, 4 turns, turns off at the turn")
  await can("Circle 3, 4 turns, on")
  await press("Circle 3, 4 turns, on")
  await can("Circle 3, 4 turns, off")
  await picture("off")
  await pass(300)
  await press("Circle 3, 4 turns, off")
  await can("Circle 3, 4 turns, turns on at the turn")
  await pass(200)
  await picture("on-soon")
  await press("Circle 3, 4 turns, turns on at the turn")
  await can("Circle 3, 4 turns, off")
  await press("Open circle 3")
  await can("Clear")
  await picture("open-off")
  await press("Clear")
  await word("Cleared")
  await picture("cleared")
  await press("Press to put it back")
  await can("Press to turn on")
  await picture("put-back")

  await press("Open circle 2")
  for (let times = 0; times < 20 && (await page.evaluate(`${named("Louder")} !== undefined`)); times++) await press("Louder")
  await can("Loudest")
  await picture("loudest")
  for (let times = 0; times < 20 && (await page.evaluate(`${named("Softer")} !== undefined`)); times++) await press("Softer")
  await can("Softest")
  await picture("softest")
  for (let times = 0; times < 9; times++) await press("Louder")
  await press("Press to add a layer")
  await word("Adding")
  await pass(900)
  await picture("adding")
  await press("Press to finish")
  await can("Undo layer")
  await picture("layered")
  await press("Undo layer")
  await can("Put back")
  await picture("undone")

  await press("Stop all")
  await word("Stopped")
  await pass(600)
  await picture("stopped")
  assert.ok((await loud()) < 0.001, "nothing is heard")
  await press("Play all")
  await word("Playing")
})

scene("the last turn is kept after it was played", async () => {
  await starting("2")
  await press("Press to play all")
  await press("Press to add a layer")
  await can("Press to finish")
  await press("Press to finish")
  await can("Keep the last turn")
  await page.waitFor(`!${named("Keep the last turn")}.matches("[aria-disabled], [data-waiting], [disabled]")`, { timeout: 15_000 })
  await picture("keep-before")
  await press("Keep the last turn")
  await page.waitFor("document.querySelectorAll('.cell').length === 3")
  await can("Press to add a layer")
  await picture("kept")
  await press("For the trial")
  await press("Nobody")
  await pass(300)
  const [shelf, trial] = await page.evaluate<readonly number[]>(`[document.querySelector(".makes").getBoundingClientRect().bottom, document.querySelector(".trial").getBoundingClientRect().top]`)
  assert.ok(shelf! <= trial!, "the part for the trial opens below the shelf")
  await picture("nobody")
})

scene("there is no more room, and then there is", async () => {
  await starting("almost-full")
  await picture("almost-full")
  await press("New")
  await can("Finish")
  await can("No room")
  await picture("full")
})

scene("the keys do what the buttons do", async () => {
  await starting("5")
  await page.press("s")
  await word("Playing")
  // A press this soon after a turn would mean the turn that was.
  await pass(300)
  await page.press("1")
  await page.waitFor(`[...document.querySelectorAll("button")].map(${NAMED}).some(name => name.startsWith("Circle 1,") && name.endsWith("turns off at the turn"))`)
  await page.press("n")
  await can("Finish")
  await page.press("n")
  await page.press("s")
  await word("Stopped")
})

scene("12 and 30 circles, and a wide window", async () => {
  for (const many of ["12", "30"]) {
    await starting(many)
    await press("Press to play all")
    await press("Open circle 4")
    await press(await page.evaluate(`[...document.querySelectorAll(".cell:nth-child(4) button")].map(${NAMED})[0]`))
    await pass(600)
    await picture(many)
  }
  await page.viewport(1280, 900)
  for (const many of ["0", "5", "12", "30"]) {
    await starting(many)
    if (many !== "0") {
      await press("Press to play all")
      await press("Open circle 2")
      await press("Press to add a layer")
      await pass(900)
    }
    await picture(`wide-${many}`)
  }
  await page.viewport(390, 844)
})

scene("the sound ends", async () => {
  await starting("2")
  await page.evaluate("(() => { const Plays = AudioWorkletNode; window.AudioWorkletNode = class extends Plays { constructor(...given) { super(...given); window.player ??= this } } })()")
  await press("New")
  await can("Finish")
  await page.waitFor("window.player !== undefined")
  await page.evaluate("player.onprocessorerror(new Event('processorerror'))")
  await word("No sound")
  // The keys have nothing to do either.
  await page.press("n")
  await page.press("s")
  await word("No sound")
  await picture("broke")
})
