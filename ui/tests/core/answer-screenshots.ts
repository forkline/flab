/** Pictures of answers with `flab` blocks, with a fake engine. `SHOTS` says where they go. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect } from '@playwright/test'
import {
  backup,
  bars,
  branches,
  choice,
  fence,
  line,
  numbers,
  several,
  steps,
  table,
  timeline,
} from './answers.ts'
import { Bench, type Turns } from './bench.ts'
import { click, field, openTalk, talk, write } from './talking.ts'

const folder = process.env.SHOTS ?? join(import.meta.dirname, '../../screenshots/answers')
mkdirSync(folder, { recursive: true })
const browser = await chromium.launch({ channel: 'chromium' })
const only = process.env.SCENES?.split(',')

const text = (n: number) =>
  Array.from(
    { length: n },
    () =>
      'The cache of 30 October is what made both faster, and only Linux is below your limit now. The rest of the time goes into building the tests.',
  ).join('\n\n')

const wide = {
  ...table,
  label: 'What each library needs',
  columns: ['Library', 'Size in KB', 'Passing', 'Note', 'Draws on', 'Licence', 'Last release'],
  rows: table.rows.map((row) => ({
    ...row,
    'Draws on': 'canvas',
    Licence: 'MIT',
    'Last release': 'December 2026',
  })),
}

const cut = fence(bars)
/** A foreman shows its plan, compares, and asks. */
const compared = {
  show: 'table',
  label: 'Two ways to keep the conversations',
  columns: ['Way', 'Start in ms', 'Readable by hand', 'Work'],
  rows: [
    { Way: 'Files', 'Start in ms': 40, 'Readable by hand': 'yes', Work: '3 days' },
    { Way: 'SQLite', 'Start in ms': 120, 'Readable by hand': 'no', Work: 'none' },
  ],
}
const which = {
  show: 'choice',
  label: 'Which way should the workers take?',
  options: [
    { title: 'Files', note: 'Three days, and you can read them' },
    { title: 'Keep SQLite', note: 'Nothing to do now' },
  ],
}
const foreman = [
  'This is how I would do it.',
  fence(steps),
  'There are two ways to keep them.',
  fence(compared),
  fence(which),
].join('\n\n')

const scenes: Record<string, (bench: Bench) => Turns> = {
  plans: () => [[{ say: `${fence(steps)}\n\n${fence(branches)}` }]],
  choice: () => [[{ say: fence(choice) }]],
  several: () => [[{ say: fence(several) }]],
  form: () => [[{ say: fence(backup) }]],
  charts: () => [[{ say: `Both got faster.\n\n${fence(line)}\n\n${fence(bars)}` }]],
  'numbers-timeline': () => [[{ say: `${fence(numbers)}\n\n${fence(timeline)}` }]],
  table: () => [[{ say: `${fence(table)}\n\n${fence(wide)}` }]],
  wrong: () => [
    [
      {
        say: [
          'These can’t be drawn.',
          fence({ show: 'bars', label: 'Build time', rows: [{ name: 'core', value: '74 s' }] }),
          fence({ show: 'gantt', label: 'Until the release' }),
          fence({ ...bars, label: 'Drawn all the same', height: 9000, onSelect: 'alert(1)' }),
        ].join('\n\n'),
      },
    ],
  ],
  arriving: (bench) => [
    [
      { say: `Here is how long it takes.\n\n${cut.slice(0, cut.indexOf('"flab"'))}` },
      { until_exists: bench.path('go') },
    ],
  ],
  around: () => [[{ say: `${text(3)}\n\n${fence(numbers)}\n\n${text(3)}` }]],
}

for (const theme of ['paper', 'night']) {
  for (const [size, width, height] of [
    ['desktop', 1440, 1150],
    ['phone', 390, 1150],
  ] as const) {
    for (const [name, scene] of Object.entries(scenes)) {
      if (only && !only.includes(name)) continue
      const bench = await Bench.create()
      const script = scene(bench)
      bench.changeSettings({ engines: { opencode: bench.engine('talk', script) } })
      await bench.serve(undefined, [])
      const context = await browser.newContext({
        viewport: { width, height },
        ...(size === 'phone' && { hasTouch: true, isMobile: true }),
      })
      const page = await context.newPage()
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      await openTalk(page, bench)
      await write(page, 'How is it?')
      await expect(talk(page).locator('.flab-answered').last()).toBeVisible()
      await page.waitForTimeout(900)
      await page.screenshot({ path: join(folder, `${name}-${size}-${theme}.png`) })
      bench.let('go')
      await context.close()
      await bench.close()
      console.log(name, size, theme)
    }
  }
}

// The way from a plan to an answer: asked, pressed, changed by hand, and sent.
for (const theme of only && !only.includes('foreman') ? [] : ['paper', 'night']) {
  for (const [size, width, height] of [
    ['desktop', 1440, 1150],
    ['phone', 390, 844],
  ] as const) {
    for (const [end, changed] of [
      ['yours', false],
      ['below', true],
    ] as const) {
      const bench = await Bench.create()
      const say = [[{ say: foreman }], [{ say: 'Good, I start the workers.' }]]
      bench.changeSettings({ engines: { opencode: bench.engine('talk', say) } })
      await bench.serve(undefined, [])
      const context = await browser.newContext({
        viewport: { width, height },
        ...(size === 'phone' && { hasTouch: true, isMobile: true }),
      })
      const page = await context.newPage()
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      await openTalk(page, bench)
      await write(page, 'How should we keep the conversations?')
      const asked = talk(page).getByRole('group', { name: `${which.label}, from the agent` })
      const files = asked.getByRole('button', { name: /Files/ })
      const shot = async (name: string) => {
        await page.waitForTimeout(600)
        const file = `foreman-${name}-${size}-${theme}.png`
        await page.screenshot({ path: join(folder, file) })
      }
      await expect(files).toBeVisible()
      if (!changed) await shot('1-asked')
      await expect(async () => {
        await files.click()
        await expect(field(page)).toHaveValue(/Files$/, { timeout: 700 })
      }).toPass({ intervals: [700], timeout: 20_000 })
      if (!changed) await shot('2-pressed')
      else {
        await field(page).fill('Which way should the workers take? Files, but keep the old ones')
        await shot('3-changed')
      }
      await click(page, 'Send')
      await expect(asked.getByRole('button')).toHaveCount(0)
      await expect(talk(page).getByText('Good, I start the workers.')).toBeVisible()
      await asked.scrollIntoViewIfNeeded()
      await shot(changed ? '5-answered-below' : '4-your-answer')
      await context.close()
      await bench.close()
      console.log('foreman', end, size, theme)
    }
  }
}
await browser.close()
