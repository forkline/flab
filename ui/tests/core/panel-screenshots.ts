/** Panels in Paper and Night, on a wide screen and on a phone. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { chooseProduct, command, slot, tool } from '../flab.ts'
import { approve, Bench, write } from './bench.ts'
import { cost, fakeKubectl, perDay, pod, pods, runs, setPods, total, writePanel } from './panels.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'panels',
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
  const shot = async (title: string, what: string) => {
    await slot(page, title).scrollIntoViewIfNeeded()
    await page.waitForTimeout(350)
    await page.screenshot({ path: join(folder, `${theme}-${width}-${what}.png`) })
  }

  const bench = await Bench.create({
    products: ['shop', 'billing'],
    builder: [
      [{ cost: 0.25 }, write('right')],
      [{ cost: 0.5 }, write('right')],
      [write('right'), Bench.until('go')],
    ],
    reviewer: approve(3).map((turn) => [{ cost: 0.1 }, ...turn]),
  })
  fakeKubectl(bench)
  setPods(bench, pod('web-2', 'Pending'), pod('web-1', 'Running'), pod('worker-1', 'Failed'))
  for (const [name, yaml] of Object.entries({ cost, pods, runs, perDay, total })) {
    writePanel(bench, name, yaml)
  }
  await bench.serve(undefined, [])
  for (const title of ['Round the total once', 'Say hello in French']) {
    await bench.waitFor(await bench.start(title), 'waiting')
  }
  // One that is still at work, so what it cost isn't known.
  await bench.start('Sort the list by date')
  await page.goto(await bench.link())
  await page.getByRole('heading', { level: 1 }).waitFor()

  await command(page, 'Open Cost by factory')
  await tool(page, 'Cost by factory').getByText('with unknown cost').waitFor()
  await shot('Cost by factory', 'bars')
  await command(page, 'Open Latest runs')
  await tool(page, 'Latest runs').getByRole('row').nth(3).waitFor()
  await shot('Latest runs', 'table')
  await command(page, 'Open Runs per day')
  await tool(page, 'Runs per day').locator('svg').first().waitFor()
  await shot('Runs per day', 'line')
  await command(page, 'Open Cost this week')
  await tool(page, 'Cost this week').getByText('with unknown cost').waitFor()
  await shot('Cost this week', 'number')
  await command(page, 'Open Pods')
  await tool(page, 'Pods').getByText('Select a product.').waitFor()
  await shot('Pods', 'nothing-selected')
  await chooseProduct(page, 'shop')
  await slot(page, 'Pods').getByRole('button', { name: 'Look at it' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Allow', exact: true }).click()
  await tool(page, 'Pods').getByRole('button', { name: /web-1/ }).click()
  await shot('Pods', 'pods')
  bench.program('kubectl', 'echo "The connection to the server was refused" >&2; exit 1\n')
  await tool(page, 'Pods').getByRole('button', { name: 'Run again' }).click()
  await tool(page, 'Pods').getByRole('alert').waitFor()
  await shot('Pods', 'failed')
  writePanel(bench, 'cost', cost.replace('group: factory', 'group: factroy'))
  // A phone shows one panel at a time.
  const choice = page.getByRole('group', { name: 'Panels' })
  if (width < 760) await choice.getByText('Cost by factory', { exact: true }).first().click()
  await slot(page, 'Cost by factory').getByText('Did you mean').waitFor()
  await shot('Cost by factory', 'mistake')
  bench.let('go')
  await context.close()
  await bench.close()
}
