// The page of one key, on a phone: strike it, hear it, read its equations, open a definition, strike again; then each
// other state that a person can meet, pictured. What is drawn is what was played: the first output of the circuit that the
// page runs once more has the bits of the samples that the audio thread gave, which are tapped where they go to the
// loudspeaker.

import assert from "node:assert/strict"
import { join } from "node:path"
import { SHOTS } from "../harness/harness"
import { built } from "./built"
import { named } from "./named"
import { TAPPED, TAPS } from "./tap"

const { address, middle, page, scene } = await built("string")

await page.beforeEveryDocument(TAPS)
// What the page draws from is what the module gives on the page's own thread, so it is read there. A record that
// goes in and is not the one at rest is the next stroke that the audio thread told of.
await page.beforeEveryDocument(`
  window.strokes = []
  window.changes = []
  const Plays = AudioWorkletNode
  window.AudioWorkletNode = class extends Plays {
    constructor(context, name, options) {
      super(context, name, options)
      if (name !== "circuit") return
      window.player = this
      const { gives, heard, rest } = options.processorOptions.eye
      let stroke = -1
      this.port.addEventListener("message", ({ data: { type, form, frame, state, act } }) => type === "Changed" ? changes.push({ frame, form }) : strokes.push({ frame, state, act, drawn: [] }))
      WebAssembly.Instance = class extends WebAssembly.Instance {
        get exports() {
          const { memory, 0: run, 1: tune } = super.exports
          return { memory, 1: tune, 0: (input, output, ticks) => {
            const first = new Uint8Array(memory.buffer, input, rest.length)
            if (first.some((byte, n) => byte !== rest[n])) stroke++
            run(input, output, ticks)
            const all = new Uint32Array(memory.buffer, output, ticks * gives / 4)
            for (let n = 0; n < ticks; n++) strokes[stroke].drawn.push(all[(n * gives + heard) / 4])
          } }
        }
      }
    }
  }`)

const string = `${address}string/`
const pass = (ms: number): Promise<void> => page.evaluate(`new Promise(passed => setTimeout(passed, ${ms}))`)
const says = (words: string): Promise<void> => page.waitFor(`document.body.innerText.includes(${JSON.stringify(words)})`)
const strike = (how: "Softly" | "Firmly" | "Hard"): Promise<void> => page.clickNode(named(how))
const struck = (count: number): Promise<void> => page.waitFor(`strokes.length === ${count}`)
const open = (name: string): Promise<void> => page.clickNode(`[...document.querySelectorAll("a, button")].find(a => a.querySelector(".name")?.textContent === ${JSON.stringify(name)})`)
/** Until the last stroke is drawn as far as a picture goes. */
const drawn = (): Promise<void> => page.waitFor("strokes.at(-1).drawn.length >= 3 * sounding.sampleRate", { timeout: 10_000 })
const ready = async (): Promise<void> => {
  await page.navigate(string)
  await page.waitFor("window.player !== undefined")
}

/** By day and by night. Nothing is cut off at the sides. */
const picture = async (name: string): Promise<void> => {
  for (const scheme of ["light", "dark"] as const) {
    await page.colorScheme(scheme)
    await pass(150)
    await page.screenshot(join(SHOTS, `string-${name}-${scheme}.png`))
  }
  await page.colorScheme(null)
  assert.ok(await page.evaluate("document.documentElement.scrollWidth <= innerWidth"), `${name}: the page is wider than the window`)
}

type Judged = {
  readonly differ: number
  readonly length: number
  /** The greatest sample of the first tenth of a second, and of a tenth after two and a half. */
  readonly loud: number
  readonly later: number
  readonly greatest: number
  /** The time after which the sound is most like itself, as a frequency. */
  readonly pitch: number
}

const judge = async (stroke: number): Promise<Judged> => {
  // The tap tells of a block some time after it was heard.
  await page.waitFor(`128 * tapped.length > strokes[${stroke}].frame - tapBegan + strokes[${stroke}].drawn.length`)
  return page.evaluate(`(() => {${TAPPED}
    const { frame, drawn } = strokes[${stroke}]
    const bits = new Uint32Array(out.buffer).subarray(frame - tapBegan)
    const heard = out.subarray(frame - tapBegan, frame - tapBegan + drawn.length)
    const rate = sounding.sampleRate
    const loud = (from, to) => heard.subarray(from * rate, to * rate).reduce((most, x) => Math.max(most, Math.abs(x)), 0)
    const like = back => { let sum = 0; for (let n = 0; n < rate / 4; n++) sum += heard[n + rate / 2] * heard[n + rate / 2 + back]; return sum }
    const backs = Array.from({ length: Math.round(rate / 150 - rate / 300) }, (_, n) => n + Math.round(rate / 300))
    const pitch = rate / backs.reduce((best, back) => like(back) > like(best) ? back : best)
    return { differ: drawn.reduce((differ, x, n) => differ + Number(x !== bits[n]), 0), length: drawn.length, loud: loud(0, 0.1), later: loud(2.5, 2.6), greatest: loud(0, 3), pitch }
  })()`)
}

