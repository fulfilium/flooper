// The page: the framework's host over the program of `crates/flooper-page`, and the sound as what it posts to.

import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import type { Sub } from "../wire/generated/prosopon"
import type { Answer, Handle } from "../wire/generated/viewtree"
import init, { FlooperPage } from "./flooper.js"
import sound from "./sound"

// The moment of the last press. The framework tells of a click, which comes when the finger leaves; a person plays by
// when it comes down. A click with nothing before it is a screen reader's.
let moment = 0
let down: number | null = null
const presses = (e: KeyboardEvent): boolean => !e.repeat && (e.key === " " || e.key === "Enter")
addEventListener("pointerdown", e => (down = e.timeStamp), { capture: true, passive: true })
addEventListener("pointercancel", () => (down = null), { capture: true, passive: true })
addEventListener("keydown", e => void (presses(e) && (down = e.timeStamp)), { capture: true, passive: true })
addEventListener("click", e => ([moment, down] = [down ?? e.timeStamp, null]), { capture: true, passive: true })

let playing: sound.Sound | null = null

// The person's no is the browser's `NotAllowedError`; another of its exceptions is a microphone that is not there, and what
// is none of its exceptions is a fault of the page.
const unheard = (fault: unknown): Answer => ({
  type: "Refused",
  status: !(fault instanceof DOMException) ? 500 : fault.name === "NotAllowedError" ? 403 : 404,
  words: String(fault),
})

const microphone = (): Promise<Answer> =>
  sound.open().then(begun => {
    playing = begun
    return effects.done(begun.begun)
  }, unheard)

const post = (path: string, body: unknown): Promise<Answer> => {
  if (path === "/microphone") return microphone()
  if (playing === null) return Promise.resolve(plain.refused(path))
  return path === "/heard" ? Promise.resolve(effects.done(playing.heard(moment))) : playing.send(body as readonly number[]).then(effects.done)
}

await init({ module_or_path: new URL("./flooper_bg.wasm", import.meta.url) })
plain.mount<never, Sub<never, never>>({
  page: "flooper",
  make: flags => new FlooperPage(flags),
  ports: { post },
  // The program listens from when the sound begins until it ends, so there is nothing to stop.
  listen: (ask: Handle, _source, send) => {
    void playing?.ended.then(() => send({ type: "Lost", ask }))
    return () => {}
  },
})
