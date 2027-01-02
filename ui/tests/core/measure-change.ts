/**
 * How long a change takes from the press until its lines can be read, and how smooth it is to go
 * through. LINES chooses how many, with commas between them, and TIMES how often.
 */
import { chromium } from '@playwright/test'
import { Bench } from './bench.ts'
import { change, fill, large } from './changing.ts'
import { ended, openTalk, strip, write } from './talking.ts'

const sizes = (process.env.LINES ?? '100,10000').split(',').map(Number)
const times = Number(process.env.TIMES ?? 5)
const middle = (all: number[]) =>
  [...all].sort((a, b) => a - b)[Math.floor(all.length / 2)] as number
const shown = (all: number[]) =>
  `${Math.round(middle(all))} ms (${Math.round(Math.min(...all))} to ${Math.round(Math.max(...all))})`

const browser = await chromium.launch({ channel: 'chromium' })
console.log(`Chromium ${browser.version()}`)
for (const lines of sizes) {
  for (const each of lines > 1_000 ? [1_000, lines] : [lines]) {
    const found: Record<string, number[]> = {}
    const note = (name: string, value: number) => {
      found[name] ??= []
      found[name].push(value)
    }
    const bench = await Bench.create({ talk: [[large(lines, each), { say: 'Done.' }]] })
    try {
      fill(bench)
      await bench.serve()
      const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
      // In each frame: when somebody pressed, and when the first line was painted.
      await page.addInitScript(() => {
        const now = () => performance.timeOrigin + performance.now()
        const times = window as unknown as { pressed?: number; painted?: number }
        addEventListener(
          'click',
          () => {
            times.pressed = now()
          },
          true,
        )
        new MutationObserver((_, observer) => {
          if (!document.querySelector('.row')) return
          observer.disconnect()
          requestAnimationFrame(() => requestAnimationFrame(() => (times.painted = now())))
        }).observe(document, { childList: true, subtree: true })
      })
      await openTalk(page, bench)
      await write(page, 'Write the rates')
      await ended(bench, 1)
      const press = strip(page).getByRole('button', { name: /files? changed$/ })
      await press.waitFor()
      for (let time = 0; time < times; time++) {
        await press.click()
        await change(page).locator('.row').first().waitFor()
        await page.waitForTimeout(500)
        const pressed = await page.evaluate(() => (window as never as { pressed: number }).pressed)
        const main = change(page).getByRole('main')
        const painted = await main.evaluate(() => (window as never as { painted: number }).painted)
        note('from the press to the first lines', painted - pressed)
        note('rows on the page', await change(page).locator('.row').count())
        // Through all of it, one window after the other in each frame, and the longest frame.
        const longest = await main.evaluate(async (main) => {
          const frame = () => new Promise<number>((done) => requestAnimationFrame(done))
          let longest = 0
          let last = await frame()
          for (let step = 0; step < 120; step++) {
            main.scrollTop += main.clientHeight
            const now = await frame()
            longest = Math.max(longest, now - last)
            last = now
          }
          return longest
        })
        note('the longest frame while going through it', longest)
        const took = (name: string) =>
          change(page)
            .getByRole('button', { name, exact: true })
            .evaluate(async (button: HTMLElement) => {
              const begin = performance.now()
              button.click()
              await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
              return performance.now() - begin
            })
        note('one column to two', await took('Two columns'))
        note('two columns to one', await took('Two columns'))
        note('without white space', await took('Leave out white space'))
        await took('Leave out white space')
        await change(page).getByRole('main').press('Control+f')
        const find = change(page).getByRole('searchbox')
        note(
          'finding a word that is in each line',
          await find.evaluate(async (input: HTMLInputElement) => {
            const begin = performance.now()
            input.value = 'percent'
            input.dispatchEvent(new Event('input'))
            await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
            return performance.now() - begin
          }),
        )
        await find.press('Escape')
        await page
          .getByRole('region', { name: 'Change' })
          .getByRole('button', { name: 'Close' })
          .click()
      }
    } finally {
      await bench.close()
    }
    console.log(`\n${lines} lines, ${each} in each file, ${times} times`)
    for (const [name, all] of Object.entries(found))
      console.log(name.startsWith('rows') ? `${name}: ${middle(all)}` : `${name}: ${shown(all)}`)
  }
}
await browser.close()
