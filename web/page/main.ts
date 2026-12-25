// The page: the framework's host over the program of `crates/flooper-page`, and the sound as what performs its own effects.

import canvas from "../prosopon/canvas"
import effects from "../prosopon/effects"
import type host from "../prosopon/host"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import type { Sub } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import init, { type From, type Microphone, type News, type Own, FlooperPage } from "./flooper.js"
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

// The ring says where the loop is, so it goes on also for a person who asked for less motion. A picture of the library
// holds still for them until its props change, so the ring's change at each frame.
const moving = ({ draw, refresh, gone }: host.Parts): host.Parts => {
  const turning = new Map<Node, number>()
  return {
    refresh,
    draw: (kind, key, props) => {
      const node = draw(kind, key, props)
      const turn = (now: number): void => {
        refresh(node, kind, key, `${now}`)
        turning.set(node, requestAnimationFrame(turn))
      }
      turning.set(node, requestAnimationFrame(turn))
      return node
    },
    gone: node => {
      cancelAnimationFrame(turning.get(node)!)
      turning.delete(node)
      gone(node)
    },
  }
}

plain.mount<never, Sub<never, never, From>, never, Own<Handle>>({
  page: "flooper",
  make: flags => new FlooperPage(flags),
  flags: () => JSON.stringify(kept.held?.events() ?? []),
  own,
  parts: moving(
    canvas.parts({
      ring: ({ wide, ink }) => {
        // The program draws a ring only of a loop, which was kept or sounds.
        const { watch, heard } = (playing ?? before)!
        return watch.ring(heard(performance.now()), wide, ink("--bar"), ink("--layer"), ink("--ground"), ink("--ink"))
      },
    }),
  ),
  // The program listens from when the sound begins until it ends, so there is nothing to stop.
  listen: (ask: Handle, source, send) => {
    if (source.type !== "Stream") return () => {}
    const say = sources.says(source.from, ask, send)
    // Five clicks were asked for by the person, who waits for what they say. Everything else comes by itself.
    news = told => say(told, told.type === "Late" || told.type === "Unheard" ? "Person" : "Outside")
    playing?.tell(news)
    void playing?.ended.then(() => send({ type: "Lost", ask }))
    return () => {}
  },
})
