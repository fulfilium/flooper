// What a block of all 88 keys takes in node, for the states of `strings/examples/circuit/states.rs`, in each of some built
// directories in turns, for ROUNDS rounds. `scripts/keys-node.sh` builds the directories and runs this.

import { readFileSync } from "node:fs"
import { join } from "node:path"
import { pathToFileURL } from "node:url"

import { BLOCK } from "../../string/player"
import type * as Works from "./works"

const ROUNDS = Number(process.env["ROUNDS"] ?? 2)

/** One built directory, named by its absolute path, its own `works.js`, so that a directory is timed with the code of the checkout that built it. */
const loaded = async (directory: string) => {
  const at = (name: string): string => join(directory, name)
  const works = (await import(pathToFileURL(at("works.js")).href)) as typeof Works
  const json = JSON.parse(readFileSync(at("all.json"), "utf8")) as Works.All
  const numbers = readFileSync(at("all.numbers"))
  const module = (name: string) => WebAssembly.compile(readFileSync(at(`${name}.wasm`)))
  return { directory, works, all: works.read(json, new Uint8Array(numbers).buffer), circuit: await module("all"), tuner: await module("tuner") }
}

/** The time of each block of one turn, in microseconds a sample. */
const turn = ({ works, all, circuit, tuner }: Awaited<ReturnType<typeof loaded>>, state: number): number[] => {
  const block = works.begun(works.circuit(all, state, circuit, tuner))
  const out = new Float32Array(BLOCK)
  return Array.from({ length: Math.floor((all.seconds * all.rate) / BLOCK) }, (_, number) => {
    const from = performance.now()
    block(out, number)
    return ((performance.now() - from) * 1000) / BLOCK
  })
}

const median = (some: readonly number[]): number => [...some].sort((a, b) => a - b)[some.length >> 1] ?? NaN

const built = await Promise.all(process.argv.slice(2).map(loaded))
const states = built[0]!.all.states
const turns = states.map(() => built.map((): number[][] => []))
for (let round = 0; round < ROUNDS; round++)
  states.forEach((_, state) =>
    built.forEach((one, n) => {
      // The first second is left out, in which V8 still compiles.
      turns[state]![n]!.push(turn(one, state).slice(Math.floor(one.all.rate / BLOCK)))
    }),
  )
states.forEach(({ name }, state) => {
  console.log(name)
  built.forEach(({ directory }, n) => {
    const each = turns[state]![n]!
    console.log(`  ${median(each.flat()).toFixed(2)} us a sample (turns: ${each.map(one => median(one).toFixed(2)).join(" ")})  ${directory}`)
  })
})
