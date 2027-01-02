/** The palette with commands and conversations, in Paper and Night, from a phone to a wide screen. */
import { mkdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Page } from '@playwright/test'
import { Bench } from './bench.ts'
import { choose, more, openTalk } from './talking.ts'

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
  'Shorten the invoice',
  'Compare the letters to customers in Lisbon with those of last spring, for May',
  'Compare the letters to customers in Lisbon with those of last spring, for June',
  'מצא את ההערה על סוס הים',
  '領収書についてのメモを全部読む',
]
const long =
  'Find out why the invoice of a customer with three addresses names the oldest one, and what the other forms do then'
const far = `${'I read the notes from the first page to the last one. '.repeat(6)}Only the walrus was missing there, and nobody had written down why.`
const answer = 'I looked at all of it. The new rate counts from January, so older receipts stay.'

/** Where the words stand at the end of a line in another script, or after a very long word. */
const scripts = new Map([
  [0, far],
  [1, `${'Donaudampfschifffahrtsgesellschaft'.repeat(3)} walrus, and so on.`],
  [10, 'קראתי את כל ההערות מהעמוד הראשון ועד האחרון ולא מצאתי בהן אלא את walrus אחד'],
  [
    11,
    '昨日の会議で決まったことを全部もう一度確認してから次の仕事に進むことにしました、それは walrus です',
  ],
])
const bench = await Bench.create({
  talk: messages.map((_, at) => [{ say: scripts.get(at) ?? answer }]),
})
const browser = await chromium.launch({ channel: 'chromium' })
try {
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

  {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
    page.setDefaultTimeout(20_000)
    await openTalk(page, bench)
    await choose(page, /^Shorten the invoice/)
    await more(page, 'Rename…')
    await page.getByRole('textbox', { name: 'Title' }).fill(long)
    await page.keyboard.press('Enter')
    await page.getByRole('heading', { name: long }).waitFor()
    await page.close()
  }
  for (const theme of ['paper', 'night'])
    for (const width of [320, 390, 1024, 1440]) await take(theme, width)
} finally {
  await browser.close()
  await bench.close()
}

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
  // A tool adds a command while they are there.
  bench.write('flab/tools/totals/extension.yaml', 'kind: tool\ntitle: New totals\n')
  bench.write('flab/tools/totals/main.ts', 'document.body.textContent = "Totals"\n')
  const late = page.getByRole('group', { name: 'More commands' })
  await late.waitFor()
  await late.scrollIntoViewIfNeeded()
  await shot('a-late-command')
  rmSync(bench.path('flab/tools/totals'), { recursive: true })
  await late.waitFor({ state: 'detached' })

  // The half second takes four, so that there is time for a picture.
  await page.evaluate(() => {
    const real = window.setTimeout
    const slow = (run: () => void, wait?: number) => real(run, wait === 500 ? 4_000 : wait)
    Object.assign(window, { setTimeout: slow, real })
  })
  await field.fill('receipts')
  await page.locator('[role=group] [aria-selected=true][aria-disabled=true]').waitFor()
  await shot('chosen-too-early')
  if ((await page.locator('[role=group] [aria-disabled=true]').count()) === 0)
    throw new Error('the picture of the chosen one came too late')
  await ready()
  await shot('chosen')
  await page.evaluate(() => {
    window.setTimeout = (window as unknown as { real: typeof setTimeout }).real
  })
  await field.fill('invoice')
  await ready()
  await shot('a-long-title')
  await field.fill('lisbon')
  await ready()
  await shot('alike')
  await field.fill('walrus')
  await ready()
  await shot('a-place')
  await field.fill('receipts')
  await ready()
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
    await says('Flab doesn’t answer')
    await shot('no-answer')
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
  await page.unrouteAll({ behavior: 'wait' })
}
