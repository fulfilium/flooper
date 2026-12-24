// The module of `crates/flooper-page`, which the build puts beside the bundle.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** What a frame and a press ask of the sound. Moments are in milliseconds, and samples may lie between two. */
export class Watch {
  constructor(rate: number)
  /** The sample heard at `moment`, when the browser says that `heard` was at `said` and that it has made `made`. */
  at(heard: number, said: number, made: number, moment: number): number
  follow(order: Uint8Array): void
  /** What is news, each as the frame of a stream. */
  hear(reading: Uint8Array, missed: number | undefined): string[]
  /** How loud each part of the loop is: all the layers but the last, then the last, in as many bars. */
  bars(at: number): Float32Array
  /** How far round the loop is what sounds, from 0 to 1. */
  hand(at: number): number | undefined
}

/** The keyboards, the page's own keys among them, each by the name of its port. What it answers is what they say, as bytes for the audio thread; nothing when
 * it is not for the strings. */
export class Keyboards {
  constructor()
  /** Listens to a port, and answers whether it does from now on. A fifth keyboard is not heard, and neither are the ports of an Osmose where its keys are not. */
  plug(port: string, name: string): boolean
  read(port: string, bytes: Uint8Array): Uint8Array
  /** The port is gone, and its notes end. */
  unplug(port: string): Uint8Array
  /** All notes end, and what the keyboards had set is forgotten. */
  let_go(): Uint8Array
}

/** A loop on its way to the device. What it answers is a thing with its name, as JSON. */
export class Copy {
  constructor()
  next(): Copy
  piece(samples: Uint8Array): string | undefined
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

/** What was kept last. */
export class Found {
  private constructor()
  /** The sets that have a loop or had one that was cleared, the last one last. */
  readonly sets: Uint32Array
  /** What the next loop to keep comes after. */
  copy(): Copy
  /** Gives the loop, once; nothing when there is none, or when it was cleared. */
  held(): Held | undefined
}

/** What these sets hold, each as the device tells what it held. */
export function found(sets: string): Found

/** The program, as the host's `run.Module` reads it. */
export class FlooperPage extends Program {}
