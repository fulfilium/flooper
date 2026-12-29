// The page of one string: the framework's host over the program of `crates/string-page`, and the sound as what performs its
// own effects.

import canvas from "../prosopon/canvas"
import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import type { Sub } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import sound from "./sound"
import init, { type From, type Own, StringPage, wires } from "./string.js"

await init({ module_or_path: new URL("./string_bg.wasm", import.meta.url) })

let playing: sound.Sound | null = null
for (const press of ["pointerup", "click", "keydown"] as const) addEventListener(press, () => playing?.wake(), { capture: true })

const own: effects.Own<Own<Handle>> = {
  Open: async () => {
    const opened = await sound.open()
    if (typeof opened === "string") return opened
    playing = opened
    return "Ready"
  },
  // The program strikes only a sound that is ready.
  Strike: async ({ velocity }) => {
    await playing!.strike(velocity)
    return "Struck"
  },
}

const NOTHING = new Uint32Array()

plain.mount<never, Sub<never, never, From>, never, Own<Handle>>({
  page: "string",
  make: flags => new StringPage(flags),
  flags: () => JSON.stringify(location.hash),
  address: sources.address,
  own,
  parts: canvas.parts({
    signal: {
      reading: ({ props, wide, high, ink }) => playing?.played.signal(props, wide, high, ink("--signal"), ink("--zero")) ?? NOTHING,
    },
    wires: ({ props, wide, high, ink }) => wires(props, wide, high, ink("--wire")),
  }),
  listen: (ask: Handle, source, send) => {
    if (source.type !== "Stream") return () => {}
    const say = sources.says(source.from, ask, send)
    playing!.tell(greatest => say(greatest, "Outside"))
    void playing!.ended.then(() => send({ type: "Lost", ask }))
    return () => {}
  },
})
