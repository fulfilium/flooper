// The page: the framework's host over the program of `crates/flooper-page`, and the sound as what it posts to.

import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import type { Sub } from "../wire/generated/prosopon"
import type { Answer, Handle } from "../wire/generated/viewtree"
import init, { FlooperPage } from "./flooper.js"
import hands from "./hands"
import keeping from "./keeping"
import keys from "./keys"
import ring from "./ring"
import sound from "./sound"

keys.listen()
let playing: sound.Sound | null = null
let news = (_: string): void => {}
const kept = await init({ module_or_path: new URL("./flooper_bg.wasm", import.meta.url) }).then(() =>
  // A page that does not sound yet shows what is kept now.
  keeping.open(() => (playing === null ? location.reload() : news(JSON.stringify({ type: "Elsewhere" })))),
)
const before = kept.held && { held: kept.held, watch: kept.held.watch() }
const still = before === undefined ? null : { bars: before.watch.bars(0), hand: undefined }

const player = hands.listen(
  told => playing?.play(told),
  () => playing?.runs() ?? false,
  names => news(JSON.stringify({ type: "Keyboards", names })),
)

// What a device or another answered; the program reads why there is none.
const answered = (came: unknown): Answer => (came === "refused" || came === "missing" ? { type: "Refused", status: came === "refused" ? 403 : 404, words: came } : effects.done(came))

const open = async (plays: hands.Plays): Promise<Answer> => {
  const opened = await sound.open(plays, before)
  if (typeof opened === "string") return answered(opened)
  playing = opened
  return effects.done(playing.begun)
}

// A browser gives back a sound that it held only in a press, of a finger or a letter.
for (const press of ["pointerup", "click", "keydown"] as const) addEventListener(press, () => playing?.wake(), { capture: true })

// The program reads these numbers.
const NOT_KEPT = { Elsewhere: 409, Gone: 410, Barred: 403, NoRoom: 507 } as const

const broke = (fault: unknown): Answer => ({ type: "Refused", status: 500, words: String(fault) })

const post = (path: string, body: unknown): Promise<Answer> => {
  if (path === "/microphone" || path === "/strings") return open(path === "/microphone" ? "Microphone" : "Strings").catch(broke)
  if (playing === null) return Promise.resolve(plain.refused(path))
  switch (path) {
    case "/join":
      return playing.join().then(answered, broke)
    case "/plays":
      player.choose(body as hands.Plays)
      return Promise.resolve(effects.done(null))
    case "/keyboards":
      return player.ask().then(answered)
    case "/heard":
      // The framework tells a moment by the clock on the wall, and the sound is asked by the page's.
      return Promise.resolve(effects.done(playing.heard(performance.now() - (Date.now() - (body as number)))))
    case "/now":
      return Promise.resolve(effects.done(playing.heard(performance.now())))
    case "/sound":
      return playing.send(Uint8Array.from(body as readonly number[])).then(effects.done)
    case "/keep":
      return kept.keep(body as keeping.Loop, playing.piece).then(came => (came === "Kept" ? effects.done(null) : { type: "Refused", status: NOT_KEPT[came], words: came }))
    case "/late":
      return Promise.resolve(playing.keep(body as number) ? effects.done(null) : broke("the browser keeps nothing for this page"))
    default:
      return Promise.resolve(plain.refused(path))
  }
}

plain.mount<never, Sub<never, never>>({
  page: "flooper",
  make: flags => new FlooperPage(flags),
  flags: () => JSON.stringify(kept.held?.events() ?? []),
  ports: { post },
  // The program listens from when the sound begins until it ends, so there is nothing to stop.
  listen: (ask: Handle, _source, send) => {
    news = frame => send({ type: "Heard", ask, id: "", frame, at: null })
    playing?.tell(frame => {
      if (!playing?.runs()) player.rest()
      news(frame)
    })
    void playing?.ended.then(() => send({ type: "Lost", ask }))
    return () => {}
  },
})
ring.run(() => playing?.shown() ?? still)
