// What plays the strings: the page's own keys, by fingers, a mouse and letters, and the MIDI keyboards of the browser. The
// page's keys speak as one MPE keyboard more, where each finger has a channel of its own.

import { Keyboards } from "./flooper.js"
import { type Lack, lack } from "./lack"

export namespace hands {
  export type Plays = "Microphone" | "Strings"

  export type Hands = {
    /** Says whose hands are heard from now on: with the strings all, and with the microphone none. */
    readonly choose: (plays: Plays) => void
    /** All fingers let go. What they do after that is nothing until they strike again. */
    readonly rest: () => void
    /** Asks for the MIDI keyboards, and gives the names of those that are heard. Call it in a press: a browser may ask the person. */
    readonly ask: () => Promise<Lack | readonly string[]>
  }

  // The name of the page's own port, which no port of the browser has.
  const PAGE = "the page"

  // The members of an MPE zone, by their bytes. They bend over 48 half tones to each side, unless a keyboard says otherwise.
  const CHANNELS = Array.from({ length: 15 }, (_, n) => n + 1)
  const BENDS = 48

  // A finger that rests is never still. This many pixels of its way mean nothing.
  const STILL = 8

  // How hard a letter strikes, and how hard a finger does at the far end of a key and at the near one.
  const LETTER = 80
  const [SOFT, HARD] = [45, 115]

  type Finger = { readonly channel: number; readonly note: number; readonly key: Element; readonly from: readonly [x: number, y: number]; readonly size: readonly [half: number, high: number] }

  const past = (way: number): number => Math.sign(way) * Math.max(0, Math.abs(way) - STILL)
  const byte = (share: number): number => Math.round(127 * Math.min(1, Math.max(0, share)))

  /** Hears the hands. `tell` is given what they say, for the audio thread; `runs` answers whether it could be heard now; `heard` is given the names of the MIDI keyboards when they change. */
  export const listen = (tell: (told: Uint8Array) => void, runs: () => boolean, heard: (names: readonly string[]) => void): Hands => {
    const ports = new Keyboards()
    ports.plug(PAGE, "")
    let plays: Plays = "Microphone"
    const open = (): boolean => plays === "Strings" && runs()
    const say = (port: string, bytes: Uint8Array): void => {
      const told = open() ? ports.read(port, bytes) : new Uint8Array()
      if (told.length > 0) tell(told)
    }

    // The fingers on the page's keys, by the pointer or the letter that each is.
    const fingers = new Map<number | string, Finger>()
    // The first is the one that is longest free, so that a string that still sounds keeps its bend.
    const free = [...CHANNELS]
    const strike = (id: number | string, key: Element, hard: number, x = 0, y = 0): void => {
      if (!open() || fingers.has(id)) return
      const channel = free.shift()
      if (channel === undefined) return
      const note = Number(key.getAttribute("data-note"))
      const { width, height } = key.getBoundingClientRect()
      const white = key.closest(".white") === null ? width / BLACK : width
      fingers.set(id, { channel, note, key, from: [x, y], size: [(white * 7) / 12, height] })
      key.setAttribute("data-down", "")
      say(PAGE, Uint8Array.of(0xe0 | channel, 0, 64, 0xd0 | channel, 0, 0x90 | channel, note, hard))
    }
    const move = (id: number, x: number, y: number): void => {
      const finger = fingers.get(id)
      if (finger === undefined) return
      const { channel, from, size } = finger
      const bend = Math.round(8192 * (1 + Math.min(BENDS, Math.max(-BENDS, past(x - from[0]) / size[0])) / BENDS))
      const bent = Math.min(16383, bend)
      say(PAGE, Uint8Array.of(0xe0 | channel, bent & 127, bent >> 7, 0xd0 | channel, byte(past(from[1] - y) / size[1])))
    }
    const lift = (id: number | string): void => {
      const finger = fingers.get(id)
      if (finger === undefined) return
      fingers.delete(id)
      free.push(finger.channel)
      if (![...fingers.values()].some(({ key }) => key === finger.key)) finger.key.removeAttribute("data-down")
      say(PAGE, Uint8Array.of(0x80 | finger.channel, finger.note, 64))
    }

    addEventListener("pointerdown", e => {
      const key = e.target instanceof Element ? e.target.closest(".key") : null
      if (key === null || e.button !== 0) return
      // It holds its key also where it slides off.
      key.setPointerCapture(e.pointerId)
      const { top, height } = key.getBoundingClientRect()
      strike(e.pointerId, key, Math.round(SOFT + ((HARD - SOFT) * (e.clientY - top)) / height), e.clientX, e.clientY)
    })
    addEventListener("pointermove", e => move(e.pointerId, e.clientX, e.clientY))
    for (const end of ["pointerup", "pointercancel"] as const) addEventListener(end, e => lift(e.pointerId))
    // A long touch opens no menu over the keys.
    addEventListener("contextmenu", e => void (e.target instanceof Element && e.target.closest(".keys") !== null && e.preventDefault()))

    // A letter is a place on the board, whatever the person's language prints on it.
    addEventListener("keydown", e => {
      if (e.repeat || e.ctrlKey || e.metaKey || e.altKey || !e.code.startsWith("Key")) return
      const key = document.querySelector(`.key[data-letter="${e.code.slice(3)}"]`)
      if (key !== null) strike(e.code, key, LETTER)
    })
    addEventListener("keyup", e => {
      // While the command key of a Mac is down, no letter is told that comes up.
      if (e.key === "Meta") [...fingers.keys()].filter(id => typeof id === "string").forEach(lift)
      else lift(e.code)
    })
    // Another window hears the letters come up.
    addEventListener("blur", () => [...fingers.keys()].forEach(lift))

    const rest = (): void => {
      fingers.forEach(({ key, channel }) => {
        key.removeAttribute("data-down")
        free.push(channel)
      })
      fingers.clear()
      tell(ports.let_go())
    }

    const names = new Map<string, string>()
    const plug = (input: MIDIInput): void => {
      if (ports.plug(input.id, `${input.manufacturer ?? ""} ${input.name ?? ""}`)) names.set(input.id, input.name ?? "A keyboard")
      input.onmidimessage = ({ data }) => say(input.id, data ?? new Uint8Array())
    }
    return {
      choose: chosen => {
        plays = chosen
        rest()
      },
      rest,
      ask: async () => {
        if (navigator.requestMIDIAccess === undefined) return "missing"
        const access = await navigator.requestMIDIAccess().catch(lack)
        if (typeof access === "string") return access
        access.onstatechange = ({ port }) => {
          if (!(port instanceof MIDIInput)) return
          if (port.state === "connected") plug(port)
          else {
            // It may have gone in the middle of a note.
            tell(ports.unplug(port.id))
            names.delete(port.id)
            // One for which there was no room.
            access.inputs.forEach(plug)
          }
          heard([...names.values()])
        }
        access.inputs.forEach(plug)
        return [...names.values()]
      },
    }
  }

  // How wide a black key is beside a white one.
  const BLACK = 0.66
}
export default hands
