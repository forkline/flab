/** Pictures of Work with something beside the conversation, of what is arranged by somebody, and of Today. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect, type Page } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { Bench } from './bench.ts'
import { openList, openTalk, talk } from './talking.ts'
import { yours, yoursMenu } from './yours.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'arrangement',
)
mkdirSync(folder, { recursive: true })
const themes = process.env.THEMES?.split(',') ?? ['paper', 'night']
const widths = process.env.WIDTHS?.split(',').map(Number) ?? [320, 390, 1024, 1440]

const browser = await chromium.launch({ channel: 'chromium' })
// Whatever still waits then fails, and what was started here is closed.
setTimeout(() => void browser.close(), 10 * 60_000).unref()
const bench = await Bench.create({ talk: [[{ say: 'Each line is rounded, and then the sum.' }]] })
try {
  await bench.flab('add', 'Move billing to the new tax tables', '--as-is')
  await bench.flab('add', 'Answer right after a pause', '--as-is')
  await bench.talk('Why is a cent missing on some receipts?')
  await bench.serve()
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  const shot = async (name: string, theme: string, width: number) => {
    await page.mouse.move(0, 0)
    await page.waitForTimeout(500)
    await page.screenshot({ path: join(folder, `${name}-${theme}-${width}.png`) })
  }
  const each = async (does: (page: Page, theme: string, width: number) => Promise<void>) => {
    for (const theme of themes) {
      await page.evaluate((theme) => localStorage.setItem('theme', theme), theme)
      await page.reload()
      for (const width of widths) {
        await resize(page, { width, height: width < 500 ? 844 : 900 })
        await does(page, theme, width)
      }
    }
  }
  const row = page
    .frameLocator('iframe[title="Work items"]')
    .getByRole('button', { name: /^Move billing/ })

  await bench.openToday(page)
  await expect(page.getByRole('region', { name: 'First steps', exact: true })).toBeVisible()
  await each((_, theme, width) => shot('today', theme, width))

  await openTalk(page, bench)
  await slot(page, 'Conversations')
    .getByRole('button', { name: /^Why is a cent/ })
    .first()
    .click()
  await expect(talk(page).getByText('Each line is rounded').first()).toBeVisible()
  await each((_, theme, width) => shot('work', theme, width))

  await resize(page, { width: 1440, height: 900 })
  await row.click()
  await expect(slot(page, 'Work item')).toBeVisible()
  await each(async (page, theme, width) => {
    // After a reload, a narrow window has the list again until somebody asks for the item. On a phone,
    // the commands are beside the list.
    if (width < 500) await openList(page)
    await command(page, 'Open Work item')
    await shot('item', theme, width)
  })
  await resize(page, { width: 1440, height: 900 })
  await command(page, 'Open Runs')
  await expect(slot(page, 'Runs')).toBeVisible()
  await each((_, theme, width) => shot('tabs', theme, width))

  await resize(page, { width: 1440, height: 900 })
  await page.getByRole('button', { name: 'Keep', exact: true }).click()
  await expect(yours(page)).toBeVisible()
  await each(async (page, theme, width) => {
    // On a phone, the button stands above the list.
    await openList(page)
    await shot('yours', theme, width)
    await yours(page).click()
    await expect(yoursMenu(page)).toBeVisible()
    await shot('yours-open', theme, width)
    await page.keyboard.press('Escape')
  })

  await page.goto(new URL('/#settings/appearance', page.url()).href)
  await each((_, theme, width) => shot('settings', theme, width))
} finally {
  await browser.close()
  await bench.close()
}
