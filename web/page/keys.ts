// The keys Space and Enter press the disc wherever the focus is not on a button, as a pedal that is a keyboard needs it. The
// framework hears a key on the button that has the focus, and a click that no finger made as a press at the click's moment.

export namespace keys {
  export const listen = (): void => {
    // A button that was clicked takes no focus, or Space would press it again. By the Tab key it takes it.
    addEventListener("mousedown", e => void (e.target instanceof Element && e.target.closest("button") !== null && e.preventDefault()))
    addEventListener("keydown", e => {
      const free = document.activeElement === null || document.activeElement === document.body
      if (!free || (e.key !== " " && e.key !== "Enter")) return
      e.preventDefault()
      if (e.repeat) return
      const click = new MouseEvent("click", { bubbles: true, cancelable: true })
      Object.defineProperty(click, "timeStamp", { value: e.timeStamp })
      document.querySelector(".disc button")?.dispatchEvent(click)
    })
  }
}
export default keys
