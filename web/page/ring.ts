// The picture of the ring, at each frame: the bars of the loop, the outer bars of the last layer, and the hand.

export namespace ring {
  /** What a frame shows. */
  export type Shown = { readonly bars: Float32Array; readonly hand: number | undefined }

  // The picture is 400 wide in its own measure, and the disc has a radius of 124.
  const WIDE = 400
  const [INNER, HAND] = [136, 190]

  // A sound half as loud is a bar much more than half as high, as it is to the ear.
  const high = (level: number): number => Math.sqrt(Math.min(1, level))

  const spoke = (pen: CanvasRenderingContext2D, turn: number, from: number, to: number): void => {
    const [x, y] = [Math.sin(turn * 2 * Math.PI), -Math.cos(turn * 2 * Math.PI)]
    pen.moveTo(from * x, from * y)
    pen.lineTo(to * x, to * y)
  }

  const stroke = (pen: CanvasRenderingContext2D, colour: string, width: number, path: () => void): void => {
    pen.beginPath()
    path()
    pen.strokeStyle = colour
    pen.lineWidth = width
    pen.stroke()
  }

  const draw = (pen: CanvasRenderingContext2D, { bars, hand }: Shown): void => {
    const style = getComputedStyle(pen.canvas)
    const colour = (name: string): string => style.getPropertyValue(name)
    const [under, last] = [bars.subarray(0, bars.length / 2), bars.subarray(bars.length / 2)]
    const end = (level: number): number => INNER + 4 + 30 * high(level)
    const at = (n: number): number => (n + 0.5) / under.length
    pen.lineCap = "butt"
    stroke(pen, colour("--bar"), 2.6, () => under.forEach((level, n) => spoke(pen, at(n), INNER, end(level))))
    stroke(pen, colour("--layer"), 2.6, () =>
      last.forEach((level, n) => {
        const from = end(under[n] ?? 0) + 3
        if (level > 0) spoke(pen, at(n), from, from + 2 + 20 * high(level))
      }),
    )
    if (hand === undefined) return
    pen.lineCap = "round"
    // A gap around the hand, so that it is seen among the bars.
    stroke(pen, colour("--surface"), 12, () => spoke(pen, hand, INNER - 8, HAND))
    stroke(pen, colour("--ink"), 5, () => spoke(pen, hand, INNER - 8, HAND))
    pen.beginPath()
    pen.arc(HAND * Math.sin(hand * 2 * Math.PI), -HAND * Math.cos(hand * 2 * Math.PI), 8, 0, 2 * Math.PI)
    pen.fillStyle = colour("--ink")
    pen.fill()
  }

  /** Draws what `shown` answers into the page's part of the class `ring`, at every frame from now on. */
  export const run = (shown: () => Shown | null): void => {
    const canvas = document.createElement("canvas")
    const pen = canvas.getContext("2d")
    if (pen === null) return
    const frame = (): void => {
      requestAnimationFrame(frame)
      const place = document.querySelector(".ring")
      if (place !== null && canvas.parentNode !== place) place.append(canvas)
      const wide = Math.round(canvas.clientWidth * devicePixelRatio)
      if (canvas.width !== wide) canvas.width = canvas.height = wide
      pen.setTransform(1, 0, 0, 1, 0, 0)
      pen.clearRect(0, 0, wide, wide)
      const now = shown()
      if (now === null) return
      pen.setTransform(wide / WIDE, 0, 0, wide / WIDE, wide / 2, wide / 2)
      draw(pen, now)
    }
    frame()
  }
}
export default ring
