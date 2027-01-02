// The module of `crates/circles-page`, which the build puts beside the bundle.

import type { Program } from "../prosopon/program"
import type { Lack } from "./lack"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The fills of the picture `props` while sample `n` is heard. */
export function picture(props: string, n: number, wide: number, bar: number, layer: number, ground: number, hand: number): Uint32Array

/** How loud what was played is, since a sound with the start of this number began: its shares from number `first` on. */
export function played(start: number, first: number, levels: Float32Array): void

/** An ask that waits for a `T`, which `prosopon::Waits` writes as the ask alone. */
type Waits<A, T> = A & { readonly waits?: (told: T) => void }

/** That `sample` was heard at `ms` of the wall clock: `app::Heard`. */
export type Heard = { readonly sample: number; readonly ms: number }

/** Whether the microphone is there: `app::Listens`. */
export type Listens = { readonly type: "Listens" } | { readonly type: "Lacks"; readonly lack: Lack | "Apart" }

/** What this script tells by itself: `app::News`. */
export type News = { readonly type: "Plays"; readonly heard: Heard } | { readonly type: "Across"; readonly columns: number } | { readonly type: "Struck" } | { readonly type: "Unplugged" }

/** What the program asks of this script: `app::Own`. */
export type Own<A> =
  | { readonly type: "Open"; readonly ask: Waits<A, Heard>; readonly start: number }
  | { readonly type: "Press"; readonly ask: Waits<A, "Sent">; readonly pressed: readonly number[] }
  | { readonly type: "Close"; readonly ask: Waits<A, "Sent"> }
  | { readonly type: "Strings"; readonly ask: Waits<A, "Sent"> }
  | { readonly type: "Microphone"; readonly ask: Waits<A, Listens> }

/** How the program names its sources of news. */
export type From = Waits<"sound" | "page", News>

/** The keyboards, as `hands.Keyboards` says them. */
export class Keyboards {
  plug(port: string, name: string): boolean
  read(port: string, bytes: Uint8Array): Uint8Array
  unplug(port: string): Uint8Array
  let_go(): Uint8Array
}

/** The program, as the host's `run.Module` reads it. */
export class CirclesPage extends Program {}
