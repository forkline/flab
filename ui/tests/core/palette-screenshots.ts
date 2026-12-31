/** The palette with commands and conversations, in Paper and Night, from a phone to a wide screen. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Page } from '@playwright/test'
import { Bench } from './bench.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'palette',
)
mkdirSync(folder, { recursive: true })

const messages = [
  'Check the tax of old receipts',
  'Find out why the export of all customers stops after a hundred lines, and mend it',
  'Read the notes about rounding',
  'New rounding rules for receipts',
  'Compare the two ways to round a total',
  'Say which receipts were wrong in May',
  'Write the new help page',
]
const answer = 'I looked at all of it. The new rate counts from January, so older receipts stay.'

const bench = await Bench.create({ talk: messages.map(() => [{ say: answer }]) })
await bench.serve()
for (const message of messages) await bench.talk(message)
const ended = async () => {
  const { conversations } = await bench.flab('conversations')
  return conversations.every(({ state }: { state?: string }) => state === 'ready')
}
const latest = Date.now() + 60_000
while (!(await ended())) {
  if (Date.now() > latest) throw new Error('the conversations haven’t ended')
  await new Promise((resolve) => setTimeout(resolve, 200))
}

const browser = await chromium.launch({ channel: 'chromium' })
for (const theme of ['paper', 'night'])
  for (const width of [320, 390, 1024, 1440]) await take(theme, width)
await browser.close()
await bench.close()

async function take(theme: string, width: number) {
  const context = await browser.newContext({ viewport: { width, height: width > 760 ? 900 : 700 } })
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  await bench.open(page)
  let count = 0
  const shot = async (what: string) => {
    await page.waitForTimeout(300)
    const number = String(++count).padStart(2, '0')
    await page.screenshot({ path: join(folder, `${theme}-${width}-${number}-${what}.png`) })
  }
  await page.keyboard.press('Control+k')
  const field = page.getByRole('combobox', { name: 'Find a command' })
  await shot('empty')
  const says = (words: string | RegExp) =>
    page.getByRole('dialog').getByRole('status').filter({ hasText: words }).waitFor()
  const ready = () => page.locator('[role=group] [aria-disabled=false]').first().waitFor()

  await field.fill('new')
  await ready()
  await shot('both')
  await field.fill('receipts')
  await ready()
  await shot('conversations')
  await field.press('ArrowUp')
  await shot('the-last-row')
  await field.fill('marmalade')
  await says('Flab found no command')
  await shot('nothing-found')
  await held(page, async () => {
    await field.fill('go')
    await says('Looking')
    await shot('searching-with-commands')
    await field.fill('rounding')
    await says('Looking')
    await shot('searching')
  })
  await page.route('**/conversations/search*', (route) =>
    route.fulfill({ status: 500, json: { error: 'the disk is full' } }),
  )
  await field.fill('go to')
  await says('couldn’t look')
  await shot('failed')
  await context.close()
}

/** While this runs, no search is answered. */
async function held(page: Page, run: () => Promise<void>) {
  let release = () => {}
  const until = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route('**/conversations/search*', async (route) => {
    await until
    await route.abort()
  })
  await run()
  release()
  await page.unroute('**/conversations/search*')
}
