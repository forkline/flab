/** Pictures of the Factories workspace and of the control room, with a fake engine. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Page } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { approve, Bench, write } from './bench.ts'
import { bigFactory, workers } from './big-factory.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'factories',
)
mkdirSync(folder, { recursive: true })
const browser = await chromium.launch({ channel: 'chromium' })
const only = process.env.THEMES?.split(',') ?? ['paper', 'night', 'ink', 'blueprint']
const sizes = [
  ['desktop', 1440, 900],
  ['phone', 390, 844],
] as const

async function fill(bench: Bench) {
  bench.write('flab/factories/big/factory.yaml', bigFactory())
  for (const [name, text] of workers) bench.write(`flab/factories/big/workers/${name}.md`, text)
  bench.commit('flab')
  const done = await bench.start('Answer right: round to the nearest cent')
  await bench.waitFor(done, 'waiting')
  await bench.flab('answer', done, 'reject')
  await bench.waitFor(done, 'waiting')
}

for (const theme of only) {
  for (const [size, width, height] of sizes) {
    const bench = await Bench.create({
      builder: [[write('right')], [write('right again')], [Bench.until('go'), { say: 'Working.' }]],
      reviewer: approve(4),
    })
    await fill(bench)
    await bench.serve(undefined, [])
    const page: Page = await browser.newPage({ viewport: { width, height } })
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const take = async (name: string) => {
      // Lets the last animation end. Nothing depends on it.
      await page.waitForTimeout(600)
      await page.screenshot({ path: join(folder, `${name}-${size}-${theme}.png`) })
    }
    const panel = async (name: string) => {
      if (size === 'phone') {
        await page
          .getByRole('group', { name: 'Panels' })
          .getByRole('button', { name, exact: true })
          .click()
      }
    }
    const list = tool(page, 'Factories')
    const drawing = tool(page, 'Drawing')
    const file = tool(page, 'File')
    await bench.openToday(page)
    await command(page, 'Go to Factories')
    await panel('Factories')
    await list.getByRole('button', { name: /^feature/ }).click()
    await panel('Drawing')
    await drawing.getByRole('button', { name: /^review/ }).click()
    await take('small')
    await panel('File')
    await take('small-file')
    // A mistake, while typing.
    const field = file.getByRole('textbox')
    await field.click()
    await field.press('Control+End')
    await field.pressSequentially('  docs: { worker: writer, next: nowhere }\n', { delay: 5 })
    await file
      .getByRole('button', { name: /writer/ })
      .first()
      .waitFor()
    await take('mistake')
    await file.getByRole('button', { name: 'Throw away draft' }).click()
    await panel('Drawing')
    await drawing.getByLabel('Run').selectOption({ index: 1 })
    await drawing.getByText(/Waiting for you/).waitFor()
    await take('run')
    await panel('Factories')
    await list.getByRole('button', { name: /^big/ }).click()
    await panel('Drawing')
    await drawing.getByRole('button', { name: /^plan/ }).waitFor()
    await take('big')
    await drawing.getByRole('button', { name: /^smoke/i }).scrollIntoViewIfNeeded()
    await take('big-middle')

    // The control room, with one run that works and one that waits.
    await bench.start('Answer right: refunds need a reason')
    await command(page, 'Go to Runs')
    await panel('Runs')
    await take('runs-list')
    // Choosing one goes to it on a phone, so this clicks once and doesn't look back.
    const choose = async (name: RegExp) => {
      await panel('Runs')
      await tool(page, 'Runs').getByRole('button', { name }).click()
      await panel('Run')
    }
    await choose(/round to the nearest/)
    await take('runs-viewer')
    await choose(/refunds need/)
    await take('runs-live')
    bench.let('go')
    await page.close()
    await bench.close()
    console.log(`${theme} ${size}`)
  }
}
await browser.close()
