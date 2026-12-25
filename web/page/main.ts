// The page: the framework's host over the program of `crates/flooper-page`, and the sound as what it posts to.

import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import type { Sub } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import init, { type From, type Microphone, type News, type Own, FlooperPage } from "./flooper.js"
import keeping from "./keeping"
import keys from "./keys"
import ring from "./ring"
import sound from "./sound"

keys.listen()
let playing: sound.Sound | null = null
let news = (_: News): void => {}
const kept = await init({ module_or_path: new URL("./flooper_bg.wasm", import.meta.url) }).then(() =>
  // A page that does not sound yet shows what is kept now.
  keeping.open(() => (playing === null ? location.reload() : news({ type: "Elsewhere" }))),
)
const before = kept.held && { held: kept.held, watch: kept.held.watch() }
const still = before === undefined ? null : { bars: before.watch.bars(0), hand: undefined }

// A browser gives back a sound that it held only in a press.
addEventListener("click", () => playing?.wake(), { capture: true })

const microphone = async (): Promise<Microphone> => {
  const opened = await sound.open(before)
  if (typeof opened === "string") return { type: "Lacks", lack: opened === "refused" ? "Refused" : "Missing" }
  playing = opened
  return { type: "Began", begun: playing.begun }
}

// What the program asks of this script. It asks for the sound first, so `playing` is there for the rest.
const own: effects.Own<Own<Handle>> = {
  Microphone: microphone,
  // The framework tells a moment by the clock on the wall, and the sound is asked by the page's.
  Heard: async ({ moment }) => playing!.heard(performance.now() - (Date.now() - moment)),
  Now: async () => playing!.heard(performance.now()),
  Order: ({ order }) => playing!.send(Uint8Array.from(order)),
  Late: async ({ samples }) => (playing!.keep(samples) ? "Kept" : "Barred"),
  Loop: loop => kept.keep(loop, playing!.piece),
}

plain.mount<never, Sub<never, never, From>, never, Own<Handle>>({
  page: "flooper",
  make: flags => new FlooperPage(flags),
  flags: () => JSON.stringify(kept.held?.events() ?? []),
  own,
  // The program listens from when the sound begins until it ends, so there is nothing to stop.
  listen: (ask: Handle, source, send) => {
    if (source.type !== "Stream") return () => {}
    news = sources.says(source.from, ask, send)
    playing?.tell(news)
    void playing?.ended.then(() => send({ type: "Lost", ask }))
    return () => {}
  },
})
ring.run(() => playing?.shown() ?? still)
