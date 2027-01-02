/** The list of tasks of a conversation, in Paper and Night, at three widths. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { Bench, type Step } from './bench.ts'
import { asked, asks, field, letItAsk, openTalk, press, write } from './talking.ts'
import { few, many, plans, tasksButton, tasksList } from './tasks.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'tasks',
)
mkdirSync(folder, { recursive: true })

const states: Record<string, Step[]> = {
  none: [Bench.until('go')],
  few: [plans(...few), Bench.until('go')],
  many: [plans(...many), Bench.until('go')],
  emptied: [plans(...few), Bench.until('empty'), plans(), Bench.until('go')],
  asks: [plans(...few), asks('just test'), 'answered'],
}

const browser = await chromium.launch({ channel: 'chromium' })
for (const width of [1280, 390, 320])
  for (const theme of ['paper', 'night'])
    for (const [state, steps] of Object.entries(states)) await take(theme, width, state, steps)
await browser.close()

async function take(theme: string, width: number, state: string, steps: Step[]) {
  const height = width > 760 ? 800 : width > 350 ? 844 : 640
  const context = await browser.newContext({ viewport: { width, height } })
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  const shot = async (what: string) => {
    await page.waitForTimeout(400)
    await page.screenshot({ path: join(folder, `${width}-${theme}-${what}.png`) })
  }
  const bench = await Bench.create()
  const turns = [[{ say: 'I round once, at the end, and write a test for it.' }, ...steps]]
  bench.changeSettings({ engines: { opencode: bench.engine('opencode', turns) } })
  await bench.serve()
  await openTalk(page, bench)
  if (state === 'asks') await letItAsk(page)
  await write(page, 'How do we round?')
  if (state === 'none') {
    await press(page, 'Stop').waitFor()
    await shot(state)
  } else if (state === 'asks') {
    await asked(bench)
    await press(page, 'Allow once').waitFor()
    await shot(state)
    // The widest that the row of the field gets.
    await field(page).fill('Use the other rule')
    await shot(`${state}-typed`)
    // In a narrow window, the whole field comes with a press into it.
    await field(page).click()
    await tasksButton(page).click()
    await tasksList(page).waitFor()
    await shot(`${state}-list`)
  } else {
    await tasksButton(page).waitFor()
    await shot(state)
    await tasksButton(page).click()
    await tasksList(page).waitFor()
    await shot(`${state}-list`)
    if (state === 'emptied') {
      bench.let('empty')
      await tasksList(page).getByText('The list is empty now').waitFor()
      await shot(`${state}-list-after`)
    }
  }
  bench.let('go')
  await context.close()
  await bench.close()
}
