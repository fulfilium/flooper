// The browser's audio thread: it plays what the module of `crates/circles-worklet` makes. A message from the page is a press. The
// one message to the page is the browser's sample at which this clock began.

registerProcessor(
  "circles",
  class extends AudioWorkletProcessor {
    constructor({ processorOptions: { module, start } }) {
      super()
      const began = currentFrame
      const circles = new WebAssembly.Instance(module, {}).exports
      if (!circles.open(start)) throw new Error(`there is no start ${start}`)
      const now = () => BigInt(currentFrame - began)
      this.now = now
      this.circles = circles
      this.taken = true
      this.port.onmessage = ({ data }) => {
        new Uint8Array(circles.memory.buffer, circles.message(), circles.message_length()).set(data)
        this.taken &&= circles.arrive(now()) !== 0
      }
      this.port.postMessage(began)
    }

    // What is thrown here ends the sound, and the page is told.
    process(_, [[out]]) {
      if (!this.taken) throw new Error("a message was not a press")
      this.circles.block(this.now())
      // The memory can have grown, and a view of it from before is of none.
      out.set(new Float32Array(this.circles.memory.buffer, this.circles.samples(), 128))
      return true
    }
  },
)
