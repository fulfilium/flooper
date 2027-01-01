// What goes into the looper of a page and what comes out of it, sample by sample, for the scenes that judge a sound by its samples.

// Beside the looper, on the same clock: what goes into it and what comes out, block by block.
const TAP = `registerProcessor("tap", class extends AudioWorkletProcessor {
  process([[microphone], [out]]) {
    const block = x => x === undefined ? new Float32Array(128) : x.slice()
    if (this.next === undefined) this.port.postMessage(this.next = currentFrame)
    // A block that the browser left out.
    for (; this.next < currentFrame; this.next += 128) this.port.postMessage([block(), block()])
    this.next += 128
    this.port.postMessage([block(microphone), block(out)])
    return true
  }
})`

/** What a page runs before its own script. */
export const TAPS = `
  const added = AudioWorklet.prototype.addModule
  AudioWorklet.prototype.addModule = async function (url) {
    await added.call(this, URL.createObjectURL(new Blob([${JSON.stringify(TAP)}], { type: "text/javascript" })))
    return added.call(this, url)
  }
  // The sample that is heard at a time of the page, as the browser's clock counts them. The browser's timestamp is of a
  // moment that has passed, so the time since is added.
  window.heardAt = at => {
    const { contextTime, performanceTime } = sounding.getOutputTimestamp()
    return (contextTime + (at - performanceTime) / 1000) * sounding.sampleRate
  }
  // When the finger comes down or a key goes down.
  const down = e => {
    if (window.sounding === undefined || e.repeat) return
    window.pressed = heardAt(e.timeStamp)
  }
  addEventListener("pointerdown", down, true)
  addEventListener("keydown", down, true)
  const Clock = AudioContext
  window.AudioContext = class extends Clock {
    constructor(...options) {
      super(...options)
      window.sounding = this
      this.addEventListener("statechange", e => window.unsaid && e.stopImmediatePropagation())
    }
  }
  const connect = AudioNode.prototype.connect
  const beside = context => {
    if (window.tap?.context === context) return window.tap
    window.tapped = []
    window.tap = new AudioWorkletNode(context, "tap", { numberOfInputs: 2, numberOfOutputs: 0, channelCount: 1, channelCountMode: "explicit" })
    window.tap.port.onmessage = first => {
      window.tapBegan = first.data
      window.tap.port.onmessage = e => window.tapped.push(e.data)
    }
    return window.tap
  }
  AudioNode.prototype.connect = function (to, ...rest) {
    if (this instanceof MediaStreamAudioSourceNode && to instanceof AudioWorkletNode) {
      window.track = this.mediaStream.getAudioTracks()[0]
      connect.call(this, beside(this.context), 0, 0)
    }
    if (to instanceof AudioDestinationNode) {
      connect.call(this, beside(this.context), 0, 1)
      if (window.air !== undefined) connect.call(this, window.air)
    }
    return connect.call(this, to, ...rest)
  }`

/** What was tapped until now, in the script of a page. */
export const TAPPED = `
  const join = side => { const all = new Float32Array(128 * tapped.length); tapped.forEach((pair, n) => all.set(pair[side], 128 * n)); return all }
  // The tape keeps the microphone in steps of 24 bits.
  const [microphone, out] = [join(0).map(x => Math.trunc(x * 2 ** 23) / 2 ** 23), join(1)]
  const RAMP = 256`
