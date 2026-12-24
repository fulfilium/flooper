// The MIDI keyboards, by the browser: those that are there and those that are plugged in later.

import { Keyboards } from "./flooper.js"

export namespace keyboards {
  /** Hears what the keyboards say at a moment of the page's clock, as bytes for the audio thread. */
  export type Tell = (moment: number, told: Uint8Array) => void

  /** Why there are none: the person or the browser said no, or there is no way to them here, as in Safari. */
  export type Lack = "refused" | "missing"

  /** Asks for the keyboards, and gives `tell` what they say until the page closes. Call it once, in a press: a browser may ask the person. */
  export const open = async (tell: Tell): Promise<Lack | null> => {
    if (navigator.requestMIDIAccess === undefined) return "missing"
    const access = await navigator.requestMIDIAccess().catch((no: DOMException): Lack => (no.name === "NotAllowedError" || no.name === "SecurityError" ? "refused" : "missing"))
    if (typeof access === "string") return access
    const ports = new Keyboards()
    const say = (moment: number, told: Uint8Array): void => {
      if (told.length > 0) tell(moment, told)
    }
    const hear = (input: MIDIInput): void => {
      ports.plug(input.id, `${input.manufacturer ?? ""} ${input.name ?? ""}`)
      input.onmidimessage = ({ data, timeStamp }) => say(timeStamp, ports.read(input.id, data ?? new Uint8Array()))
    }
    access.onstatechange = ({ port, timeStamp }) => {
      if (!(port instanceof MIDIInput)) return
      if (port.state === "connected") return hear(port)
      // It may have gone in the middle of a note.
      say(timeStamp, ports.unplug(port.id))
    }
    access.inputs.forEach(hear)
    return null
  }
}
export default keyboards
