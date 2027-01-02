/** Pictures of Work with something beside the conversation, of what is arranged by somebody, and of Today. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect, type Page } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { Bench } from './bench.ts'
import { more, openList, openTalk, talk } from './talking.ts'
import { isArranged, keep, yours, yoursMenu } from './yours.ts'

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
  bench.write('flab/products/shop/notes/money.md', 'Amounts are integers of the smallest unit.\n')
  bench.commit('flab')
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
  /** On a phone, the commands and the buttons of the panels are beside the list. */
  const goTo = async (page: Page, width: number, name: string) => {
    if (width < 500 && (await slot(page, 'Conversation').isVisible())) await openList(page)
    await command(page, `Open ${name}`)
    await expect(slot(page, name)).toBeVisible()
  }
  await each(async (page, theme, width) => {
    // After a reload, a narrow window has the list again until somebody asks for the item.
    await goTo(page, width, 'Work item')
    await shot('item', theme, width)
  })
  await resize(page, { width: 1440, height: 900 })
  for (const name of ['Runs', 'Agents']) await goTo(page, 1440, name)
  await each(async (page, theme, width) => {
    await goTo(page, width, 'Runs')
    await shot('tabs', theme, width)
  })
  for (const theme of themes) {
    await page.evaluate((theme) => localStorage.setItem('theme', theme), theme)
    await page.reload()
    await resize(page, { width: 1024, height: 900 })
    await goTo(page, 1024, 'Runs')
    await expect(slot(page, 'Conversations')).toBeHidden()
    await command(page, 'Open Conversations')
    await expect(slot(page, 'Conversations')).toBeVisible()
    await shot('list-back', theme, 1024)
  }

  await resize(page, { width: 1440, height: 900 })
  await keep(page)
  await isArranged(page)
  await each(async (page, theme, width) => {
    // On a phone, the button stands above the list.
    await openList(page)
    await shot('yours', theme, width)
    if (width >= 760) {
      const about = { name: 'More about this conversation' }
      await slot(page, 'Conversation').getByRole('button', about).click()
      await expect(slot(page, 'Conversation').getByRole('dialog', about)).toBeVisible()
      await shot('yours-open', theme, width)
      return page.keyboard.press('Escape')
    }
    await page.getByRole('button', { name: 'Arrange', exact: true }).focus()
    await page.keyboard.press('Tab')
    await expect(yours(page)).toBeFocused()
    await shot('yours-focus', theme, width)
    await yours(page).click()
    await expect(yoursMenu(page)).toBeVisible()
    await shot('yours-open', theme, width)
    await page.keyboard.press('Escape')
  })

  // A note at 1024, over a work item that nobody opened.
  await more(page, 'Back to Flab’s')
  for (const theme of themes) {
    await page.evaluate((theme) => localStorage.setItem('theme', theme), theme)
    // A new tab has nothing open for now.
    const tab = await browser.newPage({ viewport: { width: 1024, height: 900 } })
    await bench.openToday(tab)
    await tab.evaluate((theme) => localStorage.setItem('theme', theme), theme)
    await tab.goto(new URL('/#work', tab.url()).href)
    await tab.reload()
    await expect(slot(tab, 'Conversations')).toBeVisible()
    const picture = async (name: string) => {
      await tab.mouse.move(0, 0)
      await tab.waitForTimeout(800)
      await tab.screenshot({ path: join(folder, `${name}-${theme}-1024.png`) })
    }
    await picture('note-before')
    await tab
      .frameLocator('iframe[title="Product notes"]')
      .getByRole('button', { name: /money/ })
      .click()
    await expect(slot(tab, 'Product note')).toBeVisible()
    await picture('note-opened')
    await slot(tab, 'Product note')
      .getByRole('button', { name: 'Close Product note', exact: true })
      .click()
    await expect(slot(tab, 'Conversations')).toBeVisible()
    await picture('note-closed')
    await tab.close()
  }

  await page.goto(new URL('/#settings/appearance', page.url()).href)
  await each((_, theme, width) => shot('settings', theme, width))
} finally {
  await browser.close()
  await bench.close()
}