/** What the box of this name says its signal reached, above zero or below. */
const greatest = async (name: string): Promise<number> =>
  Math.abs(Number(await page.evaluate(`[...document.querySelectorAll(".box")].find(box => box.querySelector(".name").textContent === ${JSON.stringify(name)}).querySelector(".greatest").textContent.replace("−", "-")`)))
const equation = (): Promise<string> => page.evaluate(`document.querySelector(".equation").textContent`)

scene("strike, hear, read, open a definition, strike again", async () => {
  await ready()
  await picture("before")
  assert.ok((await equation()).startsWith("strings("))

  await strike("Firmly")
  await struck(1)
  await pass(300)
  await picture("struck")
  await drawn()
  await picture("rung")
  const first = await judge(0)
  console.log(`a firm stroke: ${JSON.stringify(first)}`)
  assert.equal(first.differ, 0)
  assert.ok(first.loud > 0.05 && first.later < first.loud / 2, "it is heard, and it dies away")
  assert.ok(Math.abs(first.pitch - 220) < 3, `${first.pitch} Hz`)
  assert.ok(Math.abs((await greatest("out")) - first.greatest) < 0.001, "the page writes what was heard")

  await open("hammer")
  await page.waitFor(`location.hash === "#hammer"`)
  assert.ok((await equation()).startsWith("hammer("))
  assert.equal(await page.evaluate(`${named("Dies sooner")}`), undefined, "the choice stands only beside its equation")
  await picture("opened")
  const before = await greatest("force")
  // The string rings still, and a hard stroke falls on it. A soft one falls on that before its picture is full.
  await strike("Hard")
  await struck(2)
  await pass(500)
  assert.ok((await greatest("force")) > before, "a harder stroke has a greater force")
  await picture("again")
  await strike("Softly")
  await struck(3)
  await drawn()
  for (const stroke of [1, 2]) {
    const { differ, length } = await judge(stroke)
    assert.equal(differ, 0)
    assert.ok(length > 0)
  }
  await open("power")
  await page.waitFor(`location.hash === "#hammer/power"`)
  assert.ok((await equation()).startsWith("power("))
})

/** Where the foot's buttons stand on the screen, and how far the page is scrolled. */
const places = (): Promise<string> => page.evaluate(`JSON.stringify([scrollY, ...[...document.querySelectorAll(".foot button")].map(button => { const { x, y, width, height } = button.getBoundingClientRect(); return [x, y, width, height] })])`)

/** The first `length` samples of the first stroke, as bits. */
const bits = (length: number): Promise<number[]> => page.evaluate(`(() => {${TAPPED}
  return Array.from(new Uint32Array(out.buffer).subarray(strokes[0].frame - tapBegan, strokes[0].frame - tapBegan + ${length}))
})()`)

/** The whole page in one picture. */
const whole = async (name: string): Promise<void> => {
  await page.viewport(390, await page.evaluate("document.documentElement.scrollHeight"))
  await picture(name)
  await page.viewport(390, 844)
}

