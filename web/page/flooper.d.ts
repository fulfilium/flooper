// The module of `crates/flooper-page`, which the build puts beside the bundle.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The map from the page's moments, in milliseconds, to the samples that are heard. */
export class Heard {
  constructor(rate: number)
  at(heard: number, said: number, made: number, moment: number): number
}

/** The program, as the host's `run.Module` reads it. */
export class FlooperPage extends Program {}
