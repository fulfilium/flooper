// The longest block of the page's audio thread when presses arrive late: one that is as late as the limit, and ten that begin
// and end layers 4,800 samples apart, which is the shortest layer. Each is tried many times, for the clock of the audio
// thread counts whole milliseconds: the longest is right to a millisecond, and the mean is much finer.

const TRIES = 20
const APART = 4800
const out = document.querySelector("pre")
const say = words => (out.textContent += `${words}\n`)
const pass = seconds => new Promise(passed => setTimeout(passed, seconds * 1000))

const measure = async () => {
  const context = new AudioContext({ latencyHint: "interactive" })
  const file = name => new URL(`./${name}`, import.meta.url)
  const [module] = await Promise.all([
    WebAssembly.compileStreaming(fetch(file("worklet.wasm"))),
    context.audioWorklet.addModule(file("measure-worklet.js")).then(() => context.audioWorklet.addModule(file("worklet.js"))),
    context.resume(),
  ])
  const looper = new AudioWorkletNode(context, "looper", { processorOptions: { module }, channelCount: 1, channelCountMode: "explicit", outputChannelCount: [1] })
  looper.connect(context.destination)
  let reading = null
  const waiting = {}
  const told = name => new Promise(got => (waiting[name] = got))
  looper.port.onmessage = ({ data }) => {
    if (data.reading !== undefined) reading = new DataView(data.reading.buffer)
    for (const name of Object.keys(data)) waiting[name]?.(data[name])
  }
  looper.onprocessorerror = () => say("The audio thread broke.")
  const press = (...late) => looper.port.postMessage({ late })
  // The lateness of the last decision, the greatest, and the limit, as `crossing.rs` lays them in a reading.
  const lateness = () => [16, 24, 32].map(at => Number(reading.getBigUint64(at, true)))
  const rate = context.sampleRate
  const lasts = (128 / rate) * 1000

  const spun = told("spun")
  looper.port.postMessage({ spin: 5e7 })
  say(`A fixed loop takes ${await spun} ms on the audio thread.`)
  say(`A block of 128 samples at ${rate} a second lasts ${lasts.toFixed(2)} ms.`)

  // A loop of six seconds.
  press(["Record", 0])
  await pass(6)
  press(["Play", 0])
  await pass(0.5)
  const limit = lateness()[2]

  const block = async presses => {
    // What is pressed late stands after the decision before it, so that one is older than the limit.
    await pass(limit / rate + 0.2)
    const took = told("took")
    press(...presses)
    return took
  }
  const tried = async (words, presses, after) => {
    const took = []
    for (let n = 0; n < TRIES; n++) {
      took.push(await block(presses))
      await pass(0.2)
      after()
    }
    const mean = took.reduce((a, b) => a + b) / took.length
    const longest = Math.max(...took)
    say(`${words}: longest ${longest} ms, mean ${mean.toFixed(2)} ms, of ${TRIES}. A block lasts ${lasts.toFixed(2)} ms.`)
  }

  await tried("One press that is as late as the limit", [["Overdub", limit]], () => press(["Play", 0]))
  const ten = Array.from({ length: 10 }, (_, n) => [n % 2 === 0 ? "Overdub" : "Play", limit - n * APART])
  await tried("Ten presses that begin and end layers", ten, () => {})
  const [, most] = lateness()
  say(`The latest press was ${most} samples late, and the limit is ${limit}.`)
  await context.close()
}

document.querySelector("button").addEventListener("click", async () => {
  out.textContent = ""
  await measure()
  say("Done.")
})
