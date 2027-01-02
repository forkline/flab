/** Pictures of the terminal below a conversation, in Paper and Night. */
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect, type Page } from '@playwright/test'
import { resize } from '../flab.ts'
import { Bench } from './bench.ts'
import { begin, button, keys, pane, rows, run, show, still } from './terminal.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'terminal',
)
mkdirSync(folder, { recursive: true })
const themes = process.env.THEMES?.split(',') ?? ['paper', 'night']
const widths = process.env.WIDTHS?.split(',').map(Number) ?? [390, 1024, 1440]

const browser = await chromium.launch({ channel: 'chromium' })
const bench = await Bench.create({
  talk: [
    [{ say: 'Each line is rounded, and then the sum. So a cent is missing on some receipts.' }],
  ],
})

async function shot(page: Page, name: string, theme: string, width: number) {
  await page.mouse.move(0, 0)
  await page.waitForTimeout(300)
  await page.screenshot({ path: join(folder, `${name}-${theme}-${width}.png`) })
}

try {
  // What programs print in colour.
  const printed = bench.path('printed')
  writeFileSync(
    printed,
    [
      '\x1b[32m✓\x1b[0m sums.test.ts \x1b[90m(12 tests)\x1b[0m 48ms',
      '\x1b[31m✗\x1b[0m receipt.test.ts \x1b[90m(4 tests | \x1b[31m1 failed\x1b[90m)\x1b[0m',
      '  \x1b[33mwarning\x1b[0m: a total of 10.00 became \x1b[1;31m9.99\x1b[0m',
      '  \x1b[36msrc/receipt.ts\x1b[0m:\x1b[35m14\x1b[0m:\x1b[34m7\x1b[0m',
      '  \x1b[44;97m INFO \x1b[0m ready on http://localhost:5173/',
      '',
    ].join('\n'),
  )
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  await begin(page, bench)
  await show(page)
  await run(page, `clear; cat ${printed}`)
  await expect(rows(page)).toContainText('ready on')
  for (const theme of themes)
    for (const width of widths) {
      await resize(page, { width, height: width < 500 ? 844 : 900 })
      await page.evaluate((theme) => localStorage.setItem('theme', theme), theme)
      await page.reload()
      await expect(rows(page)).toContainText('ready on')
      await keys(page).focus()
      await shot(page, 'one', theme, width)
      await pane(page).getByRole('button', { name: 'New terminal' }).click()
      await expect(pane(page).getByRole('tab')).toHaveCount(2)
      await expect(rows(page)).toContainText('$')
      await shot(page, 'two', theme, width)
      await run(page, `(trap '' HUP; exec </dev/null >/dev/null 2>&1; sleep 5) &`)
      await run(page, 'echo started')
      await expect(rows(page)).toContainText(/\sstarted/)
      await pane(page).getByRole('button', { name: 'Close this terminal' }).click()
      if (width < 760) await pane(page).getByRole('button', { name: /^Back/ }).click()
      await expect(still(page)).toContainText('Still running')
      await shot(page, 'still', theme, width)
      await still(page).getByRole('button').click()
      if (await pane(page).isVisible()) await button(page).click()
      await expect(pane(page)).toBeHidden()
      await shot(page, 'hidden', theme, width)
      await button(page).click()
    }
} finally {
  await bench.close()
  await browser.close()
}
