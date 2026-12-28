// Added to the audio thread before `worklet.js`, for `measure.html`: the page's own processor, which also takes presses that
// it dates itself, and says how long the block took that took them. The clock of an audio thread counts whole milliseconds.

const register = registerProcessor
const NUMBER = { Record: 0, Overdub: 2, Play: 3 }

globalThis.registerProcessor = (name, Processor) =>
  register(
    name,
    class extends Processor {
      constructor(options) {
        super(options)
        const began = currentFrame
        const taken = this.port.onmessage
        this.port.onmessage = message => {
          const { data } = message
          if (data.late !== undefined) {
            // Each press so many samples before the next block, on a microphone that is on time: `((u64, u8), u32)` of
            // `crossing.rs`.
            for (const [press, late] of data.late) {
              const order = new DataView(new ArrayBuffer(13))
              order.setBigUint64(0, BigInt(currentFrame - began - late), true)
              order.setUint8(8, NUMBER[press])
              taken({ data: new Uint8Array(order.buffer) })
            }
            this.timed = true
          } else if (data.spin !== undefined) {
            const from = Date.now()
            let sum = 0
            for (let n = 0; n < data.spin; n++) sum += n % 7
            this.port.postMessage({ spun: Date.now() - from, sum })
          } else taken(message)
        }
      }

      process(...block) {
        const from = Date.now()
        const goes = super.process(...block)
        if (this.timed) this.port.postMessage({ took: Date.now() - from })
        this.timed = false
        return goes
      }
    },
  )
