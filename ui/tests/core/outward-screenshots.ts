/** Pictures of the way from a conversation to a pull request. `SCREENSHOTS`, `THEMES`, `WIDTHS`, `SCENES`. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect, type Page } from '@playwright/test'
import { Bench } from './bench.ts'
import { fill, talk } from './changing.ts'
import { all, begin, button, dialog, giveRemote, open, press, view } from './outward.ts'
import { strip } from './talking.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'outward',
)
mkdirSync(folder, { recursive: true })
const choice = (name: string, usual: string[]) => process.env[name]?.split(',') ?? usual

const log = `✗ a total is rounded once
  expected 10.00
  received 9.99
    at src/cart.test.js:31:10
1 failed, 11 passed
`
const before = (bench: Bench) => {
  giveRemote(bench)
  bench.write('home/gh/log', log)
  const body = 'Say in the readme that prices are in cents now. Otherwise it’s good to go.'
  const checks = { test: 'FAILURE', lint: 'SUCCESS', build: '' } as const
  bench.write('home/gh/view', view(checks, [{ login: 'robin', body }]))
}
interface Scene {
  prepare(bench: Bench): void
  show(page: Page): Promise<unknown>
}
const ready = (page: Page) =>
  expect(dialog(page).getByRole('button', { name: all })).not.toHaveAttribute(
    'aria-disabled',
    'true',
  )
const scenes: Record<string, Scene> = {
  bar: { prepare: before, show: (page) => expect(button(page)).toBeVisible() },
  before: {
    prepare(bench) {
      before(bench)
      bench.write('shop/.git/hooks/pre-commit', '#!/bin/sh\n')
      bench.executable('shop/.git/hooks/pre-commit')
    },
    async show(page) {
      await open(page)
      await ready(page)
    },
  },
  failed: {
    prepare(bench) {
      before(bench)
      const hook = `#!/bin/sh\ncat >&2 <<'END'\n${log}END\nexit 1\n`
      bench.write('shop/.git/hooks/pre-commit', hook)
      bench.executable('shop/.git/hooks/pre-commit')
    },
    async show(page) {
      await open(page)
      await press(page, all)
      await expect(dialog(page).getByRole('alert')).toBeVisible()
    },
  },
  pull: {
    prepare: before,
    async show(page) {
      await open(page)
      await press(page, all)
      await expect(dialog(page).getByRole('region', { name: 'Comments' })).toBeVisible()
    },
  },
  after: {
    prepare: before,
    async show(page) {
      await open(page)
      await press(page, all)
      await expect(dialog(page).getByRole('region', { name: 'Comments' })).toBeVisible()
      await page.keyboard.press('Escape')
      await expect(dialog(page)).toHaveCount(0)
    },
  },
}

const browser = await chromium.launch({ channel: 'chromium' })
for (const name of choice('SCENES', Object.keys(scenes))) {
  const scene = scenes[name]
  if (!scene) throw new Error(`There is no scene ${name}`)
  for (const theme of choice('THEMES', ['paper'])) {
    for (const width of choice('WIDTHS', ['1440', '390']).map(Number)) {
      const bench = await Bench.create({ talk })
      fill(bench)
      const page = await browser.newPage({ viewport: { width, height: width < 500 ? 844 : 900 } })
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      try {
        scene.prepare(bench)
        await begin(page, bench, 'A total can be a cent off. Round it once.')
        await expect(strip(page)).toBeVisible()
        await scene.show(page)
        await page.mouse.move(0, 0)
        await page.waitForTimeout(900)
        await page.screenshot({ path: join(folder, `${name}-${theme}-${width}.png`) })
      } finally {
        await page.close()
        await bench.close()
      }
    }
  }
}
await browser.close()
