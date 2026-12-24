// The MIDI keyboards, by the browser: those that are there and those that are plugged in later.

import { Keyboard } from "./flooper.js"

export namespace keyboards {
  /** Hears what the keyboards say at a moment of the page's clock, as whole messages. */
  export type Tell = (moment: number, messages: Uint8Array) => void

  /** Why there are none: the person or the browser said no, or this browser has no way to them, as Safari. */
  export type Lack = "refused" | "missing"

  /** Asks for the keyboards, and gives `tell` what they say until the page closes. Call it in a press: a browser may ask the person. */
  export const open = async (tell: Tell): Promise<Lack | null> => {
    if (navigator.requestMIDIAccess === undefined) return "missing"
    const access = await navigator.requestMIDIAccess().catch((no: DOMException): Lack => (no.name === "NotAllowedError" || no.name === "SecurityError" ? "refused" : "missing"))
    if (typeof access === "string") return access
    const heard = new Set<string>()
    const hear = (input: MIDIInput): void => {
      if (heard.has(input.id)) return
      heard.add(input.id)
      const keyboard = new Keyboard(`${input.manufacturer ?? ""} ${input.name ?? ""}`)
      input.onmidimessage = ({ data, timeStamp }) => {
        const messages = keyboard.read(data ?? new Uint8Array())
        if (messages.length > 0) tell(timeStamp, messages)
      }
    }
    access.onstatechange = ({ port, timeStamp }) => {
      if (!(port instanceof MIDIInput)) return
      if (port.state === "connected") return hear(port)
      // It may have gone in the middle of a note.
      if (heard.delete(port.id)) tell(timeStamp, Keyboard.rest())
    }
    access.inputs.forEach(hear)
    return null
  }
}
export default keyboards
