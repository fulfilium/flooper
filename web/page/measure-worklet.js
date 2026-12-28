// Added to the audio thread before `worklet.js`, for `measure.html`: the page's own processor, which also takes presses that
// it dates itself, and says how long the block took that took them. The clock of an audio thread counts whole milliseconds.

const register = registerProcessor
// The place of each press in `Press::ALL`.
const NUMBER = { Record: 0, Overdub: 2, Play: 3 }

globalThis.registerProcessor = (name, Processor) =>
  register(
    name,
    class extends Processor {
      constructor(options) {
        super(options)
        const taken = this.port.onmessage
        this.port.onmessage = message => {
          const { data } = message
          if (data.late !== undefined) {
            for (const [press, late] of data.late) {
              if (!this.looper.press_late(NUMBER[press], BigInt(late))) throw new Error("a press was not taken")
            }
            this.timed = true
          } else if (data.ask !== undefined) {
            this.port.postMessage({ most: Number(this.looper.latest()), limit: Number(this.looper.limit()) })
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
