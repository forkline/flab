/** The lines for a summary and for a limit, at two widths. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { Bench } from './bench.ts'
import { atThree, limited, summary, withClaudeAtItsLimit } from './limits.ts'
import { openTalk, talk, write } from './talking.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'limits',
)
mkdirSync(folder, { recursive: true })

const answer = { say: 'I round once, at the end, and write a test for it.' }

const states: Record<string, { set: (bench: Bench) => void; shows: string }> = {
  summary: {
    set: (bench) => {
      const turns = [[answer, summary, { say: 'The test is there now.' }]]
      bench.changeSettings({ engines: { opencode: bench.engine('opencode', turns) } })
    },
    shows: 'Summarized here',
  },
  'limit-until': {
    set: (bench) => withClaudeAtItsLimit(bench, atThree()),
    shows: 'Limit until 15:00',
  },
  'limit-reached': {
    set: (bench) => {
      const engine = [...bench.engine('opencode', [[answer, limited]]), 'list:0']
      bench.changeSettings({ engines: { opencode: engine } })
    },
    shows: 'Limit reached',
  },
}

const browser = await chromium.launch({ channel: 'chromium' })
for (const width of [1440, 390])
  for (const [state, { set, shows }] of Object.entries(states)) {
    const height = width > 760 ? 900 : 844
    const context = await browser.newContext({ viewport: { width, height }, locale: 'en-GB' })
    const page = await context.newPage()
    page.setDefaultTimeout(20_000)
    const bench = await Bench.create()
    set(bench)
    await bench.serve()
    await openTalk(page, bench)
    await write(page, 'How do we round?')
    await talk(page).getByRole('article', { name: shows, exact: true }).waitFor()
    await page.waitForTimeout(600)
    await page.screenshot({ path: join(folder, `${width}-${state}.png`) })
    await context.close()
    await bench.close()
  }
await browser.close()
