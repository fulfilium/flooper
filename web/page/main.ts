// The page: the framework's host over the program of `crates/flooper-page`, and the sound as what it posts to.

import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import type { Sub } from "../wire/generated/prosopon"
import type { Answer, Handle } from "../wire/generated/viewtree"
import init, { FlooperPage } from "./flooper.js"
import presses from "./presses"
import ring from "./ring"
import sound from "./sound"

const { moment } = presses.listen()
let playing: sound.Sound | null = null

const microphone = async (): Promise<Answer> => {
  const opened = await sound.open()
  if (typeof opened === "string") return { type: "Refused", status: opened === "refused" ? 403 : 404, words: opened }
  playing = opened
  return effects.done(playing.begun)
}

// A browser gives back a sound that it held only in a press.
addEventListener("click", () => playing?.wake(), { capture: true })

const broke = (fault: unknown): Answer => ({ type: "Refused", status: 500, words: String(fault) })

const post = (path: string, body: unknown): Promise<Answer> => {
  if (path === "/microphone") return microphone().catch(broke)
  if (playing === null) return Promise.resolve(plain.refused(path))
  switch (path) {
    case "/heard":
      return Promise.resolve(effects.done(playing.heard(moment())))
    case "/now":
      return Promise.resolve(effects.done(playing.heard(performance.now())))
    case "/sound":
      return playing.send(Uint8Array.from(body as readonly number[])).then(effects.done)
    case "/late":
      return Promise.resolve(playing.keep(body as number) ? effects.done(null) : broke("the browser keeps nothing for this page"))
    default:
      return Promise.resolve(plain.refused(path))
  }
}

await init({ module_or_path: new URL("./flooper_bg.wasm", import.meta.url) })
plain.mount<never, Sub<never, never>>({
  page: "flooper",
  make: flags => new FlooperPage(flags),
  ports: { post },
  // The program listens from when the sound begins until it ends, so there is nothing to stop.
  listen: (ask: Handle, _source, send) => {
    playing?.tell(frame => send({ type: "Heard", ask, frame, at: null }))
    void playing?.ended.then(() => send({ type: "Lost", ask }))
    return () => {}
  },
})
ring.run(() => playing?.shown() ?? null)
