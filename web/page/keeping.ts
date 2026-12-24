// The loop from one visit to the next. A set of the device only grows, and a looper throws most of what it makes away, so
// there are two sets, and the loop is in one of them. The next one goes to the other, and when all of it is there the first
// is forgotten. `crates/flooper-page/src/kept.rs` says what a set has to hold to be a loop.

import device from "../prosopon/device"
import type { Named } from "../wire/generated/prosopon"
import { Copy, type Held, found } from "./flooper.js"

export namespace keeping {
  /** The loop as the program knows it: how many recordings had begun, its pieces' places on the tapes, and its decisions. */
  export type Loop = { readonly begun: number; readonly pieces: readonly number[]; readonly events: readonly string[] }

  /** What came of it: the device may have no room or not let us, another recording may have begun meanwhile, and another tab
   * may have forgotten the set. */
  export type Came = "Kept" | "NoRoom" | "Barred" | "Gone" | "Elsewhere"

  /** A piece of the tapes as they lie after so many recordings, once they lie still; nothing when another has begun. */
  export type Piece = (begun: number, place: number) => Promise<Uint8Array | null>

  export type T = {
    readonly held: Held | undefined
    readonly keep: (loop: Loop, piece: Piece) => Promise<Came>
  }

  type Set = { readonly device: device.T; readonly lost: Promise<"Elsewhere">; dirty: boolean }
  type Which = 0 | 1

  /** `elsewhere` is told when another tab has forgotten the loop that was here, for one of its own. */
  export const open = async (elsewhere: () => void): Promise<T> => {
    const opened = async (which: Which): Promise<Set> => {
      let lose = (_: "Elsewhere"): void => {}
      const lost = new Promise<"Elsewhere">(done => (lose = done))
      const of = await device.open(`flooper ${which}`, () => {
        lose("Elsewhere")
        // A set that was opened again is told of twice.
        if (sets[which] === mine) forgotten(which)
      })
      const mine = { device: of, lost, dirty: of.held.type !== "Barred" && of.held.things.length > 0 }
      return mine
    }
    const both = async (): Promise<[Set, Set]> => [await opened(0), await opened(1)]
    // The loop that is held. One that was cleared is forgotten. A set without a head is left as it is, for another tab may be
    // writing to it; whoever writes there next empties it before.
    const look = async (): Promise<Held | undefined> => {
      const last = found(JSON.stringify(sets.map(set => set.device.held)))
      for (const which of last.cleared) if ((await forget(which as Which)) !== "Kept") break
      return last.held()
    }
    // The device may refuse this too, as when it is full. The set then still has what it had.
    const forget = async (which: Which): Promise<Came> => {
      if (which === at) at = undefined
      try {
        await sets[which].device.forget()
        return "Kept"
      } catch (x) {
        return x instanceof DOMException && x.name === "QuotaExceededError" ? "NoRoom" : "Barred"
      } finally {
        sets[which] = await opened(which)
      }
    }

    // The set that has the loop, and how many recordings of this visit are in it; none when the loop is another tab's.
    let at: Which | undefined
    let begun: number | undefined = 0
    let copy = new Copy()
    let sets: [Set, Set] = await both()
    // What is being done, one after the other.
    let last: Promise<unknown> = Promise.resolve()
    const after = <V>(then: () => Promise<V>): Promise<V> => {
      const mine = last.then(then)
      last = mine.catch(() => {})
      return mine
    }

    const forgotten = (which: Which): void => {
      if (which !== at) return
      begun = undefined
      void after(async () => {
        sets = await both()
        await find()
      })
      elsewhere()
    }
    const find = async (): Promise<Held | undefined> => {
      const held = await look()
      ;[at, copy] = [held?.set as Which | undefined, held?.copy() ?? copy]
      return held
    }
    const add = async (set: Set, thing: string | undefined): Promise<Came> => {
      if (thing === undefined) throw new Error("a thing has a name")
      set.dirty = true
      return Promise.race([set.device.keep([JSON.parse(thing) as Named]), set.lost])
    }

    let wanted: Loop | undefined
    const move = async (loop: Loop, piece: Piece): Promise<Came> => {
      const to = at === 0 ? 1 : 0
      if (sets[to].dirty) {
        const came = await forget(to)
        if (came !== "Kept") return came
      }
      const set = sets[to]
      const next = copy.next()
      for (const place of loop.pieces) {
        const samples = await piece(loop.begun, place)
        if (samples === null) return "Gone"
        const came = await add(set, next.piece(samples))
        if (came !== "Kept") return came
      }
      const came = await add(set, next.head([...loop.events]))
      if (came !== "Kept") return came
      const before = at
      ;[at, begun, copy] = [to, loop.begun, next]
      if (before !== undefined) await forget(before)
      return "Kept"
    }

    return {
      held: await find(),
      keep: (loop, piece) => {
        wanted = loop
        return after(async () => {
          if (wanted !== loop) return "Gone"
          return at === undefined || begun !== loop.begun ? move(loop, piece) : add(sets[at], copy.head([...loop.events]))
        })
      },
    }
  }
}
export default keeping
