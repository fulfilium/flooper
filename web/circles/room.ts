// How the circles share the room of their box: as large as it lets them be, all of one size. Where a circle stands is a number of
// pixels, which the program cannot write, so this writes it on each circle; the style sheet moves them there.

export namespace room {
  // No circle is smaller than a finger. Where that leaves no room for all, the box scrolls.
  const LEAST = 56
  const LARGEST = 440

  type Places = { readonly across: number; readonly size: number }

  const places = (circles: number, wide: number, high: number): Places =>
    Array.from({ length: circles }, (_, n) => n + 1)
      .map(across => ({ across, size: Math.floor(Math.min(LARGEST, wide / across, high / Math.ceil(circles / across))) }))
      .reduce((best, other) => (other.size > best.size ? other : best))

  /** Shares the room of `box` between the circles in it, now and whenever one comes or goes or the room changes. `tell` is given how many stand beside each other. */
  export const share = (box: HTMLElement, tell: (across: number) => void): (() => void) => {
    let told = 0
    const place = (): void => {
      const circles = [...box.children] as HTMLElement[]
      const { clientWidth: wide, clientHeight: high } = box
      const best = places(circles.length, wide, high)
      const { across, size } = best.size < LEAST ? { across: Math.max(1, Math.floor(wide / LEAST)), size: LEAST } : best
      const down = Math.ceil(circles.length / across)
      const top = Math.max(0, (high - down * size) / 2)
      // Where all are new the page shows other things, and they are there at once.
      const other = circles.every(circle => circle.style.width === "")
      circles.forEach((circle, n) => {
        const row = Math.floor(n / across)
        const beside = row === down - 1 ? circles.length - row * across : across
        // Those that stand there from the first are seen at once; one that comes later waits for the others to make room.
        if (!other && circle.style.width === "") circle.dataset["comes"] = ""
        circle.style.width = circle.style.height = `${size}px`
        circle.style.left = `${(wide - beside * size) / 2 + (n % across) * size}px`
        circle.style.top = `${top + row * size}px`
      })
      if (across !== told) tell((told = across))
    }
    const size = new ResizeObserver(place)
    size.observe(box)
    const kept = new MutationObserver(place)
    kept.observe(box, { childList: true })
    return () => {
      size.disconnect()
      kept.disconnect()
    }
  }
}

export default room
