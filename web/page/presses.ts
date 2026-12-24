// When a press is. The framework tells of a click, which comes when the finger leaves; a person plays by when it comes
// down. So a button in a part of the class `now` is clicked here at that moment, and the browser's own click is dropped.

export namespace presses {
  export type Presses = {
    /** The moment of the last press. */
    readonly moment: () => number
  }

  /** Listens on the page. The keys Space and Enter press the disc, unless another button has the focus. */
  export const listen = (): Presses => {
    let moment = 0
    // Whether the finger that is down has pressed already.
    let done = false
    const act = (button: HTMLButtonElement, at: Event): void => {
      moment = at.timeStamp
      button.click()
    }
    const now = (at: EventTarget | null): HTMLButtonElement | null => (at instanceof Element ? at.closest<HTMLButtonElement>(".now button") : null)
    const first = { capture: true }

    addEventListener("pointerdown", e => {
      const button = e.isPrimary && e.button === 0 ? now(e.target) : null
      done = button !== null
      if (button !== null) act(button, e)
    }, first)
    addEventListener("click", e => {
      if (!e.isTrusted) return
      // A click with no detail is a key's or a screen reader's. What stands under the finger may be another button by now.
      if (e.detail > 0 && done) e.stopImmediatePropagation()
      else moment = e.timeStamp
    }, first)

    const presses = (e: KeyboardEvent): HTMLButtonElement | null => {
      if (e.key !== " " && e.key !== "Enter") return null
      const free = document.activeElement === null || document.activeElement === document.body
      return free ? document.querySelector<HTMLButtonElement>(".presses button") : now(document.activeElement)
    }
    addEventListener("keydown", e => {
      const button = presses(e)
      if (button === null) return
      e.preventDefault()
      if (!e.repeat) act(button, e)
    }, first)
    // The space bar clicks when it comes up.
    addEventListener("keyup", e => {
      if (presses(e) !== null) e.preventDefault()
    }, first)
    return { moment: () => moment }
  }
}
export default presses
