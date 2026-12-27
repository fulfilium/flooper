// The loop from one visit to the next: one root on its pieces, in one set of the device. A keep replaces the root, so the
// device has the loop as it was or as it is, and never a part. `crates/flooper-page/src/kept.rs` says what a root is.

import device from "../prosopon/device"
import type { Name, Named, Root } from "../wire/generated/prosopon"
import carry from "./carry"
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
    // Read first: a tab that carries at the same time has then kept the root before it emptied them.
    const old = await carry.old()
    const set = await device.open("flooper")
    const last = found(JSON.stringify([...(set.held.type === "Barred" ? [] : set.held.things), ...old.things]))
    // What the next keep replaces, and what this page has seen or brought.
    let roots = JSON.parse(last.roots()!) as Name[]
    const ours = new Set(roots)
    // The last loop kept, and how many recordings of this visit are in it; none when another tab kept it.
    let copy = last.copy()
    let begun: number | undefined = 0

    const replace = async (thing: Named, rests: readonly (Named | Name)[]) => {
      ours.add(thing.name)
      const replaced = [...roots]
      const came = await set.keep([{ thing, whose: "Person", rests, instead: replaced }])
      // What another tab kept while this was written is still there, for the next keep to replace.
      if (came === "Kept") roots = [thing.name, ...roots.filter(name => !replaced.includes(name))]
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
        const came = await replace(JSON.parse(copy.head(events)!) as Named, JSON.parse(copy.pieces()!) as Name[])
        if (came !== "Lacks") return came
      }
      const next = copy.next()
      const rests: Named[] = []
      for (const place of loop.pieces) {
        const samples = await piece(loop.begun, place)
        if (samples === null) return "Gone"
        rests.push(JSON.parse(next.piece(samples)!) as Named)
      }
      const came = await replace(JSON.parse(next.head(events)!) as Named, rests)
      if (came === "Kept") [copy, begun] = [next, loop.begun]
      // Everything was brought, so nothing lacks.
      return came as Came
    }

    const [root, over] = [last.root(), last.over()]
    const held = last.held()
    // The page does not wait for this. A loop of the old sets becomes a root before it is taken from them, and a page that
    // ends on the way does it all again at the next opening. What was cleared is forgotten here and at no other time, for a
    // page that is open can still put it back.
    const carried = async (): Promise<void> => {
      if (held === undefined) {
        // Nothing to carry. A loop that was cleared goes from the roots first, so that no older loop comes back. A set with no root
        // needs no word that it is over.
        const rooted = set.held.type !== "Barred" && set.held.things.length > 0
        if (!rooted || over === undefined || (await replace(JSON.parse(over) as Named, [])) === "Kept") await old.forget()
        return
      }
      if (old.things.length === 0) return
      const { thing, rests } = JSON.parse(root!) as Root
      // The device may have the pieces already, and then it needs no room for them.
      let came = await replace(thing, rests.map(piece => piece.name))
      if (came === "Lacks") came = await replace(thing, rests)
      if (came === "Kept") await old.forget()
    }

    let wanted: Loop | undefined
    // What is being done, one after the other.
    let done: Promise<unknown> = carried()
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
