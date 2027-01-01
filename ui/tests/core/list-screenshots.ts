/** Pictures of the list beside the conversation, with a fake engine. */
import { mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect, type Page } from '@playwright/test'
import { command, resize, slot, tool } from '../flab.ts'
import { Bench, type Step } from './bench.ts'
import { asks, openList, openTalk, rowOf, strip, talk } from './talking.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'list',
)
mkdirSync(folder, { recursive: true })
const themes = process.env.THEMES?.split(',') ?? ['paper', 'night']
const widths = process.env.WIDTHS?.split(',').map(Number) ?? [320, 390, 1024, 1440]

const change: Step[] = [{ run: 'echo changed > greeting.txt' }, { say: 'It greets you now.' }]
const all: [title: string, turn: Step[], state: string][] = [
  ['Why is a cent missing on some receipts?', [{ say: 'Each line is rounded.' }], 'ready'],
  ['Round once at the end', change, 'ready'],
  ['Tidy the changelog', [{ say: 'Done.' }], 'ready'],
  ['Name the exports better', [{ say: 'Done.' }], 'ready'],
  ['Look at the slow query', [{ say: 'It has no index.' }], 'ready'],
  ['Send the export by mail', [{ fail: 'the model is overloaded' }], 'ready'],
  ['Move billing to the new tax tables without a pause', change, 'ready'],
  ['Test the receipts of last year', [asks('pnpm test receipts'), 'answered'], 'asking'],
  ['Write down how the totals are made', ['until_cancelled'], 'working'],
]

const browser = await chromium.launch({ channel: 'chromium' })
// Whatever still waits then fails, and what was started here is closed.
setTimeout(() => void browser.close(), 10 * 60_000).unref()
const bench = await Bench.create()
try {
  for (const [at, [title, turn, state]] of all.entries()) {
    bench.changeSettings({ engines: { opencode: bench.engine(`talk-${at}`, [turn]) } })
    // One without a product has no private copy.
    const id = await bench.talk(title, title.startsWith('Look at') ? undefined : 'shop')
    await expect
      .poll(
        async () =>
          (await bench.flab('conversations')).conversations.find(
            (one: { ref: { id: string } }) => one.ref.id === id,
          )?.state,
        { timeout: 20_000 },
      )
      .toBe(state)
  }
  await bench.serve()
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  await openTalk(page, bench)
  const list = slot(page, 'Conversations')
  const more = (title: string) =>
    list.getByRole('button', { name: `More about “${title}`, exact: false })
  // What a row can do is seen while the pointer is there.
  const openMore = async (title: string) => {
    await rowOf(page, new RegExp(`^${title}`)).hover()
    await more(title).click()
  }
  const does = async (title: string, name: RegExp) => {
    await openMore(title)
    await page.getByRole('menuitem', { name }).click()
    await expect(page.getByRole('menu')).toHaveCount(0)
    // A press right after another one counts for nothing.
    await page.waitForTimeout(700)
  }
  // What was read, done with, put off and pinned. A row that just moved takes no press.
  await page.waitForTimeout(700)
  for (const title of [/^Why is a cent/, /^Round once/, /^Tidy/]) {
    await rowOf(page, title).click()
    await expect(talk(page).getByRole('main')).toBeVisible()
    await page.waitForTimeout(700)
  }
  await does('Tidy', /^Done/)
  await does('Name', /^Tomorrow/)
  await does('Why is a cent', /^Pin/)
  await list.getByRole('button', { name: 'Hide' }).click()
  await rowOf(page, /^Why is a cent/).click()

  const shot = async (name: string, theme: string, width: number, of = page) => {
    await of.screenshot({ path: join(folder, `${name}-${theme}-${width}.png`) })
  }
  const each = async (page: Page, theme: string, width: number) => {
    await resize(page, { width, height: width < 500 ? 844 : 900 })
    await openList(page)
    await expect(rowOf(page, /^Why is a cent/)).toBeVisible()
    await page.mouse.move(0, 0)
    await shot('groups', theme, width)
    await rowOf(page, /^Look at/).hover()
    await shot('pointed', theme, width)
    await openMore('Look at')
    await shot('menu', theme, width)
    await page.keyboard.press('Escape')
    await rowOf(page, /^Why is a cent/).focus()
    await page.mouse.move(0, 0)
    await page.keyboard.press('ArrowDown')
    await shot('focused', theme, width)
    const folds = list.locator('.fold')
    for (const one of await folds.all()) await one.click()
    await folds.last().scrollIntoViewIfNeeded()
    await shot('unfolded', theme, width)
    for (const one of await folds.all()) await one.click()
    await openMore('Move billing')
    await page.getByRole('menuitem', { name: 'Done' }).click()
    await expect(list.locator('.listed').getByRole('status')).toContainText(
      'Remove its private copy too?',
    )
    await page.waitForTimeout(700)
    await shot('done', theme, width)
    await list.getByRole('button', { name: 'Keep it' }).click()
    await page.waitForTimeout(700)
    await list.getByRole('button', { name: 'Undo' }).click()
    await expect(rowOf(page, /^Move billing/)).toBeVisible()
    await page.waitForTimeout(700)
  }
  for (const theme of themes) {
    await page.evaluate((theme) => localStorage.setItem('theme', theme), theme)
    await page.reload()
    // Its row says that it is the open one.
    await openList(page)
    await rowOf(page, /^Why is a cent/).click()
    for (const width of widths) await each(page, theme, width)
    await command(page, 'New conversation')
  }
  // With a finger, where the buttons are always there.
  const context = await browser.newContext({
    viewport: { width: 1024, height: 900 },
    hasTouch: true,
    isMobile: true,
  })
  const phone = await context.newPage()
  await openTalk(phone, bench)
  for (const theme of themes) {
    await phone.evaluate((theme) => localStorage.setItem('theme', theme), theme)
    await phone.reload()
    for (const width of widths) {
      await resize(phone, { width, height: width < 500 ? 844 : 900 })
      await openList(phone)
      await expect(rowOf(phone, /^Why is a cent/)).toBeVisible()
      await shot('finger', theme, width, phone)
    }
  }
} finally {
  for (const context of browser.contexts()) await context.close()
  await bench.close()
}

