// The module of `crates/circles-page`, which the build puts beside the bundle.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The fills of the picture `props` while sample `n` is heard. */
export function picture(props: string, n: number, wide: number, bar: number, layer: number, ground: number, hand: number): Uint32Array

/** An ask that waits for a `T`, which `prosopon::Waits` writes as the ask alone. */
type Waits<A, T> = A & { readonly waits?: (told: T) => void }

/** That `sample` was heard at `ms` of the wall clock: `app::Heard`. */
export type Heard = { readonly sample: number; readonly ms: number }

/** What the program asks of this script: `app::Own`. */
export type Own<A> =
  | { readonly type: "Open"; readonly ask: Waits<A, Heard>; readonly start: number }
  | { readonly type: "Press"; readonly ask: Waits<A, "Sent">; readonly pressed: readonly number[] }
  | { readonly type: "Close"; readonly ask: Waits<A, "Sent"> }

/** How the program names its source of news. */
export type From = Waits<"sound", Heard>

/** The program, as the host's `run.Module` reads it. */
export class CirclesPage extends Program {}
