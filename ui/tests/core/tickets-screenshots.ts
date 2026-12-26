/** Pictures of the board of tickets and of its connections, with a fake `gh`. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { Bench } from './bench.ts'
import { addTickets, addTracker, many, openTickets, setTickets } from './tickets.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'tickets',
)
mkdirSync(folder, { recursive: true })
const browser = await chromium.launch({ channel: 'chromium' })
for (const theme of ['paper', 'night', 'ink', 'blueprint']) {
  for (const [name, width, height] of [
    ['desktop', 1440, 900],
    ['phone', 390, 844],
  ] as const) {
    const bench = await Bench.create()
    addTickets(bench)
    setTickets(bench, many())
    addTracker(
      bench,
      'broken',
      'Old tracker',
      `echo '{"problem": "The server didn’t answer.", "todo": "Look at the address in the connection."}'\nexit 1\n`,
    )
    const page = await browser.newPage({ viewport: { width, height } })
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const board = await openTickets(page, bench, 'My work', 'Old tracker')
    // Alone in the workspace, where a board has room.
    for (const other of ['Runs', 'Run']) {
      const close = page.getByRole('button', { name: `Close ${other}`, exact: true })
      if (await close.isVisible()) await close.click()
    }
    const columns = board.getByRole('button', { name: 'Needs you 2' })
    if (name === 'phone') await columns.click()
    await tool(page, 'Tickets').getByText('The old way to sign in').first().click()
    await page.waitForTimeout(300)
    await page.screenshot({ path: join(folder, `tickets-${name}-${theme}.png`) })
    // The same ticket as a work item, with a run that asks something.
    await board.getByRole('button', { name: 'Make a work item' }).click()
    const make = page.getByRole('button', { name: 'Make the work item' })
    await make.waitFor()
    await page.waitForTimeout(300)
    await page.screenshot({ path: join(folder, `question-${name}-${theme}.png`) })
    await make.click()
    await board.getByRole('button', { name: 'Open the work item' }).waitFor()
    const [item] = (await bench.flab('work')).work
    await bench.flab('change', item.ref.id, '--product', 'shop')
    const { ref } = await bench.flab('run', '--work', item.ref.id)
    await bench.waitFor(ref.id, 'waiting')
    await board.getByText('A run asks you something').first().waitFor()
    await page.waitForTimeout(300)
    await page.screenshot({ path: join(folder, `work-${name}-${theme}.png`) })
    await command(page, 'Connections')
    const main = page.getByRole('main')
    await main.getByRole('link', { name: 'Change My work' }).waitFor()
    await page.screenshot({ path: join(folder, `connections-${name}-${theme}.png`) })
    await main.getByRole('link', { name: 'Forgejo', exact: true }).click()
    await main.getByLabel('Title').fill('Our forge')
    await main.getByLabel('Server').fill('https://code.example')
    await main.getByLabel('Repository or owner').fill('acme/shop')
    await page.screenshot({ path: join(folder, `form-${name}-${theme}.png`), fullPage: true })
    await main.getByRole('button', { name: 'Save' }).click()
    await page.getByRole('dialog').getByRole('button', { name: 'Save it' }).waitFor()
    await page.waitForTimeout(300)
    await page.screenshot({ path: join(folder, `plan-${name}-${theme}.png`) })
    await page.close()
    await bench.close()
  }
}
await browser.close()