scene("change an equation while the strings sound", async () => {
  // The strings left alone, to hold the changed run against.
  await ready()
  await strike("Firmly")
  await struck(1)
  await drawn()
  await judge(0)
  const alone = await bits(await page.evaluate<number>("strokes[0].drawn.length"))

  await ready()
  const count = await page.evaluate<number>("document.querySelectorAll('.equation').length")
  const show = (): Promise<void> => page.evaluate("document.querySelector('.changing').scrollIntoView({ block: 'center' })")
  const form = (): Promise<string> => page.evaluate("document.querySelector('.changing').dataset.form")
  const changing = (): Promise<string> => page.evaluate("document.querySelector('.changing > .equation').textContent")
  await whole("change-whole-before")
  await picture("change-before")
  const was = await changing()
  await strike("Firmly")
  await struck(1)
  await pass(400)
  // The time from the press to the page that says it. The page is scrolled to its top, and nothing moves under the finger.
  const stood = await places()
  const pressed = await page.evaluate<number>(`new Promise(told => {
    addEventListener("click", () => { const from = performance.now(); requestAnimationFrame(() => requestAnimationFrame(() => told(performance.now() - from))) }, { once: true, capture: true });
    (${named("Dies sooner")}).click()
  })`)
  assert.equal(await form(), "changed")
  assert.equal(await places(), stood, "nothing moved")
  await picture("change-tapped")
  assert.notEqual(await changing(), was)
  assert.equal(await page.evaluate("document.querySelectorAll('.equation').length"), count)
  await pass(300)
  await picture("change-sounds")
  await show()
  await picture("change-done")
  await page.clickNode(named("Rings on"))
  await page.waitFor("changes.length === 3")
  assert.equal(await form(), "first")
  assert.equal(await changing(), was)
  await picture("change-undone")
  await drawn()
  // What the page drew has the bits of what was heard, over both changes, and before the first of them the strings
  // sounded as they do when left alone.
  const heard = await judge(0)
  assert.equal(heard.differ, 0)
  const [at, last] = await page.evaluate<[number, number]>("[changes[1].frame, changes[2].frame].map(frame => frame - strokes[0].frame)")
  assert.ok(last < alone.length, "both changes are in what is drawn")
  const changed = await bits(alone.length)
  assert.deepEqual(changed.slice(0, at), alone.slice(0, at))
  assert.notDeepEqual(changed.slice(at), alone.slice(at))
  await picture("change-ended")
  const steps = await page.evaluate(`(() => {${TAPPED}
    const rate = sounding.sampleRate
    const step = at => Math.abs(out[at] - out[at - 1])
    const most = (from, to) => { let most = 0; for (let n = from; n < to; n++) most = Math.max(most, step(n)); return most }
    const loud = (from, to) => Math.sqrt(out.subarray(from, to).reduce((sum, x) => sum + x * x, 0) / (to - from))
    return changes.slice(1).map(({ frame, form }) => {
      const at = frame - tapBegan
      const tenth = Math.round(rate / 10)
      return { form, after: (frame - strokes[0].frame) / rate, step: step(at), before: most(at - rate / 100, at), loudBefore: loud(at - tenth, at), loudAfter: loud(at, at + tenth), loudLater: loud(at + 2 * tenth, at + 3 * tenth) }
    })
  })()`) as readonly { readonly step: number; readonly before: number; readonly loudBefore: number; readonly loudAfter: number }[]
  console.log(`the page says the change after ${pressed.toFixed(1)} ms; ${JSON.stringify(steps)}`)
  for (const { step, before, loudBefore, loudAfter } of steps) {
    assert.ok(step <= before, "the step at the change is no greater than those before it")
    assert.ok(loudAfter > loudBefore / 2, "the strings sound on")
  }
  // A stroke after another change plays the form that stands on the page.
  await page.clickNode(named("Dies sooner"))
  await strike("Firmly")
  await struck(2)
  await drawn()
  const short = await judge(1)
  assert.equal(short.differ, 0)
  assert.ok(short.later < heard.later / 10, "it dies sooner")
  await whole("change-whole-after")
  await page.viewport(1280, 900)
  await show()
  await picture("change-wide")
  await page.viewport(390, 844)
})

scene("the whole diagram, and a wide window", async () => {
  await ready()
  await strike("Firmly")
  await struck(1)
  await drawn()
  const high = await page.evaluate<number>("document.documentElement.scrollHeight")
  await page.viewport(390, high)
  await picture("diagram")
  await open("hammer")
  await page.waitFor(`location.hash === "#hammer"`)
  await page.viewport(390, await page.evaluate("document.documentElement.scrollHeight"))
  await picture("hammer")
  await page.viewport(1280, 900)
  await page.navigate(`${string}#`)
  await picture("wide")
  await page.viewport(390, 844)
})

scene("strokes before the sound is ready: the last one sounds, once", async () => {
  const go = await page.holdRequests(["string/worklet.js"])
  await page.navigate(string)
  await page.untilHeld()
  // The first press on the page, raw and as soon as the button is there, so that nothing presses again for it.
  await page.waitFor(`${named("Softly")} !== undefined`)
  await page.drag([await middle(named("Softly"))], "Finger")
  await page.waitFor(`${named("Softly")}.matches("[data-waiting]")`)
  await strike("Hard")
  await page.waitFor(`${named("Hard")}.matches("[data-waiting]")`)
  assert.equal(await page.evaluate(`${named("Softly")}.matches("[data-waiting]")`), false, "a press on it still counts")
  await picture("early")
  assert.equal(await page.evaluate("strokes.length"), 0)
  await go()
  await struck(1)
  await drawn()
  assert.equal(await page.evaluate("strokes.length"), 1)
  const hard = await judge(0)
  console.log(`a hard stroke: ${JSON.stringify(hard)}`)
  assert.equal(hard.differ, 0)
  assert.ok(hard.loud > 0.2, "it is the hard one")
  assert.ok(hard.greatest < 1, "the browser cuts nothing off")
})

