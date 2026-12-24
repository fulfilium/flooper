// The browser's audio thread: it gives each block of the microphone to the module of `crates/flooper-worklet` and plays
// what that answers. A message from the page is an order, or empty when the page asks for a reading. The first one to the page
// is the browser's sample at which this clock began, and each later one is a reading, with the number of orders taken so far.

registerProcessor(
  "looper",
  class extends AudioWorkletProcessor {
    constructor({ processorOptions: { module } }) {
      super()
      const looper = new WebAssembly.Instance(module, {}).exports
      this.looper = looper
      // The first call makes the looper, and the memory grows with its tape; a view of the memory before that is of none.
      const [samples, message] = [looper.samples(), looper.message()]
      this.samples = new Float32Array(looper.memory.buffer, samples, 128)
      this.message = new Uint8Array(looper.memory.buffer, message, looper.reading_length())
      this.taken = true
      // The browser's sample at which the next block should begin.
      this.next = undefined
      this.asked = false
      this.popped = 0
      this.port.onmessage = ({ data }) => {
        if (data.length === 0) {
          this.asked = true
          return
        }
        this.message.set(data)
        this.taken &&= looper.arrive() !== 0
      }
    }

    // What is thrown here ends the sound, and the page is told.
    process([[microphone]], [[out]]) {
      if (!this.taken) throw new Error("a message was no order, or one too many")
      if (this.next === undefined) {
        this.next = currentFrame
        this.port.postMessage(currentFrame)
      }
      // Chromium may leave out some blocks after the first, and its clock goes on. It may also say the last block's sample
      // again, and be right at the next one.
      for (; this.next < currentFrame; this.next += 128) this.looper.miss()
      this.next += 128
      if (microphone === undefined) this.samples.fill(0)
      else this.samples.set(microphone)
      const popped = this.looper.block()
      out.set(this.samples)
      if (popped !== this.popped || this.asked) {
        this.popped = popped
        this.looper.reading()
        this.port.postMessage({ popped, asked: this.asked, reading: this.message.slice() })
        this.asked = false
      }
      return true
    }
  },
)
