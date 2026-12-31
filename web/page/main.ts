// The page: the framework's host over the program of `crates/flooper-page`, and the sound as what performs its own effects.

import canvas from "../prosopon/canvas"
import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import type { Sub } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import init, { type From, type News, type Own, FlooperPage } from "./flooper.js"
import hands from "./hands"
import keeping from "./keeping"
import sound from "./sound"

let playing: sound.Sound | null = null
let news = (_: News): void => {}
const kept = await init({ module_or_path: new URL("./flooper_bg.wasm", import.meta.url) }).then(() =>
  // A page that does not sound yet shows what is kept now.
  keeping.open(() => (playing === null ? location.reload() : news({ type: "Elsewhere" }))),
)
// The loop that was kept, whose ring stands until the sound begins.
const before = kept.held && { held: kept.held, watch: kept.held.watch(), heard: () => 0 }

const begin = (opened: sound.Sound): sound.Sound["begun"] => {
  playing = opened
  return opened.begun
}

const player = hands.listen(
  told => playing?.play(told),
  () => playing?.runs() ?? false,
  names => news({ type: "Keyboards", names }),
)

// A browser gives back a sound that it held only in a press, of a finger or a letter.
for (const press of ["pointerup", "click", "keydown"] as const) addEventListener(press, () => playing?.wake(), { capture: true })

// A browser clicks a focused button again at each repeat of a held Enter, and the kit drops them only where the disc acts
// as the key goes down (docs/what-was-missing.md, 67).
addEventListener("keydown", ev => {
  if (ev.repeat && ev.key === "Enter" && ev.target instanceof Element && ev.target.closest(".press")) ev.preventDefault()
}, { capture: true })

// What the program asks of this script. It asks for the sound first, so `playing` is there for the rest.
const own: effects.Own<Own<Handle>> = {
  Microphone: async () => {
    const opened = await sound.open(sound.microphone, before)
    if (typeof opened === "string") return { type: "Lacks", lack: opened }
    return { type: "Began", begun: begin(opened) }
  },
  Strings: async () => begin(await sound.open<never>(async () => null, before)),
  Join: async () => {
    const joined = await playing!.join()
    return typeof joined === "string" ? { type: "Lacks", lack: joined } : { type: "There", ...joined }
  },
  Keyboards: async () => {
    const names = await player.ask()
    return typeof names === "string" ? { type: "Lacks", lack: names } : { type: "Heard", names }
  },
  // The framework tells a moment by the clock on the wall, and the sound is asked by the page's.
  Heard: async ({ moment }) => playing!.heard(performance.now() - (Date.now() - moment)),
  Now: async () => playing!.heard(performance.now()),
  Order: ({ order }) => playing!.send(Uint8Array.from(order)),
  Late: async ({ samples }) => (playing!.keep(samples) ? "Kept" : "Barred"),
  Loop: loop => kept.keep(loop, playing!.piece),
}

plain.mount<never, Sub<never, From>, never, Own<Handle>>({
  page: "flooper",
  make: flags => new FlooperPage(flags),
  flags: () => JSON.stringify(kept.held?.events() ?? []),
  own,
  parts: canvas.parts({
    // The ring says where the loop is, so it is a reading.
    ring: {
      reading: ({ wide, ink }) => {
        // The program draws a ring only of a loop, which was kept or sounds.
        const { watch, heard } = (playing ?? before)!
        return watch.ring(heard(performance.now()), wide, ink("--bar"), ink("--layer"), ink("--ground"), ink("--ink"))
      },
    },
  }),
  // The program listens from when the sound begins until it ends, so there is nothing to stop.
  listen: (ask: Handle, source, send) => {
    if (source.type !== "Stream") return () => {}
    const say = sources.says(source.from, ask, send)
    // Only what five clicks say answers a press on this page, so only that is the person's.
    news = told => say(told, told.type === "Late" || told.type === "Unheard" ? "Person" : "Outside")
    playing?.tell(told => {
      if (!playing?.runs()) player.rest()
      news(told)
    })
    void playing?.ended.then(() => send({ type: "Lost", ask }))
    return () => {}
  },
})