scene("a page with much to do draws no old stroke into the new one", async () => {
  await ready()
  await strike("Firmly")
  await struck(1)
  // The page is busy from the moment the stroke is sent, so its next frame comes before the word of the audio thread.
  await page.evaluate(`(() => {
    const { port } = player
    const post = port.postMessage.bind(port)
    port.postMessage = act => {
      post(act)
      setTimeout(() => { for (const from = performance.now(); performance.now() - from < 150;); })
    }
  })()`)
  for (let stroke = 1; stroke <= 6; stroke++) {
    await pass(400)
    await strike(stroke % 2 === 0 ? "Firmly" : "Hard")
    await struck(stroke + 1)
  }
  await drawn()
  const past = await page.evaluate<number[]>("strokes.slice(1).map(({ frame }, n) => (strokes[n].frame + strokes[n].drawn.length - frame) / 128)")
  console.log(`blocks of the old stroke past the start of the new one: ${JSON.stringify(past)}`)
  assert.ok(past.every(blocks => blocks <= 0))
  for (let stroke = 0; stroke <= 6; stroke++) assert.equal((await judge(stroke)).differ, 0)

  // The word of the next stroke waits, so that what the person sees meanwhile can be pictured.
  await strike("Softly")
  await struck(8)
  await pass(500)
  await page.evaluate("(() => { const told = player.port.onmessage; window.waiting = []; player.port.onmessage = word => waiting.push(() => told(word)) })()")
  await strike("Hard")
  await struck(9)
  await pass(300)
  const still = await page.evaluate("strokes[7].drawn.length")
  await picture("busy")
  assert.equal(await page.evaluate("strokes[7].drawn.length"), still, "the pictures stand still until the page knows where the new stroke began")
  await page.evaluate("waiting.forEach(tell => tell())")
  await drawn()
  assert.equal((await judge(8)).differ, 0)
})

scene("the phone takes the sound away", async () => {
  await ready()
  await strike("Firmly")
  await struck(1)
  await pass(300)
  // A call: the sound stops, and what the page asks for waits until the call is over.
  await page.evaluate("(async () => { await sounding.suspend(); window.over = []; sounding.resume = () => new Promise(go => over.push(go)) })()")
  await pass(100)
  const drawn = await page.evaluate("strokes[0].drawn.length")
  await strike("Hard")
  await pass(300)
  assert.equal(await page.evaluate("strokes[0].drawn.length"), drawn, "the pictures stand still with the sound")
  await picture("taken")
  await pass(1000)
  await page.evaluate("(async () => { delete sounding.resume; await sounding.resume(); over.forEach(go => go()) })()")
  await pass(300)
  assert.equal(await page.evaluate("strokes.length"), 1, "a stroke that nobody could hear is not kept")
  await strike("Softly")
  await struck(2)
  await pass(200)
  for (const stroke of [0, 1]) assert.equal((await judge(stroke)).differ, 0)
})

for (const [name, lacks, words] of [
  ["silent", "delete window.AudioContext", "This browser gives this page no sound."],
  ["cannot", "WebAssembly.compile = () => Promise.reject(new WebAssembly.CompileError('no'))", "This browser cannot play this circuit."],
] as const) {
  scene(words, async () => {
    await page.beforeEveryDocument(`if (sessionStorage.getItem("lacks") === ${JSON.stringify(name)}) { ${lacks} }`)
    await page.evaluate(`sessionStorage.setItem("lacks", ${JSON.stringify(name)})`)
    await page.navigate(string)
    await says(words)
    await picture(name)
    assert.ok((await equation()).startsWith("strings("), "it can be read all the same")
    await page.evaluate(`sessionStorage.removeItem("lacks")`)
  })
}

scene("a browser that is too old for the page", async () => {
  await page.beforeEveryDocument(`if (sessionStorage.getItem("lacks") === "old") delete window.navigation`)
  await page.evaluate(`sessionStorage.setItem("lacks", "old")`)
  await page.navigate(string)
  await says("This page did not open. Open it again, or in a newer browser.")
  await picture("old")
  await page.evaluate(`sessionStorage.removeItem("lacks")`)
})

scene("the audio thread ends", async () => {
  await ready()
  await strike("Firmly")
  await struck(1)
  await page.evaluate("player.onprocessorerror(new Event('processorerror'))")
  await says("The sound does not run.")
  await picture("broke")
})
