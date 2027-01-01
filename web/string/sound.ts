// The sound of the page, and the circuit once more, opened, for what is drawn: it starts from what the audio thread remembered
// before a stroke and goes as far as the stroke was heard.

import canvas from "../prosopon/canvas"
import { BLOCK, type Form, Forms, type Plan, type Rows } from "./player"
import { type Greatest, Played } from "./string.js"
import type { Act, Changed, Options, Struck } from "./worklet"

export namespace sound {
  export type Sound = {
    readonly played: Played
    /** Strikes as a keyboard with this velocity. It comes when the audio thread is awake and has the stroke. */
    readonly strike: (velocity: number) => Promise<void>
    /** From the next block on, the form with this number plays, and the strings sound on. */
    readonly change: (form: number) => void
    /** Gives `told` the greatest values of the last stroke whenever they change. */
    readonly tell: (told: (greatest: readonly Greatest[]) => void) => void
    /** A browser wakes a sound only in a press. */
    readonly wake: () => void
    /** Comes when the audio thread ends by itself. */
    readonly ended: Promise<unknown>
  }

  // How long a stroke waits for a sound that sleeps, in milliseconds. A later one is no answer to the press: the press became
  // a scroll, which wakes no sound, or a call has the sound of the phone.
  const PATIENCE = 1000

  const threes = (numbers: Uint32Array): Rows => Array.from({ length: numbers.length / 3 }, (_, n) => [numbers[3 * n]!, numbers[3 * n + 1]!, numbers[3 * n + 2]!])

  /** Makes the sound ready. It sleeps until the first press. It sets `heardStroke` once it is ready, and whenever what was heard of a stroke changes. */
  export const open = async (heardStroke: canvas.Cell<Played | null>): Promise<Sound | "NoSound" | "NoCircuit"> => {
    let context: AudioContext
    try {
      context = new AudioContext({ latencyHint: "interactive" })
      if (context.audioWorklet === undefined) return "NoSound"
    } catch {
      return "NoSound"
    }
    const { sampleRate: rate } = context
    const played = new Played(rate)
    const forms = Array.from({ length: played.forms() }, (_, form) => form)
    const plan = (form: number): Plan => ({ remembers: played.remembers(), numbers: played.numbers(), free: played.freeFrom(form), takes: played.takes(), gives: played.gives(), heard: played.heard(), rest: played.rest() })
    const eye = (form: number): Plan => ({ ...plan(form), free: played.openedFreeFrom(form), gives: played.openedGives() })
    // What the opened circuit remembers stands where the circuit has it, so both have these rows.
    const after = forms.map(form => forms.map((old): Rows => threes(played.rows(old, form))))
    const made = (bytes: (form: number) => Uint8Array<ArrayBuffer>, plan: (form: number) => Plan): Promise<Form[] | null> =>
      Promise.all(forms.map(async form => ({ module: await WebAssembly.compile(bytes(form)), plan: plan(form), after: after[form]! }))).catch(() => null)
    const [module, opened] = await Promise.all([
      made(form => played.module(form), plan),
      made(form => played.openedModule(form), eye),
      context.audioWorklet.addModule(new URL("./worklet.js", import.meta.url)),
    ])
    if (module === null || opened === null) return "NoCircuit"
    const node = new AudioWorkletNode(context, "circuit", {
      processorOptions: { forms: module, eye: eye(0) } satisfies Options,
      numberOfInputs: 0,
      outputChannelCount: [1],
    })
    // Chromium 154 tells this handler, and tells no listener that is added.
    const ended = new Promise(end => (node.onprocessorerror = end))
    void ended.then(() => context.close())
    node.connect(context.destination)

    const again = new Forms(opened)
    const drawn = played.drawn()
    // The stroke that is heard, and those that the audio thread has but nobody heard yet.
    let stroke: { readonly heard: Struck; blocks: number } | null = null
    const coming: (Struck | Changed)[] = []
    let tell = (_: readonly Greatest[]): void => {}
    let said = ""
    // How many strokes and changes were sent and not yet told of. The first of them may have fallen on the strings already, so the stroke
    // that is drawn goes no further. While the phone has the sound, no word comes: the pictures stand still, and the word
    // comes when the sound runs again. When the audio thread ended, it never comes, and the page says that the sound does not
    // run.
    let sent = 0
    const send = (act: Act): void => {
      node.port.postMessage(act)
      sent++
    }
    node.port.onmessage = ({ data }: MessageEvent<Struck | Changed>) => {
      coming.push(data)
      sent--
    }
    /** Plays the stroke again as far as this frame. */
    const play = (now: number): void => {
      if (stroke === null) return
      const upto = Math.min(now - stroke.heard.frame, drawn)
      if (stroke.blocks * BLOCK >= upto) return
      for (; stroke.blocks * BLOCK < upto; stroke.blocks++) {
        again.player.block(stroke.blocks === 0 ? stroke.heard.act : undefined)
        played.hear(again.player.given)
      }
      heardStroke.set(played)
      const greatest = played.greatest()
      if (greatest !== said) tell(JSON.parse(greatest) as readonly Greatest[])
      said = greatest
    }
    const follow = (): void => {
      requestAnimationFrame(follow)
      const now = (context.currentTime - (context.outputLatency || context.baseLatency || 0)) * rate
      while (coming[0] !== undefined && coming[0].frame <= now) {
        const heard = coming.shift()!
        if (heard.type === "Changed") {
          play(heard.frame)
          again.change(heard.form)
        } else {
          stroke = { heard, blocks: 0 }
          again.from(heard.form, heard.state)
          played.begin()
          heardStroke.set(played)
        }
      }
      if (stroke === null || sent > 0) return
      play(now)
    }
    requestAnimationFrame(follow)

    const runs = (): boolean => context.state === "running"
    let next: { readonly act: Uint8Array; readonly until: number } | null = null
    heardStroke.set(played)
    return {
      played,
      strike: async velocity => {
        const act = played.stroke(velocity)
        if (runs()) return send(act)
        // Chromium may leave out some blocks just after the first, so a stroke goes to a thread that runs. Of several that
        // wait, the last is the one.
        next = { act, until: performance.now() + PATIENCE }
        await context.resume().catch(() => {})
        if (next !== null && runs() && performance.now() < next.until) send(next.act)
        next = null
      },
      change: send,
      tell: told => (tell = told),
      wake: () => {
        if (!runs()) context.resume().catch(() => {})
      },
      ended,
    }
  }
}
export default sound
