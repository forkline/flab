/** Pictures of the Work workspace and of the field for a new item, with a fake engine. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Page } from '@playwright/test'
import { command } from '../flab.ts'
import { approve, Bench } from './bench.ts'
import { add, choose, dayIn, item, openWork, press, row } from './work.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'work',
)
mkdirSync(folder, { recursive: true })
const browser = await chromium.launch({ channel: 'chromium' })
const only = process.env.THEMES?.split(',') ?? ['paper', 'night', 'ink', 'blueprint']

async function fill(bench: Bench) {
  const change = (id: string, ...what: string[]) => bench.flab('change', id, ...what)
  await add(bench, 'Read the notes about the new checkout')
  await change(await add(bench, 'New icons for the shop'), '--wait-for-person', 'Kim')
  await change(
    await add(bench, 'Renew the certificate', '--product', 'billing'),
    '--look-again',
    '2026-01-05',
  )
  await add(bench, 'Answer right: refunds need a reason', '--product', 'shop')
  const done = await add(bench, 'Answer right: round to the nearest cent', '--product', 'shop')
  await change(
    await add(
      bench,
      'The list of orders is slow\n\nIt takes **four seconds** with 2,000 orders.\n\n- Only on the first visit\n- Not on phones',
      '--product',
      'shop',
    ),
    '--next',
    'Measure it with a copy of the real orders',
    '--look-again',
    `${dayIn(1)} at 10:00`,
  )
  const { ref } = await bench.flab('run', '--work', done)
  await bench.waitFor(ref.id, 'waiting')
  await bench.flab('answer', ref.id, 'accept')
  await bench.waitFor(ref.id, 'succeeded')
}

for (const theme of only) {
  for (const [size, width, height] of [
    ['desktop', 1440, 900],
    ['phone', 390, 844],
  ] as const) {
    const bench = await Bench.create({ products: ['shop', 'billing'], reviewer: approve(1) })
    await fill(bench)
    await bench.serve(undefined, [])
    const page: Page = await browser.newPage({ viewport: { width, height } })
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const take = async (name: string) => {
      // Lets the last animation end. Nothing depends on it.
      await page.waitForTimeout(400)
      await page.screenshot({ path: join(folder, `${name}-${size}-${theme}.png`) })
    }
    const panel = (name: string) =>
      page.getByRole('group', { name: 'Panels' }).getByRole('button', { name, exact: true }).click()
    await openWork(page, bench)
    // On a phone, choosing one goes to it.
    if (size === 'phone') {
      await row(page, /The list of orders/).waitFor()
      await take('list')
      await row(page, /The list of orders/).click()
      await take('item')
    } else {
      await choose(page, /The list of orders/)
      await take('list')
    }
    await press(page, 'Change')
    await item(page).getByLabel('Next step').fill('Measure it on Monday')
    await take('change')
    await press(page, 'Don’t save')
    if (size === 'phone') await panel('Work items')
    await row(page, /round to the nearest/).click()
    await item(page).locator('summary').click()
    await take('succeeded')
    await command(page, 'New work item')
    await page.keyboard.type('Fix the rounding tomorrow at 10')
    await page.getByRole('dialog').getByText('Flab reads').waitFor()
    await take('new')
    await page.getByLabel('What is to be done?').fill('Fix the rounding tomorrow at 3')
    await page.getByRole('dialog').getByText('No date yet').waitFor()
    await take('new-unclear')
    await page.close()
    await bench.close()
  }
}
await browser.close()
