// The browser's audio thread: it gives each block of the microphone to the module of `crates/flooper-worklet` and plays
// what that answers. A message from the page is an order, or empty when the page asks for a reading, or the number of a piece of
// the tapes, or `{ told }`: what the keyboards say, one after another. The first one to the page is the browser's sample at which this clock began. Each later one is a reading, with
// the number of orders taken so far, or a piece, with the number of recordings begun so far.

registerProcessor(
  "looper",
  class extends AudioWorkletProcessor {
    constructor({ processorOptions: { module, kept } }) {
      super()
      const looper = new WebAssembly.Instance(module, {}).exports
      this.looper = looper
      if (!looper.open(sampleRate)) throw new Error(`no sound card has ${sampleRate} samples a second`)
      // The memory grows with the looper’s tape; a view of the memory before that is of none.
      const [samples, message] = [looper.samples(), looper.message()]
      this.samples = new Float32Array(looper.memory.buffer, samples, 128)
      this.message = new Uint8Array(looper.memory.buffer, message, looper.reading_length())
      const piece = n => new Uint8Array(looper.memory.buffer, looper.piece(n), looper.piece_length())
      this.taken = true
      // What the keyboards said and there was no room for, first to last: a release that is lost is a note that never ends.
      this.told = []
      if (kept !== undefined) {
        kept.places.forEach((place, n) => piece(place).set(kept.samples.subarray(n * looper.piece_length(), (n + 1) * looper.piece_length())))
        this.message.set(kept.looped)
        this.taken = looper.reopen() !== 0
      }
      // The browser's sample at which the next block should begin.
      this.next = undefined
      this.asked = false
      this.popped = 0
      this.port.onmessage = ({ data }) => {
        if (typeof data === "number") {
          const samples = looper.whole() ? piece(data).slice() : null
          this.port.postMessage({ begun: looper.begun() >>> 0, samples }, samples === null ? [] : [samples.buffer])
          return
        }
        if ("told" in data) {
          for (let at = 0; at < data.told.length; at += looper.told_length()) this.told.push(data.told.subarray(at, at + looper.told_length()))
          return
        }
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
      if (this.next === undefined) {
        this.next = currentFrame
        this.port.postMessage(currentFrame)
      }
      // Chromium may leave out some blocks after the first, and its clock goes on. It may also say the last block's sample
      // again, and be right at the next one.
      for (; this.next < currentFrame; this.next += 128) this.looper.miss()
      this.next += 128
      // After the blocks that nobody hears, so that nobody misses how a note begins.
      while (this.told.length > 0 && this.looper.room() !== 0) {
        this.message.set(this.told.shift())
        this.taken &&= this.looper.hear() !== 0
      }
      if (!this.taken) throw new Error("a message was not one that fits here, or one too many")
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
