// The page of many circles: the framework's host over the program of `crates/circles-page`, and the sound as what performs its
// own effects.

import canvas from "../prosopon/canvas"
import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import type { Sub } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import init, { CirclesPage, type From, type Own, picture } from "./circles.js"
import sound from "./sound"

// Without the program there is no page, so this script has the words for a browser that is too old for it.
const missing = (fault: unknown): never => {
  const root = document.getElementById("root")!
  root.textContent = "This page did not open. Open it again, or in a newer browser."
  throw fault
}

await init({ module_or_path: new URL("./circles_bg.wasm", import.meta.url) }).catch(missing)
if (!("navigation" in window)) missing(new Error("the page reads its address by the Navigation API"))

// How often the program is told what is heard, in milliseconds. Its words follow the turns by this much.
const TOLD = 100

// The sound that was asked for last. The program can close it before it is there.
let opening: Promise<sound.Sound> | null = null
let playing: sound.Sound | null = null
// A browser that held the sound, for a call say, lets it go on in a press.
for (const press of ["pointerup", "click", "keydown"] as const) addEventListener(press, () => playing?.wake(), { capture: true })

const own: effects.Own<Own<Handle>> = {
  Open: async ({ start }) => {
    const asked = (opening = sound.open(start))
    const opened = await asked
    if (opening !== asked) {
      opened.close()
      // The program has closed this one, and another answer would be taken for that of the next.
      return new Promise(() => {})
    }
    playing = opened
    return opened.heard()
  },
  // The program presses and closes only a sound that it opened.
  Press: async ({ pressed }) => {
    playing!.press(Uint8Array.from(pressed))
    return "Sent"
  },
  Close: async () => {
    playing?.close()
    playing = opening = null
    return "Sent"
  },
}

const reading: canvas.Reading = {
  // A picture of a circle moves while there is sound, so it is a reading of the sample that is heard.
  reading: ({ props, wide, now, ink }) => picture(props, playing?.at(now) ?? 0, wide, ink("--bar"), ink("--layer"), ink("--ground"), ink("--hand")),
}

plain.mount<never, Sub<never, From>, never, Own<Handle>>({
  page: "circles",
  make: flags => new CirclesPage(flags),
  flags: () => JSON.stringify(location.hash),
  address: sources.address,
  own,
  parts: canvas.parts({ ring: reading, small: reading }),
  listen: (ask: Handle, source, send) => {
    if (source.type !== "Stream") return () => {}
    const say = sources.says(source.from, ask, send)
    const heard = playing!
    const telling = setInterval(() => say(heard.heard(), "Outside"), TOLD)
    void heard.ended.then(() => send({ type: "Lost", ask }))
    return () => clearInterval(telling)
  },
})
