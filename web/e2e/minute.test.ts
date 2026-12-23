// A minute of play on the built page, and what the page measured. `scripts/scene.sh minute` prints it; CI does not run it.

import { serveSite, suite } from "../harness/harness"

const site = process.env["FLOOPER_SITE"]
if (site === undefined) throw new Error("FLOOPER_SITE names no built page: run scripts/scene.sh")
const address = await serveSite(site)
const { page, scene } = await suite("minute")

const says = (words: string): Promise<void> => page.waitFor(`document.body.innerText.includes(${JSON.stringify(words)})`)
const pass = (ms: number): Promise<void> => page.evaluate(`new Promise(passed => setTimeout(passed, ${ms}))`)
// A button of this part of the page, wherever its words are now.
const press = async (part: ".disc" | ".place.now"): Promise<void> => {
  const at = await page.evaluate<readonly [number, number]>(`(({ x, y, width, height }) => [x + width / 2, y + height / 2])(document.querySelector("${part} button").getBoundingClientRect())`)
  await page.pointer("Down", at, "Mouse")
  await page.pointer("Up", at, "Mouse")
}

scene("a minute of play", async () => {
  await page.navigate(address)
  await press(".disc")
  await says("Recording")
  await page.evaluate(`void (window.frames = [], requestAnimationFrame(function next(now) { frames.push(now); requestAnimationFrame(next) }))`)
  await pass(4_000)
  await press(".disc")
  const lates: string[] = []
  for (let n = 0; n < 11; n++) {
    await says("Playing")
    await pass(2_000)
    await press(".disc")
    await says("Adding")
    await pass(2_000)
    await press(".disc")
    await says("Playing")
    await pass(1_000)
    await press(".place.now")
    await says("Stopped")
    await pass(100)
    if (n === 0) await page.clickText("button", "Do layers sound late?")
    await says("its sound")
    lates.push(await page.evaluate<string>(`/its sound: ([0-9.]+)/.exec(document.body.innerText)[1]`))
    if (n < 10) await press(".disc")
  }
  console.log(await page.evaluate<string>("document.body.innerText"))
  console.log(`from a press to its sound, in seconds: ${lates.sort().join(" ")}`)
  const between = `frames.slice(1).map((now, n) => now - frames[n]).sort((a, b) => a - b)`
  console.log(await page.evaluate<string>(`(all => \`between two frames, in ms: \${all[all.length >> 1].toFixed(1)} in the middle, \${all.at(-1).toFixed(1)} at most, of \${all.length}\`)(${between})`))
})
