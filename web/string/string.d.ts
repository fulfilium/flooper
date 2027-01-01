// The module of `crates/string-page`, which the build puts beside the bundle.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The circuit that is played, and what was heard of its last stroke. */
export class Played {
  constructor(rate: number)
  /** How many forms the circuit has. Below, `form` is the number of one. */
  forms(): number
  module(form: number): Uint8Array<ArrayBuffer>
  /** The module of the opened circuit, which gives each value inside its calls and keeps the same state. */
  openedModule(form: number): Uint8Array<ArrayBuffer>
  openedFreeFrom(form: number): number
  openedGives(): number
  remembers(): number
  /** What goes from the state of one form into that of another: where from, where to and how many bytes, in threes. */
  rows(from: number, to: number): Uint32Array
  numbers(): Uint8Array
  freeFrom(form: number): number
  takes(): number
  gives(): number
  heard(): number
  rest(): Uint8Array
  /** What goes in at the sample of a stroke. */
  stroke(velocity: number): Uint8Array
  /** A stroke is heard from here on. */
  begin(): void
  /** What came out at the next samples. */
  hear(records: Uint8Array): void
  /** For how many samples a stroke is drawn. */
  drawn(): number
  /** A list of `Greatest`, as JSON. */
  greatest(): string
  lines(props: string, wide: number, high: number, ink: number, zero: number): Uint32Array
  version(props: string, wide: number): string
  pixels(props: string, wide: number): Uint8Array
  across(wide: number): number
}

/** The wires beside a line of the diagram, for a canvas. */
export function wires(props: string, wide: number, high: number, ink: number): Uint32Array

/** An ask that waits for a `T`, which `prosopon::Waits` writes as the ask alone. */
type Waits<A, T> = A & { readonly waits?: (told: T) => void }

/** What the program asks of this script: `app::Own`. */
export type Own<A> =
  | { readonly type: "Open"; readonly ask: Waits<A, "Ready" | "NoSound" | "NoCircuit"> }
  | { readonly type: "Strike"; readonly ask: Waits<A, "Struck">; readonly velocity: number }
  | { readonly type: "Change"; readonly ask: Waits<A, "Changed">; readonly form: number }

/** The value of a signal that was furthest from zero, in words: `signal::Greatest`. */
export type Greatest = { readonly signal: number; readonly words: string }

/** How the program names its source of news. */
export type From = Waits<"sound", readonly Greatest[]>

/** The program, as the host's `run.Module` reads it. */
export class StringPage extends Program {}
