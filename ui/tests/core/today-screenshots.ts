/** Pictures of Today: a full day, an empty one, one with a broken source, and the draft. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { goToRuns } from '../flab.ts'
import { approve, Bench, write } from './bench.ts'
import { addTickets, breakGh, setTickets, ticket } from './tickets.ts'
import { allLoaded, asksFirst, openDraft, part, writeDay, writeItem } from './today.ts'
import { add, dayIn } from './work.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'today',
)
mkdirSync(folder, { recursive: true })
const browser = await chromium.launch({ channel: 'chromium' })
const themes = process.env.THEMES?.split(',') ?? ['paper', 'night', 'ink', 'blueprint']
const days = process.env.DAYS?.split(',') ?? ['full', 'empty', 'broken', 'draft']
const day = 86_400_000

const text = `Slept well.

# Agenda
09:30-09:45 Standup
11:00-12:00 Prices with Kim
15:30 Call the printer about receipts

# Tasks
- [ ] Ask Kim about the invoice
- [ ] Look at the new labels for parcels
- [x] Order paper
`

async function fill(bench: Bench) {
  const change = (id: string, ...what: string[]) => bench.flab('change', id, ...what)
  await add(bench, 'Read the notes about the new checkout', '--product', 'shop')
  await change(await add(bench, 'New icons for the shop'), '--wait-for-person', 'Kim')
  await change(
    await add(bench, 'Prices of the printer'),
    '--wait-for-person',
    'the printer',
    '--look-again',
    dayIn(3),
  )
  await change(await add(bench, 'Renew the certificate'), '--look-again', dayIn(-1))
  await change(await add(bench, 'Tell everybody about the new labels'), '--look-again', dayIn(0))
  await change(
    await add(bench, 'The list of orders is slow'),
    '--next',
    'Measure it with a copy of the real orders',
  )
  for (const [at, words] of ['A dark theme for receipts', 'Sort parcels by weight'].entries()) {
    writeItem(bench, `old-${at}`, words, Date.now() - 60 * day)
  }
  const run = async (words: string) => {
    const work = await add(bench, words, '--product', 'shop')
    const { ref } = await bench.flab('run', '--work', work)
    await bench.waitFor(ref.id, 'waiting')
    return { work, run: ref.id }
  }
  const done = await run('Round to the nearest cent')
  await bench.flab('answer', done.run, 'accept')
  await bench.waitFor(done.run, 'succeeded')
  await bench.flab('close', done.work)
  const other = await run('Say which address a parcel goes to')
  await bench.flab('answer', other.run, 'accept')
  await bench.waitFor(other.run, 'succeeded')
  await run('Refunds need a reason')
  await bench.talk('Why is the checkout slow on phones?')
}

const pictures: Record<string, (bench: Bench) => Promise<void>> = {
  async full(bench) {
    writeDay(bench, text)
    await fill(bench)
  },
  async empty(bench) {
    writeDay(bench, '# Agenda\n\n# Tasks\n')
  },
  async broken(bench) {
    writeDay(bench, text)
    addTickets(bench)
    setTickets(bench, [
      ticket(292, { title: 'Refunds need a reason', pulls: [{ number: 294, asked: ['ana'] }] }),
    ])
    await add(bench, 'Read the notes about the new checkout')
  },
  async draft(bench) {
    await fill(bench)
  },
}

for (const name of days) {
  for (const theme of themes) {
    for (const [size, width, height] of [
      ['desktop', 1440, 900],
      ['phone', 390, 844],
    ] as const) {
      const bench = await Bench.create({
        products: ['shop', 'billing'],
        builder: [[write('right')], [write('right')], [write('right')]],
        reviewer: approve(3),
        talk: [[...asksFirst('npm run measure -- --phone'), { say: 'It loads all orders.' }]],
      })
      await pictures[name]?.(bench)
      await bench.serve(undefined, [])
      const page = await browser.newPage({ viewport: { width, height } })
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      await bench.openToday(page)
      if (name === 'broken') {
        // Somebody allows the command, and later it goes wrong.
        await goToRuns(page)
        await page.goto(new URL('/#today', page.url()).href)
        const sources = page.getByRole('region', { name: 'Where the tickets come from' })
        await sources.getByRole('button', { name: /Look at the command/ }).click()
        breakGh(bench, 'error connecting to api.github.com')
        await page.getByRole('dialog').getByRole('button', { name: 'Allow', exact: true }).click()
        await part(page, 'needs').getByText('couldn’t ask').waitFor()
      }
      await allLoaded(page)
      if (name === 'draft') {
        const draft = await openDraft(page)
        await draft.evaluate((field) => field.scrollIntoView({ block: 'center' }))
      }
      // Lets the last animation end. Nothing depends on it.
      await page.waitForTimeout(600)
      await page.screenshot({ path: join(folder, `${name}-${size}-${theme}.png`) })
      if (name === 'full') {
        const all = await page.locator('main').evaluate((main) => {
          const inside = [...main.querySelectorAll('*')].map((one) => one.scrollHeight)
          return Math.max(main.scrollHeight, ...inside)
        })
        await page.setViewportSize({ width, height: Math.min(all + 200, 4_000) })
        await page.waitForTimeout(400)
        await page.screenshot({ path: join(folder, `${name}-whole-${size}-${theme}.png`) })
      }
      await page.close()
      await bench.close()
    }
  }
}
await browser.close()