// A message that can't be sent: in the list, on Today, and opened.
const unsent = await Bench.create({ talk: [[{ say: 'The cent is in the tax.' }]] })
try {
  const listed = async () => (await unsent.flab('conversations')).conversations
  await unsent.talk('Why is a cent missing on some receipts?')
  await expect.poll(async () => (await listed())[0]?.came, { timeout: 20_000 }).toBeTruthy()
  const { engines } = JSON.parse(readFileSync(join(unsent.data, 'settings.json'), 'utf8'))
  unsent.changeSettings({ engines: { ...engines, opencode: [unsent.path('no-such-engine')] } })
  await unsent.talk('Round once at the end')
  const held = async () => (await listed()).some((one: { held?: string }) => one.held)
  await expect.poll(held, { timeout: 20_000 }).toBe(true)
  await unsent.serve()
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  await openTalk(page, unsent)
  for (const theme of themes) {
    await page.evaluate((theme) => localStorage.setItem('theme', theme), theme)
    await page.reload()
    for (const width of widths.filter((width) => width !== 1024)) {
      await resize(page, { width, height: width < 500 ? 844 : 900 })
      const shot = async (name: string) => {
        await page.mouse.move(0, 0)
        await page.screenshot({ path: join(folder, `${name}-${theme}-${width}.png`) })
      }
      // On a phone, the conversation from the last round has the whole screen, without the commands.
      if (await slot(page, 'Conversation').isVisible()) await openList(page)
      await command(page, 'Go to Today')
      const row = tool(page, 'Needs you').getByText('Your message wasn’t sent')
      await expect(row).toBeVisible()
      // Nothing moves in a tool that is out of sight, so its panel comes first.
      await slot(page, 'Needs you').scrollIntoViewIfNeeded()
      await row.scrollIntoViewIfNeeded()
      await page.waitForTimeout(500)
      await shot('unsent-today')
      await command(page, 'New conversation')
      await openList(page)
      await expect(rowOf(page, /^Round once/)).toContainText('Your message wasn’t sent')
      await page.waitForTimeout(700)
      await shot('unsent-list')
      await rowOf(page, /^Round once/).click()
      await expect(talk(page).getByText('Round once at the end').first()).toBeVisible()
      await expect(strip(page)).toBeVisible()
      await page.waitForTimeout(700)
      await shot('unsent-open')
    }
  }
} finally {
  await browser.close()
  await unsent.close()
}
