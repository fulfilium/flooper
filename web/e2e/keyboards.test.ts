// The browser's keyboards reach the page as messages, each with its moment. No keyboard is on this machine, so the scene stands
// in for the browser's list of them; the messages and the changes of the list are events of the browser's own kinds.

import assert from "node:assert/strict"
import { built } from "./built"

const { address, page, scene } = await built("keyboards")

type Told = readonly [moment: number, bytes: readonly number[]]

const opened = <T>(access: string, then: string): Promise<T> =>
  page.evaluate<T>(`(async () => {
    const { default: init } = await import("./flooper.js")
    await init({ module_or_path: "flooper_bg.wasm" })
    const { default: keyboards } = await import("./keyboards.js")
    const told = []
    const input = (id, name, maker = "") => Object.assign(Object.create(MIDIInput.prototype, { id: { value: id }, name: { value: name }, manufacturer: { value: maker }, state: { value: "connected", writable: true },
      onmidimessage: { value: null, writable: true } }))
    const access = { inputs: new Map([["1", input("1", "Osmose Port 1")], ["3", input("3", "MIDIIN2 (Osmose 61)")], ["4", input("4", "MIDIIN2 (Osmose 61)", "Any maker")]]), onstatechange: null }
    Object.defineProperty(navigator, "requestMIDIAccess", { configurable: true, value: ${access} })
    const answer = await keyboards.open((moment, bytes) => told.push([moment, [...bytes]]))
    ${then}
  })()`)

scene("what a keyboard says reaches the page with its moment, also from one that is plugged in later", async () => {
  await page.navigate(address)
  const { answer, stamps, told } = await opened<{ readonly answer: null; readonly stamps: readonly number[]; readonly told: readonly Told[] }>(
    "async () => access",
    `const stamps = []
    const say = (from, ...data) => {
      const event = new MIDIMessageEvent("midimessage", { data: Uint8Array.from(data) })
      stamps.push(event.timeStamp)
      from.onmidimessage?.(event)
    }
    const change = port => {
      const event = new Event("statechange")
      Object.defineProperty(event, "port", { value: port })
      access.onstatechange(event)
    }
    const [first, second] = [access.inputs.get("1"), input("2", "Any")]
    say(first, 0x91, 60, 90)
    say(access.inputs.get("3"), 0x91, 60, 90)
    say(access.inputs.get("4"), 0x91, 60, 90)
    say(first, 0xd1, 80)
    say(first, 0xb1, 74, 30)
    say(first, 0xf8)
    change(second)
    change(second)
    say(second, 0xd2, 80)
    second.state = "disconnected"
    change(second)
    return { answer, stamps, told }`,
  )
  assert.equal(answer, null)
  const [strike, , , , deeper, , pressed] = stamps
  // Each begins with the number of its keyboard. The Osmose's channel pressure is left out, and its controller 74 is a key pressed
  // deeper. What its second port on Windows repeats is not heard. A clock is nothing, and a keyboard that goes is told once.
  assert.deepEqual(told.slice(0, 3), [
    [strike, [0, 0x91, 60, 90]],
    [deeper, [0, 0xd1, 30, 30]],
    [pressed, [1, 0xd2, 80, 80]],
  ])
  assert.deepEqual(told.slice(3).map(([, bytes]) => bytes), [[1, 0, 0, 0]])
})

scene("the page says why there are no keyboards", async () => {
  await page.navigate(address)
  const refused = 'async () => { throw new DOMException("no", "NotAllowedError") }'
  assert.equal(await opened(refused, "return answer"), "refused")
  assert.equal(await opened("undefined", "return answer"), "missing")
})
