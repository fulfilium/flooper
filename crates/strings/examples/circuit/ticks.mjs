// Times the modules that `main.rs` beside this file wrote, and that of `looper.rs`, as an audio thread plays them: in blocks
// of 128 samples. `main.rs` says how to run it.

import { readFileSync } from "node:fs"
import { join } from "node:path"

const RATE = 48_000
const BLOCK = 128
// `states.rs` has the same figures.
const SECONDS = 5
const AGAIN = 4_800
const APART = 50

const [, , directory, looper] = process.argv

/** Only the last `SECONDS` are timed. */
const time = (name, seconds, block) => {
  const times = []
  for (let from = 0; from < seconds * RATE; from += BLOCK) {
    const took = block(from)
    if (from >= (seconds - SECONDS) * RATE) times.push((took * 1_000) / BLOCK)
  }
  times.sort((a, b) => a - b)
  console.log(`${name}: ${times[times.length >> 1].toFixed(3)} us a sample, the worst block ${times.at(-1).toFixed(3)}`)
}

const circuit = name => {
  const read = kind => readFileSync(join(directory, `${name}.${kind}`))
  const { free, gives, keys } = JSON.parse(read("json"))
  const rest = read("rest")
  const struck = read("struck")
  const numbers = read("numbers")
  const { memory, 0: run, 1: tune } = new WebAssembly.Instance(new WebAssembly.Module(read("wasm"))).exports
  const output = Math.ceil((free + Math.max(BLOCK * rest.length, numbers.length)) / 16) * 16
  memory.grow(Math.ceil((output + BLOCK * gives) / 65_536))
  const bytes = new Uint8Array(memory.buffer)
  bytes.set(numbers, free)
  tune(free, output, 1)
  for (let n = 0; n < BLOCK; n++) bytes.set(rest, free + n * rest.length)
  // The speed of each hammer has 8 bytes.
  const speed = (n, key, from) => {
    const at = rest.length - 8 * (keys - key)
    bytes.set(from.subarray(at, at + 8), free + n * rest.length + at)
  }
  /** `strikes` says whether a key is struck at a sample. */
  const plays = strikes => from => {
    const now = []
    for (let key = 0; key < keys; key++) for (let n = 0; n < BLOCK; n++) if (strikes(from + n, key)) now.push([n, key])
    for (const [n, key] of now) speed(n, key, struck)
    const began = performance.now()
    run(free, output, BLOCK)
    const took = performance.now() - began
    for (const [n, key] of now) speed(n, key, rest)
    return took
  }
  time(`${name}, at rest`, SECONDS, plays(() => false))
  if (keys > 1) time(`${name}, ten keys struck and held`, SECONDS, plays((at, key) => at === 0 && key % 8 === 0 && key < 80))
  time(`${name}, all struck once`, SECONDS, plays((at, key) => at === key * APART))
  time(`${name}, all struck ten times a second`, SECONDS, plays((at, key) => at % AGAIN === (key * APART) % AGAIN))
  time(`${name}, a hundred seconds after that`, 100, plays(() => false))
}

circuit("one")
circuit("all")

const { exports: strings } = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(looper)))
for (const [state, words] of ["at rest", "ten keys struck and held", "all struck once", "all struck ten times a second"].entries()) {
  strings.begin(state)
  time(`the looper, ${words}`, SECONDS, () => {
    const began = performance.now()
    strings.block()
    return performance.now() - began
  })
}
