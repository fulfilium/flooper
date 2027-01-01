// The page of one key: the framework's host over the program of `crates/string-page`, and the sound as what performs its
// own effects.

import canvas from "../prosopon/canvas"
import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import type { Sub } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import pixels from "./pixels"
import sound from "./sound"
import init, { type From, type Own, type Played, StringPage, wires } from "./string.js"

// Without the program there is no page, so this script has the words for a browser that is too old for it.
const missing = (fault: unknown): never => {
  const root = document.getElementById("root")!
  root.className = "missing"
  root.textContent = "This page did not open. Open it again, or in a newer browser."
  throw fault
}

await init({ module_or_path: new URL("./string_bg.wasm", import.meta.url) }).catch(missing)
if (!("navigation" in window)) missing(new Error("the page reads its address by the Navigation API"))

let playing: sound.Sound | null = null
// What the lines are drawn from beside their props: the sound sets it as a stroke is heard.
const heardStroke = canvas.cell<Played | null>(null)
for (const press of ["pointerup", "click", "keydown"] as const) addEventListener(press, () => playing?.wake(), { capture: true })

const own: effects.Own<Own<Handle>> = {
  Open: async () => {
    const opened = await sound.open(heardStroke)
    if (typeof opened === "string") return opened
    playing = opened
    return "Ready"
  },
  // The program strikes only a sound that is ready.
  Strike: async ({ velocity }) => {
    await playing!.strike(velocity)
    return "Struck"
  },
  Change: async ({ form }) => {
    playing!.change(form)
    return "Changed"
  },
}

const NOTHING = new Uint32Array()

const pictures = canvas.parts({
  lines: {
    reading: ({ props, wide, high, ink, read }) => read(heardStroke)?.lines(props, wide, high, ink("--signal"), ink("--zero")) ?? NOTHING,
  },
  wires: ({ props, wide, high, ink }) => wires(props, wide, high, ink("--wire")),
})
const partials = pixels.parts(() => playing?.played ?? null)
const partsOf = (kind: string): typeof pictures => (kind === "partials" ? partials : pictures)

// An image of the partials is not drawn while it has no height, and one far from the screen has none: a phone's thread
// cannot draw all of them. `canvas.parts` leaves out its own pictures that are far.
const near = new IntersectionObserver(
  seen => {
    for (const { target, isIntersecting } of seen) (target as HTMLElement).style.height = isIntersecting ? "100%" : "0"
  },
  // A picture without height stands where its upper edge was, which can be above the screen while its foot is on it. Below, the
  // foot of the page covers it.
  { rootMargin: "100% 0px 0px" },
)
const parts: typeof pictures = {
  draw: (kind, ...placed) => {
    const picture = partsOf(kind).draw(kind, ...placed)
    if (kind === "partials") near.observe(picture as Element)
    return picture
  },
  refresh: (picture, kind, ...placed) => partsOf(kind).refresh(picture, kind, ...placed),
  gone: (picture, kind, ...placed) => {
    near.unobserve(picture as Element)
    partsOf(kind).gone(picture, kind, ...placed)
  },
}

plain.mount<never, Sub<never, From>, never, Own<Handle>>({
  page: "string",
  make: flags => new StringPage(flags),
  flags: () => JSON.stringify(location.hash),
  address: sources.address,
  own,
  parts,
  listen: (ask: Handle, source, send) => {
    if (source.type !== "Stream") return () => {}
    const say = sources.says(source.from, ask, send)
    playing!.tell(greatest => say(greatest, "Outside"))
    void playing!.ended.then(() => send({ type: "Lost", ask }))
    return () => {}
  },
})
