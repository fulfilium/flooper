// The module of `crates/flooper-page`, which the build puts beside the bundle.

import type { Program } from "../prosopon/program"
import type keeping from "./keeping"
import type sound from "./sound"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** What a frame and a press ask of the sound. Moments are in milliseconds, and the sound's times in seconds from its sample 0. */
export class Watch {
  constructor(rate: number)
  /** The sample heard at `moment`, when the browser says that `heard` was at `said` and that the sound is made up to `made`. */
  at(heard: number, said: number, made: number, moment: number): number
  follow(order: Uint8Array): void
  /** What is news, each a `News` as JSON. */
  hear(reading: Uint8Array, missed: number | undefined): string[]
  /** The picture of the ring when `at` is heard, `wide` across, for a canvas. */
  ring(at: number, wide: number, bar: number, layer: number, ground: number, hand: number): Uint32Array
}

/** The MIDI keyboards, each by the name of its port. What it answers is what they say, as bytes for the audio thread; nothing when
 * it is not for the strings. */
export class Keyboards {
  constructor()
  /** Listens to a port. A fifth keyboard is not heard, and neither are the ports of an Osmose where its keys are not. */
  plug(port: string, name: string): void
  read(port: string, bytes: Uint8Array): Uint8Array
  /** The port is gone, and its notes end. */
  unplug(port: string): Uint8Array
}

/** A loop on its way to the device. What it answers is a thing with its name, as JSON. */
export class Copy {
  constructor()
  next(): Copy
  piece(samples: Uint8Array): string | undefined
  /** The names of the pieces that were read, as JSON. */
  pieces(): string | undefined
  head(events: string[]): string | undefined
}

/** The loop that the device holds. */
export class Held {
  private constructor()
  readonly rate: number
  /** The decisions that it rests on. */
  events(): string[]
  watch(): Watch
  /** The loop as the audio thread reads it, its pieces' places on the tapes, and the pieces one after the other. */
  looped(): Uint8Array
  places(): Uint32Array
  samples(): Uint8Array
}

/** What the things of a device hold. */
export class Found {
  private constructor()
  /** The names of its roots, as JSON. */
  roots(): string | undefined
  /** What the next loop to keep comes after. */
  copy(): Copy
  /** The head that holds, with its pieces, as JSON. */
  root(): string | undefined
  /** The head on nothing that takes the place of a loop that was cleared, as JSON; nothing when there is none to replace. */
  over(): string | undefined
  /** Gives the loop, once; nothing when there is none, or when it was cleared. */
  held(): Held | undefined
}

/** What these things hold, a JSON list of them as the device tells them. */
export function found(things: string): Found

/** An ask that waits for a `T`, which `prosopon::Waits` writes as the ask alone. */
type Waits<A, T> = A & { readonly waits?: (told: T) => void }

/** What the program asks of this script: `app::Own`. */
export type Own<A> =
  | { readonly type: "Microphone"; readonly ask: Waits<A, Microphone> }
  | { readonly type: "Heard"; readonly ask: Waits<A, number>; readonly moment: number }
  | { readonly type: "Now"; readonly ask: Waits<A, number> }
  | { readonly type: "Order"; readonly ask: Waits<A, sound.Report>; readonly order: readonly number[] }
  | { readonly type: "Late"; readonly ask: Waits<A, "Kept" | "Barred">; readonly samples: number }
  | ({ readonly type: "Loop"; readonly ask: Waits<A, keeping.Came> } & keeping.Loop)

export type Microphone =
  | { readonly type: "Began"; readonly begun: sound.Sound["begun"] }
  | { readonly type: "Lacks"; readonly lack: "Refused" | "Missing" }

/** What the program is told between its own acts: `watch::News`. */
export type News =
  | { readonly type: "Gap" | "Leaks" | "Unheard" | "Unplugged" | "Elsewhere" }
  | { readonly type: "Late"; readonly samples: number }
  | { readonly type: "Held"; readonly at: number }

/** How the program names its source of news, which says a `News`. */
export type From = Waits<"sound", News>

/** The program, as the host's `run.Module` reads it. */
export class FlooperPage extends Program {}
