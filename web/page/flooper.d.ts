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

/** The program, as the host's `run.Module` reads it. */
export class FlooperPage extends Program {}
