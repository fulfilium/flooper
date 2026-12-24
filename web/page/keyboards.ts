// The MIDI keyboards, by the browser: those that are there and those that are plugged in later.

import { Keyboards } from "./flooper.js"
import { type Lack, lack } from "./lack"

export namespace keyboards {
  /** Hears what the keyboards say at a moment of the page's clock, as bytes for the audio thread. */
  export type Tell = (moment: number, told: Uint8Array) => void

  /** Asks for the keyboards, to which Safari has no way, and gives `tell` what they say until the page closes. Call it once, in a press: a browser may ask the person. */
  export const open = async (tell: Tell): Promise<Lack | null> => {
    if (navigator.requestMIDIAccess === undefined) return "missing"
    const access = await navigator.requestMIDIAccess().catch(lack)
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
