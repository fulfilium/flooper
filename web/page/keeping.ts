// The loop from one visit to the next: one root on its pieces, in one set of the device. A keep replaces the root, so the
// device has the loop as it was or as it is, and never a part. `crates/flooper-page/src/kept.rs` says what a root is.

import device from "../prosopon/device"
import type { Name, Named } from "../wire/generated/prosopon"
import { type Held, found } from "./flooper.js"

export namespace keeping {
  /** The loop as the program knows it: how many recordings had begun, its pieces' places on the tapes, and its decisions. */
  export type Loop = { readonly begun: number; readonly pieces: readonly number[]; readonly events: readonly string[] }

  /** What came of it: the device may have no room or not let us, and another recording may have begun meanwhile. */
  export type Came = "Kept" | "NoRoom" | "Barred" | "Gone"

  /** A piece of the tapes as they lie after so many recordings, once they lie still; nothing when another has begun. */
  export type Piece = (begun: number, place: number) => Promise<Uint8Array | null>

  export type T = {
    readonly held: Held | undefined
    readonly keep: (loop: Loop, piece: Piece) => Promise<Came>
  }

  /** `elsewhere` is told when another tab has kept a loop of its own. */
  export const open = async (elsewhere: () => void): Promise<T> => {
    const set = await device.open("flooper")
    const last = found(JSON.stringify(set.held.type === "Barred" ? [] : set.held.things))
    // What the next keep replaces, and what this page has seen or brought.
    let roots = JSON.parse(last.roots()!) as Name[]
    const ours = new Set(roots)
    // The last loop kept, and how many recordings of this visit are in it; none when another tab kept it.
    let copy = last.copy()
    let begun: number | undefined = 0

    const replace = async (head: string, rests: readonly (Named | Name)[]) => {
      const thing = JSON.parse(head) as Named
      ours.add(thing.name)
      const came = await set.keep([{ thing, rests }], "Person", roots)
      if (came === "Kept") roots = [thing.name]
      return came
    }
    set.hear(({ things }) => {
      const theirs = found(JSON.stringify(things))
      const fresh = (JSON.parse(theirs.roots()!) as Name[]).filter(name => !ours.has(name))
      if (fresh.length === 0) return
      fresh.forEach(name => ours.add(name))
      roots.push(...fresh)
      ;[copy, begun] = [theirs.copy(), undefined]
      elsewhere()
    })

    const move = async (loop: Loop, piece: Piece): Promise<Came> => {
      const events = [...loop.events]
      if (begun === loop.begun) {
        const came = await replace(copy.head(events)!, JSON.parse(copy.pieces()!) as Name[])
        if (came !== "Lacks") return came
      }
      const next = copy.next()
      const rests: Named[] = []
      for (const place of loop.pieces) {
        const samples = await piece(loop.begun, place)
        if (samples === null) return "Gone"
        rests.push(JSON.parse(next.piece(samples)!) as Named)
      }
      const came = await replace(next.head(events)!, rests)
      if (came === "Kept") [copy, begun] = [next, loop.begun]
      // Everything was brought, so nothing lacks.
      return came as Came
    }

    // What was cleared is forgotten here and at no other time, for a page that is open can still put it back.
    const held = last.held()
    if (held === undefined) await set.keep([], "Person", roots)

    let wanted: Loop | undefined
    // What is being done, one after the other.
    let done: Promise<unknown> = Promise.resolve()
    return {
      held,
      keep: (loop, piece) => {
        wanted = loop
        const mine = done.then(() => (wanted === loop ? move(loop, piece) : "Gone"))
        done = mine.catch(() => {})
        return mine
      },
    }
  }
}
export default keeping
