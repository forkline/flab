/**
 * Pictures of Setup, of Settings and of its forms, and how much there is to read on each: `pnpm
 * --dir ui build:tests`, and then `node tests/core/setup-screenshots.ts [part of a name]`.
 */
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Page } from '@playwright/test'
import { type State, states } from './setup-states.ts'

const folder = process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots/setup')
mkdirSync(folder, { recursive: true })
const [wanted = ''] = process.argv.slice(2)
const sizes = (process.env.SIZES ?? '390,1360,1920').split(',').map(Number)
const themes = (process.env.THEMES ?? 'paper,night').split(',')

/** What a person can read without pressing anything, and how far they would scroll. */
const measure = (page: Page) =>
  page.evaluate(() => {
    const shown = document.querySelector('dialog[open]') ?? document.querySelector('main')
    const parts = [...document.querySelectorAll('main > .workspace')].filter((one) =>
      one.checkVisibility(),
    )
    const text = (shown?.tagName === 'DIALOG' ? [shown] : parts)
      // biome-ignore lint/performance/useDomNodeTextContent: only what can be seen counts
      .map((one) => (one as HTMLElement).innerText)
      .join(' ')
    const main = document.querySelector('main')
    return {
      words: text.split(/\s+/).filter((word) => /[\p{L}\p{N}]/u.test(word)).length,
      height: main?.scrollHeight ?? 0,
    }
  })

const browser = await chromium.launch({ channel: 'chromium' })
const counted: Record<string, { words: number; height: number }> = {}
const groups = Map.groupBy(
  states.filter(({ name }) => name.includes(wanted)),
  ({ bench }) => bench,
)
for (const [make, its] of groups) {
  const bench = await make()
  for (const theme of themes) {
    for (const width of sizes) {
      const page = await browser.newPage({ viewport: { width, height: width === 390 ? 844 : 860 } })
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      await bench.openToday(page)
      for (const { name, path, act } of its as State[]) {
        await page.evaluate((path) => {
          location.hash = 'today'
          location.hash = path
        }, path)
        await page.waitForTimeout(500)
        await act?.(page, bench)
        await page.waitForTimeout(250)
        const { words, height } = await measure(page)
        if (theme === themes[0]) counted[`${name} ${width}`] = { words, height }
        // As tall as the page is, so that all of it is on one picture.
        await page.setViewportSize({ width, height: Math.max(860, Math.min(5000, height + 60)) })
        await page.screenshot({ path: join(folder, `${name}-${width}-${theme}.png`) })
        await page.setViewportSize({ width, height: width === 390 ? 844 : 860 })
        await page.keyboard.press('Escape')
      }
      await page.close()
    }
  }
  await bench.close()
}
await browser.close()
writeFileSync(join(folder, `counted${wanted}.json`), JSON.stringify(counted, null, 2))
for (const [name, { words, height }] of Object.entries(counted))
  process.stdout.write(`${name}: ${words} words, ${height} px\n`)
