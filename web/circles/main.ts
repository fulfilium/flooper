// The page of many circles: the framework's host over the program of `crates/circles-page`, and the sound, the hands and the room
// of the circles as what performs its own effects and tells it news.

import canvas from "../prosopon/canvas"
import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import type { Sub } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import init, { CirclesPage, type From, Keyboards, type Own, picture, played } from "./circles.js"
import hands from "./hands"
import room from "./room"
import sound from "./sound"

// Without the program there is no page, so this script has the words for a browser that is too old for it.
const missing = (fault: unknown): never => {
  const root = document.getElementById("root")!
  root.textContent = "This page did not open. Open it again, or in a newer browser."
  throw fault
}

await init({ module_or_path: new URL("./circles_bg.wasm", import.meta.url) }).catch(missing)
if (!("navigation" in window)) missing(new Error("the page reads its address by the Navigation API"))

// How often the program is told what is heard, in milliseconds. Its words follow the sound by this much.
const TOLD = 100

// The sound that was asked for last. The program can close it before it is there.
let opening: Promise<sound.Sound> | null = null
let playing: sound.Sound | null = null
// A browser that held the sound, for a call say, lets it go on in a press.
for (const press of ["pointerup", "click", "keydown"] as const) addEventListener(press, sound.wake, { capture: true })

// The program is told when a string is struck while there is no sound.
let struck = (): void => {}
// And when the microphone is unplugged.
let unplugged = (): void => {}
// What the hands did before there was sound is played when there is, with the same times between.
let early: { readonly told: Uint8Array; readonly when: number }[] = []
let first = 0
let behind = 0
const tell = (told: Uint8Array): void => {
  const now = performance.now()
  if (playing === null) {
    if (early.length === 0) first = now
    early.push({ told, when: now - first })
    struck()
  } else if (now < behind) setTimeout(() => playing?.tell(told), behind - now)
  else playing.tell(told)
}
const catchUp = (opened: sound.Sound): void => {
  for (const { told, when } of early) setTimeout(() => opened.tell(told), when)
  behind = performance.now() + (early.at(-1)?.when ?? 0)
  early = []
}
const keyboards = hands.listen(new Keyboards(), tell, () => true, () => {})

const own: effects.Own<Own<Handle>> = {
  Open: async ({ start }) => {
    const asked = (opening = sound.open(start, ({ first, levels }) => played(start, first, levels)))
    const opened = await asked
    if (opening !== asked) {
      opened.close()
      // The program has closed this one, and another answer would be taken for that of the next.
      return new Promise(() => {})
    }
    playing = opened
    catchUp(opened)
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
    early = []
    return "Sent"
  },
  Strings: async () => {
    ;(await opening)?.strings()
    return "Sent"
  },
  Microphone: async () => {
    const asked = opening!
    const opened = await asked
    // It was closed meanwhile. The program has begun anew and passes the answer over.
    if (opening !== asked) return { type: "Listens" }
    keyboards.rest()
    return opened.listen(() => unplugged())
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
  parts: canvas.parts({ ring: reading }),
  listen: (ask: Handle, source, send) => {
    if (source.type !== "Stream") return () => {}
    const say = sources.says(source.from, ask, send)
    if (source.from === "page") {
      struck = () => say({ type: "Struck" }, "Person")
      unplugged = () => say({ type: "Unplugged" }, "Outside")
      return room.share(document.querySelector<HTMLElement>(".cells")!, columns => say({ type: "Across", columns }, "Outside"))
    }
    const heard = playing!
    const telling = setInterval(() => say({ type: "Plays", heard: heard.heard() }, "Outside"), TOLD)
    void heard.ended.then(() => send({ type: "Lost", ask }))
    return () => clearInterval(telling)
  },
})
