/** The Tools workspace in Paper and Night, on a wide screen and on a phone. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { tool } from '../flab.ts'
import { approve, Bench, write } from './bench.ts'
import { dialog, fill, form, goTo, makeCost, makePods, preview, save } from './forms.ts'
import { fakeKubectl, pod, runs, setPods, writePanel } from './panels.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'edits',
)
mkdirSync(folder, { recursive: true })

const browser = await chromium.launch({ channel: 'chromium' })
// One after the other, because each has a core of its own.
for (const width of [1440, 390]) {
  for (const theme of ['paper', 'night']) await take(theme, width)
}
await browser.close()

async function take(theme: string, width: number) {
  const context = await browser.newContext({ viewport: { width, height: width > 760 ? 900 : 844 } })
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  let count = 0
  const shot = async (what: string) => {
    await page.waitForTimeout(400)
    const name = `${theme}-${width}-${String(++count).padStart(2, '0')}-${what}.png`
    await page.screenshot({ path: join(folder, name) })
  }
  /** The whole page, in a window as high as it needs. */
  const whole = async (what: string) => {
    const main = page.locator('main:visible')
    const height = await main.evaluate(
      (main) => main.scrollHeight + main.getBoundingClientRect().top,
    )
    await page.setViewportSize({ width, height: Math.ceil(height) + 80 })
    await shot(what)
    await page.setViewportSize({ width, height: width > 760 ? 900 : 844 })
  }

  const bench = await Bench.create({
    products: ['shop', 'billing'],
    builder: [
      [{ cost: 0.25 }, write('right')],
      [{ cost: 0.5 }, write('right')],
    ],
    reviewer: approve(2).map((turn) => [{ cost: 0.1 }, ...turn]),
  })
  fakeKubectl(bench)
  setPods(bench, pod('web-2', 'Pending'), pod('web-1', 'Running'), pod('worker-1', 'Failed'))
  await bench.serve(undefined, [])
  for (const title of ['Round the total once', 'Say hello in French']) {
    await bench.waitFor(await bench.start(title), 'waiting')
  }
  await page.goto(await bench.link())
  await page.getByRole('heading', { level: 1 }).waitFor()

  await goTo(page, 'tools/new')
  await whole('new')
  await makeCost(page)
  await tool(page, 'Cost by factory').getByRole('listitem').first().waitFor()
  await whole('cost')
  await shot('cost-top')
  await form(page).getByRole('button', { name: 'Save', exact: true }).click()
  await dialog(page).waitFor()
  await shot('plan')
  await dialog(page).getByRole('button', { name: 'Save it' }).click()
  await dialog(page).waitFor({ state: 'detached' })

  await makePods(page)
  await preview(page).getByLabel('Try it with').selectOption({ label: 'shop' })
  await shot('pods-ask')
  await preview(page).getByRole('button', { name: 'Look at it' }).click()
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  await tool(page, 'Pods').getByRole('listitem').first().waitFor()
  await whole('pods')
  await save(page)

  writePanel(bench, 'runs', runs)
  await goTo(page, 'tools')
  await page.getByRole('button', { name: 'Open Latest runs' }).waitFor()
  await whole('list')
  await goTo(page, 'tools/edit/runs')
  await tool(page, 'Latest runs').getByRole('row').nth(1).waitFor()
  await whole('table')
  await fill(page, 'Title', '')
  await fill(page, 'At most', '5000')
  await form(page).getByText('things are').waitFor()
  await whole('mistakes')
  await fill(page, 'Title', 'The latest runs')
  await fill(page, 'At most', '20')
  writePanel(bench, 'runs', runs.replace('limit: 50', 'limit: 30'))
  await page.waitForTimeout(600)
  await form(page).getByRole('button', { name: 'Save', exact: true }).click()
  await form(page).getByRole('alert').waitFor()
  await form(page).getByRole('alert').scrollIntoViewIfNeeded()
  await shot('conflict')

  await goTo(page, 'tools/edit/cost')
  await fill(page, 'Title', 'What each factory costs')
  await save(page)
  await goTo(page, 'tools/history/cost')
  await page
    .getByRole('button', { name: /^Go back to/ })
    .first()
    .waitFor()
  await shot('history')
  await page
    .getByRole('button', { name: /^Go back to/ })
    .first()
    .click()
  await dialog(page).waitFor()
  await shot('go-back')
  await page.keyboard.press('Escape')

  await goTo(page, 'tools')
  await page.getByRole('button', { name: 'Make your own copy of Run', exact: true }).click()
  await dialog(page).waitFor()
  await shot('copy')
  await dialog(page).getByRole('button', { name: 'Make the copy' }).click()
  await page.getByRole('button', { name: 'Back to the original of Run' }).click()
  await dialog(page).waitFor()
  await shot('back')
  await page.keyboard.press('Escape')
  await goTo(page, 'tools/journal')
  await shot('journal')
  await context.close()
  await bench.close()
}
