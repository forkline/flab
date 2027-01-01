/** How full the context is, and what the commands do, in Paper and Night, at three widths. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { Bench, type Step } from './bench.ts'
import { line, offers, unsure, uses, whatTheyDo } from './contexts.ts'
import { withModels } from './setup-states.ts'
import { asked, asks, ended, menu, openChoice, openTalk, press, write } from './talking.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'context',
)
mkdirSync(folder, { recursive: true })

const commands = offers([
  {
    name: 'review',
    description:
      'Looks at every file that was changed, one after the other, and says for each of them what could go wrong, which test is missing, and what somebody who reads it for the first time wouldn’t understand. It changes nothing by itself, and ends with a list in the order of what matters most.',
  },
  { name: 'init', description: 'Writes a file with what an agent should know of this repository' },
  { name: 'release' },
  { name: 'compact', description: 'Sums up what was said so far' },
  { name: 'goal', description: 'Goes on until what you name is reached' },
  { name: 'test', description: 'Runs the tests that belong to the changed files' },
  { name: 'explain', description: 'Says in plain words what a file is for' },
  { name: 'tidy', description: 'Sorts what is imported, and takes out what nothing uses' },
  { name: 'notes', description: 'Writes what changed since the last version' },
])

const states: Record<string, Step[]> = {
  known: [commands, uses(64_200)],
  full: [commands, uses(82_000)],
  unsure: [commands, ...unsure(128_000)],
  asks: [uses(82_000), asks('just test')],
  works: [uses(82_000), Bench.until('go')],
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
  const turns = [[{ say: 'A total is rounded once, at the end.' }, ...steps]]
  // Only one that says nothing of its models counts as OpenCode here.
  const engine =
    state === 'unsure' ? bench.engine('opencode', turns) : withModels(bench, 'opencode', turns)
  bench.changeSettings({ engines: { opencode: engine } })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'How do we round?')
  if (state === 'asks') {
    await asked(bench)
    await press(page, 'Allow once').waitFor()
    await shot('asks')
  } else if (state === 'works') {
    await line(page).waitFor()
    await shot('full-while-it-works')
    bench.let('go')
    await ended(bench, 1)
  } else {
    await ended(bench, 1)
    if (state === 'full') {
      await line(page).waitFor()
      await shot('full-line')
    }
    await openChoice(page)
    await shot(`${state}-list`)
    if (state === 'known') {
      await whatTheyDo(page).click()
      await menu(page).getByRole('listitem').first().waitFor()
      await shot('commands')
      await menu(page).getByRole('listitem').last().scrollIntoViewIfNeeded()
      await shot('commands-end')
    }
  }
  await context.close()
  await bench.close()
}
