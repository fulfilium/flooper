// What `measure.html` measures in this browser, plain and with the processor slowed down, where the browser slows it.
// `scripts/scene.sh late` prints it; CI does not run it.

import { built } from "./built"

const { address, page, scene } = await built("late")

scene("the longest block when presses arrive late", async () => {
  await page.navigate(`${address}measure.html`)
  await page.waitFor(`document.querySelector("button") !== null`)
  for (const rate of [1, 4, 6]) {
    await page.throttle(rate)
    const main = await page.evaluate<number>(`(() => { const from = performance.now(); let sum = 0; for (let n = 0; n < 5e7; n++) sum += n % 7; return performance.now() - from })()`, 120_000)
    await page.click("button")
    await page.waitFor(`document.querySelector("pre").textContent.includes("Done.")`, { timeout: 300_000 })
    console.log(`slowed ${rate} times: the same loop takes ${main.toFixed(0)} ms on the page's own thread.`)
    console.log(await page.evaluate<string>(`document.querySelector("pre").textContent`))
  }
})
