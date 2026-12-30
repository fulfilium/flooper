// Pictures of few pixels, each an image that the page stretches to its place. `canvas.parts` of the framework draws rectangles, and such
// a picture is more than a thousand of them at each frame.

import type host from "../prosopon/host"

export namespace pixels {
  /** Gives the picture that a part's props name. */
  export type Source = {
    /** How many marks it has. It is drawn again when it has more. */
    readonly marks: (props: string, wide: number) => number
    /** It, as `ImageData` takes it. Only the ink of its pixels counts, and they get the colour of the text round them. */
    readonly pixels: (props: string, wide: number) => Uint8Array
    /** How many of its pixels are beside each other. */
    readonly across: (wide: number) => number
  }

  type Shown = { props: string; frame: number }

  /** `source` gives null while there is no picture yet. */
  export const parts = (source: () => Source | null): host.Parts => {
    const held = new Map<Node, Shown>()
    return {
      draw: (_kind, _key, props) => {
        const box = document.createElement("canvas")
        box.setAttribute("aria-hidden", "true")
        box.style.cssText = "display:block;width:100%;height:100%;contain:size;image-rendering:pixelated"
        const pen = box.getContext("2d")!
        const style = getComputedStyle(box)
        const shown: Shown = { props, frame: 0 }
        let drawn = ""
        const frame = (): void => {
          shown.frame = requestAnimationFrame(frame)
          const from = source()
          const wide = box.clientWidth
          if (from === null || wide === 0 || box.clientHeight === 0) return
          const now = [shown.props, wide, style.color, from.marks(shown.props, wide)].join()
          if (now === drawn) return
          drawn = now
          const image = new ImageData(new Uint8ClampedArray(from.pixels(shown.props, wide)), from.across(wide))
          // This also clears it.
          Object.assign(box, { width: image.width, height: image.height })
          pen.putImageData(image, 0, 0)
          pen.globalCompositeOperation = "source-in"
          pen.fillStyle = style.color
          pen.fillRect(0, 0, image.width, image.height)
        }
        shown.frame = requestAnimationFrame(frame)
        held.set(box, shown)
        return box
      },
      refresh: (node, _kind, _key, props) => {
        held.get(node)!.props = props
        return true
      },
      gone: node => {
        cancelAnimationFrame(held.get(node)!.frame)
        held.delete(node)
      },
    }
  }
}
export default pixels
