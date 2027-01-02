// What plays the strings: the page's own keys, by fingers, a mouse and letters, and the MIDI keyboards of the browser. The
// page's keys speak as one MPE keyboard more, where each finger has a channel of its own. The audio thread hears them while the
// strings are chosen.

import { fingers } from "../prosopon/press"
import { type Lack, lack } from "./lack"

export namespace hands {
  /** The keyboards of the page's module, `hands::script::Keyboards`: the page's own keys among them, each by the name of its port. What it answers is what they say, as bytes for the audio thread; nothing when
   *  it is not for the strings. */
  export type Keyboards = {
    /** Listens to a port, and answers whether it does from now on. A fifth keyboard is not heard, and neither are the ports of an Osmose where its keys are not. */
    plug(port: string, name: string): boolean
    read(port: string, bytes: Uint8Array): Uint8Array
    /** The port is gone, and its notes end. */
    unplug(port: string): Uint8Array
    /** All notes end, and the keyboards stay as they were set. */
    let_go(): Uint8Array
  }

  export type Hands = {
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

  type Note = { readonly channel: number; readonly note: number; readonly key: Element }

  const past = (way: number): number => Math.sign(way) * Math.max(0, Math.abs(way) - STILL)
  const byte = (share: number): number => Math.round(127 * Math.min(1, Math.max(0, share)))

  /** Hears the hands by `ports`. `tell` is given what they say, for the audio thread; `runs` answers whether it could be heard now; `heard` is given the names of the MIDI keyboards when they change. */
  export const listen = (ports: Keyboards, tell: (told: Uint8Array) => void, runs: () => boolean, heard: (names: readonly string[]) => void): Hands => {
    ports.plug(PAGE, "")
    const say = (port: string, bytes: Uint8Array): void => {
      const told = runs() ? ports.read(port, bytes) : new Uint8Array()
      if (told.length > 0) tell(told)
    }

    // What sounds of the page's keys, and of that what each letter that is down plays.
    const sounding = new Set<Note>()
    const letters = new Map<string, Note>()
    // The first is the one that is longest free, so that a string that still sounds keeps its bend.
    const free = [...CHANNELS]
    const strike = (key: Element, hard: number): Note | undefined => {
      if (!runs()) return
      const channel = free.shift()
      if (channel === undefined) return
      const struck = { channel, note: Number(key.getAttribute("data-note")), key }
      sounding.add(struck)
      key.setAttribute("data-down", "")
      say(PAGE, Uint8Array.of(0xe0 | channel, 0, 64, 0xd0 | channel, 0, 0x90 | channel, struck.note, hard))
      return struck
    }
    // `along` and `up` are the way from where it was struck; `half` and `high` what a half tone and the whole pressure take.
    const bend = (struck: Note, along: number, up: number, half: number, high: number): void => {
      if (!sounding.has(struck)) return
      const { channel } = struck
      const bent = Math.min(16383, Math.round(8192 * (1 + Math.min(BENDS, Math.max(-BENDS, past(along) / half)) / BENDS)))
      say(PAGE, Uint8Array.of(0xe0 | channel, bent & 127, bent >> 7, 0xd0 | channel, byte(past(up) / high)))
    }
    const lift = (struck: Note | undefined): void => {
      if (struck === undefined || !sounding.delete(struck)) return
      free.push(struck.channel)
      if (![...sounding].some(({ key }) => key === struck.key)) struck.key.removeAttribute("data-down")
      say(PAGE, Uint8Array.of(0x80 | struck.channel, struck.note, 64))
    }
    const release = (code: string): void => {
      lift(letters.get(code))
      letters.delete(code)
    }

    // A finger holds its key also where it slides off.
    fingers(target => target.closest(".key"), ({ region: key, clientX, clientY, y, wide, high }) => {
      const struck = strike(key, Math.round(SOFT + ((HARD - SOFT) * y) / high))
      if (struck === undefined) return null
      const half = ((key.closest(".white") === null ? wide / BLACK : wide) * 7) / 12
      // The way is taken from the places in the window, which are not rounded to a pixel.
      return { move: at => bend(struck, at.clientX - clientX, clientY - at.clientY, half, high), end: () => lift(struck) }
    })
    // A long touch opens no menu over the keys.
    addEventListener("contextmenu", e => void (e.target instanceof Element && e.target.closest(".keys") !== null && e.preventDefault()))

    // A letter is a place on the board, whatever the person's language prints on it.
    addEventListener("keydown", e => {
      if (e.repeat || e.ctrlKey || e.metaKey || e.altKey || !e.code.startsWith("Key") || letters.has(e.code)) return
      const key = document.querySelector(`.key[data-letter="${e.code.slice(3)}"]`)
      const struck = key === null ? undefined : strike(key, LETTER)
      if (struck !== undefined) letters.set(e.code, struck)
    })
    addEventListener("keyup", e => {
      // While the command key of a Mac is down, no letter is told that comes up.
      if (e.key === "Meta") [...letters.keys()].forEach(release)
      else release(e.code)
    })
    // Another window hears the letters come up.
    addEventListener("blur", () => [...letters.keys()].forEach(release))

    const rest = (): void => {
      sounding.forEach(({ key, channel }) => {
        key.removeAttribute("data-down")
        free.push(channel)
      })
      sounding.clear()
      letters.clear()
      tell(ports.let_go())
    }

    const names = new Map<string, string>()
    const plug = (input: MIDIInput): void => {
      if (ports.plug(input.id, `${input.manufacturer ?? ""} ${input.name ?? ""}`)) names.set(input.id, input.name ?? "A keyboard")
      input.onmidimessage = ({ data }) => say(input.id, data ?? new Uint8Array())
    }
    return {
      rest,
      ask: async () => {
        if (navigator.requestMIDIAccess === undefined) return "Missing"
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
