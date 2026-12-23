// A minute of play on the built page, and what the page measured. `scripts/scene.sh minute` prints it; CI does not run it.

import { serveSite, suite } from "../harness/harness"

const site = process.env["FLOOPER_SITE"]
if (site === undefined) throw new Error("FLOOPER_SITE names no built page: run scripts/scene.sh")
const address = await serveSite(site)
const { page, scene } = await suite("minute")

const press = (words: string): Promise<void> => page.clickText("button", words)
const says = (words: string): Promise<void> => page.waitFor(`document.body.innerText.includes(${JSON.stringify(words)})`)
const pass = (ms: number): Promise<void> => page.evaluate(`new Promise(passed => setTimeout(passed, ${ms}))`)

scene("a minute of play", async () => {
  await page.navigate(address)
  await press("Record")
  await says("Recording")
  await page.evaluate(`void (window.frames = [], requestAnimationFrame(function next(now) { frames.push(now); requestAnimationFrame(next) }))`)
  await pass(4_000)
  await press("Play it")
  const lates: string[] = []
  await press("More")
  for (let n = 0; n < 14; n++) {
    await says("Playing")
    await press("Add to it")
    await says("Adding")
    await pass(2_000)
    await press("Stop adding")
    await pass(2_000)
    lates.push(await page.evaluate<string>(`/its sound: ([0-9.]+)/.exec(document.body.innerText)[1]`))
  }
  console.log(await page.evaluate<string>("document.body.innerText"))
  console.log(`from a press to its sound, in seconds: ${lates.sort().join(" ")}`)
  const between = `frames.slice(1).map((now, n) => now - frames[n]).sort((a, b) => a - b)`
  console.log(await page.evaluate<string>(`(all => \`between two frames, in ms: \${all[all.length >> 1].toFixed(1)} in the middle, \${all.at(-1).toFixed(1)} at most, of \${all.length}\`)(${between})`))
})
