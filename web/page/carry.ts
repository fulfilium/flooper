// Before the looper kept a root, a device held the loop in one of two sets, `flooper 0` and `flooper 1`: a head and its
// pieces, each thing by itself. `keeping.ts` keeps the loop they hold as a root, and only then empties them.
//
// They are read here as they lie and not by `device.open`, which first writes each thing of such a set as a root: a full
// device refuses that, and the loop would not be seen.

import type { Thing } from "../wire/generated/prosopon"

export namespace carry {
  export type Old = {
    /** What the two sets hold; nothing on a device that has none. */
    readonly things: readonly Thing[]
    /** Empties them. */
    readonly forget: () => Promise<void>
  }

  const got = <V>(request: IDBRequest<V>): Promise<V> =>
    new Promise((done, failed) => {
      request.onsuccess = () => done(request.result)
      request.onerror = () => failed(request.error)
    })

  // In such a database the pieces of a thing are under `[mark, name, place]`, and the one mark under "mark".
  const things = async (db: IDBDatabase): Promise<Thing[]> => {
    const tx = db.transaction(["things", "mark"])
    const mark = await got<string>(tx.objectStore("mark").get("mark"))
    const under = IDBKeyRange.bound([mark], [mark, []])
    const store = tx.objectStore("things")
    const [keys, values] = await Promise.all([got(store.getAllKeys(under)), got<(Uint8Array | true)[]>(store.getAll(under))])
    const found = new Map<string, string>()
    keys.forEach((key, n) => {
      const [, name] = key as [string, string]
      const piece = values[n]!
      // The other value says whose the thing is.
      if (piece === true) return
      let binary = found.get(name) ?? ""
      for (let i = 0; i < piece.length; i += 8192) binary += String.fromCharCode(...piece.subarray(i, i + 8192))
      found.set(name, binary)
    })
    return [...found.values()].map(btoa)
  }

  const emptied = (db: IDBDatabase): Promise<void> =>
    new Promise(done => {
      const tx = db.transaction("things", "readwrite", { durability: "strict" })
      tx.objectStore("things").clear()
      // What stays is found again at the next opening.
      tx.oncomplete = tx.onabort = () => done()
    })

  const NONE: Old = { things: [], forget: async () => {} }

  const read = async (): Promise<Old> => {
    const there = new Set((await indexedDB.databases()).map(({ name }) => name))
    const names = ["kept flooper 0", "kept flooper 1"].filter(name => there.has(name))
    const sets = await Promise.all(names.map(name => got(indexedDB.open(name))))
    return { things: (await Promise.all(sets.map(things))).flat(), forget: async () => void (await Promise.all(sets.map(emptied))) }
  }

  /** A browser that keeps nothing for this page has nothing old either, and what cannot be read is not emptied. */
  export const old = (): Promise<Old> => read().catch(() => NONE)
}
export default carry
