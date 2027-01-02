/** Pictures of the queue, with a fake engine. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { Bench, type Step } from './bench.ts'
import { asks, field, strip, type Talks, talks } from './talking.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'queue',
)
mkdirSync(folder, { recursive: true })
const looks = [
  ['paper', 1440],
  ['paper', 390],
  ['night', 1440],
] as const

const change: Step[] = [{ run: 'echo changed > greeting.txt' }, { say: 'It greets you now.' }]
const why =
  'Each line is rounded, and then the sum is rounded again. On a receipt with three lines that can be a cent more or less.\n\nThe sum should be made from the exact lines, and rounded once at the end.'
const all: Talks = [
  ['Why is a cent missing on some receipts?', [{ say: why }], 'ready'],
  ['Move billing to the new tax tables without a pause', change, 'ready'],
  ['Send the export by mail', [{ fail: 'the model is overloaded' }], 'ready'],
  ['Test the receipts of last year', [asks('pnpm test receipts'), 'answered'], 'asking'],
  ['Write down how the totals are made', ['until_cancelled'], 'working'],
]

const browser = await chromium.launch({ channel: 'chromium' })
// Whatever still waits then fails, and what was started here is closed.
setTimeout(() => void browser.close(), 5 * 60_000).unref()
const bench = await Bench.create()
try {
  await talks(bench, all, 'shop')
  await bench.serve()
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  await bench.open(page)
  const middle = slot(page, 'Conversation')
  for (const [theme, width] of looks) {
    await resize(page, { width: 1440, height: 900 })
    await page.evaluate((theme) => localStorage.setItem('theme', theme), theme)
    await page.reload()
    await command(page, 'Go to Today')
    await command(page, 'Go to Queue')
    await resize(page, { width, height: width < 500 ? 844 : 900 })
    const shot = async (name: string) => {
      await page.mouse.move(0, 0)
      // Until the buttons count.
      await page.waitForTimeout(900)
      await page.screenshot({ path: join(folder, `${name}-${theme}-${width}.png`) })
    }
    await expect(middle).toBeVisible()
    await expect(strip(page).getByText(/^Then/)).toBeVisible()
    await shot('first')
    for (const name of ['second', 'third', 'fourth']) {
      await strip(page)
        .getByRole('button', { name: /^(Skip|Next)/ })
        .click()
      await shot(name)
    }
    await field(page).fill('And for refunds?')
    await shot('written')
    await field(page).fill('')
    await strip(page).getByRole('button', { name: /^Skip/ }).click()
    await shot('through')
  }
} finally {
  await bench.close()
  await browser.close()
}
