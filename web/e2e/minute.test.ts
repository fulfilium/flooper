// A minute of play on the built page, and what the page measured. `scripts/scene.sh minute` prints it; CI does not run it.

import { built } from "./built"

const { address, page, scene } = await built("minute")

const says = (words: string): Promise<void> => page.waitFor(`document.body.innerText.includes(${JSON.stringify(words)})`)
const pass = (ms: number): Promise<void> => page.evaluate(`new Promise(passed => setTimeout(passed, ${ms}))`)
scene("a minute of play", async () => {
  await page.navigate(address)
  await page.click(".press button")
  await says("Recording")
  await page.evaluate(`void (window.frames = [], requestAnimationFrame(function next(now) { frames.push(now); requestAnimationFrame(next) }))`)
  await pass(4_000)
  await page.click(".press button")
  const lates: string[] = []
  for (let n = 0; n < 11; n++) {
    await says("Playing")
    await pass(2_000)
    await page.click(".press button")
    await says("Adding")
    await pass(2_000)
    await page.click(".press button")
    await says("Playing")
    await pass(1_000)
    await page.click(".place + .place button")
    await says("Stopped")
    await pass(100)
    if (n === 0) await page.clickText("button", "Do layers sound late?")
    await says("its sound")
    lates.push(await page.evaluate<string>(`/its sound: ([0-9.]+)/.exec(document.body.innerText)[1]`))
    if (n < 10) await page.click(".press button")
  }
  console.log(await page.evaluate<string>("document.body.innerText"))
  console.log(`from a press to its sound, in seconds: ${lates.sort().join(" ")}`)
  const between = `frames.slice(1).map((now, n) => now - frames[n]).sort((a, b) => a - b)`
  console.log(await page.evaluate<string>(`(all => \`between two frames, in ms: \${all[all.length >> 1].toFixed(1)} in the middle, \${all.at(-1).toFixed(1)} at most, of \${all.length}\`)(${between})`))
})
