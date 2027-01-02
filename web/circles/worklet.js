// The browser's audio thread: it plays what the module of `crates/circles-worklet` makes, and gives it what comes from the
// microphone. Its first message to the page is the browser's sample at which this clock began, and the others are how loud what was
// played is.

// How many blocks the page waits for how loud they were.
const TOLD = 8

registerProcessor(
  "circles",
  class extends AudioWorkletProcessor {
    constructor({ processorOptions: { module, start } }) {
      super()
      const circles = new WebAssembly.Instance(module, {}).exports
      if (!circles.open(start)) throw new Error(`there is no start ${start}`)
      this.circles = circles
      this.began = currentFrame
      // What the hands did that the module had no room for yet, and what came that it could not read.
      this.told = []
      this.fault = null
      this.share = 0
      this.blocks = 0
      this.port.onmessage = ({ data }) => this.take(data)
      this.port.postMessage(this.began)
    }

    // The memory can have grown, and a view of it from before is of none.
    write(bytes) {
      new Uint8Array(this.circles.memory.buffer, this.circles.message(), bytes.length).set(bytes)
    }

    now() {
      return BigInt(currentFrame - this.began)
    }

    take({ pressed, told, late }) {
      const { circles } = this
      if (pressed !== undefined) {
        this.write(pressed)
        if (!circles.arrive(this.now())) this.fault = "a message was not a press"
      } else if (told !== undefined) {
        const long = circles.told_length()
        for (let from = 0; from < told.length; from += long) this.told.push(told.subarray(from, from + long))
      } else if (late === null) circles.strings()
      else circles.microphone(BigInt(late))
    }

    hear() {
      const { circles } = this
      while (this.told.length > 0 && circles.room()) {
        this.write(this.told.shift())
        if (!circles.hear()) this.fault = "a message was not of the hands"
      }
    }

    // What is thrown here ends the sound, and the page is told.
    process([[microphone]], [[out]]) {
      const { circles } = this
      this.hear()
      if (this.fault !== null) throw new Error(this.fault)
      // What was made last still stands there.
      const heard = new Float32Array(circles.memory.buffer, circles.samples(), 128)
      if (microphone === undefined) heard.fill(0)
      else heard.set(microphone)
      circles.block(this.now())
      out.set(new Float32Array(circles.memory.buffer, circles.samples(), 128))
      this.blocks += 1
      if (this.blocks % TOLD === 0) this.tell()
      return true
    }

    tell() {
      const levels = []
      for (let level = this.circles.level(this.now()); level >= 0; level = this.circles.level(this.now())) levels.push(level)
      if (levels.length === 0) return
      this.port.postMessage({ first: this.share, levels: Float32Array.from(levels) })
      this.share += levels.length
    }
  },
)
