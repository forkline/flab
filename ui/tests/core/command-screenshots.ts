/** Every state of a tool's command, in Paper and Night, on a wide screen and on a phone. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { Bench } from './bench.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'commands',
)
mkdirSync(folder, { recursive: true })

const description = `kind: tool
title: Report
commands:
  report: { run: bash report.sh {since} --title={title}, files: [lib.sh], environment: [REPORT_KEY], seconds: 3 }
`
const report = `#!/bin/bash
# Prints one line for each day.
source ./lib.sh
for day in 1 2 3; do
  line "$1" "$day"
done
`
const code = `import { connect, table } from '@forkline/flab-tool'
const flab = await connect()
const button = document.body.appendChild(document.createElement('button'))
button.textContent = 'Make the report'
const place = document.body.appendChild(document.createElement('div'))
const rows = table(place, { label: 'Report', columns: ['line'] })
button.onclick = async () => {
  rows.loading()
  const answer = await flab.run('report', { since: '7d', title: 'Two words; $(id)' })
  if (answer.result !== 'done') return rows.fail('The report isn’t here.', answer.reason)
  rows.show(answer.output.trim().split('\\n').map((line) => ({ line })))
}
`

const browser = await chromium.launch({ channel: 'chromium' })
await Promise.all(
  [1440, 390].flatMap((width) => ['paper', 'night'].map((theme) => take(theme, width))),
)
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
    await page.waitForTimeout(350)
    const number = String(++count).padStart(2, '0')
    await page.screenshot({ path: join(folder, `${theme}-${width}-${number}-${what}.png`) })
  }

  const bench = await Bench.create()
  const write = (name: string, text: string) => bench.write(`flab/tools/report/${name}`, text)
  write('extension.yaml', description.replace(/run: (.*?), files/, 'run: "$1", files'))
  write('main.ts', code)
  write('report.sh', report)
  write('lib.sh', 'line() { echo "Day $2 since $1"; }\n')
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Report')
  const mine = slot(page, 'Report')
  const press = async () => {
    const button = tool(page, 'Report').getByRole('button', { name: 'Make the report' })
    await button.waitFor()
    await button.evaluate((button: HTMLElement) => button.click())
  }
  const answer = (name: string) => page.getByRole('button', { name, exact: true }).click()

  await press()
  await mine.getByRole('button', { name: 'Look at it' }).waitFor()
  await shot('asks')
  await mine.getByRole('button', { name: 'Look at it' }).click()
  await shot('question')
  await answer('Don’t allow')
  await tool(page, 'Report').getByText('You didn’t allow').waitFor()
  await shot('refused')

  await mine.getByRole('button', { name: 'Close Report' }).click()
  await command(page, 'Open Report')
  await press()
  await mine.getByRole('button', { name: 'Look at it' }).click()
  await answer('Allow')
  await tool(page, 'Report').getByText('Day 3').waitFor()
  await shot('done')
  await command(page, 'Go to Tools')
  await shot('listed')
  await command(page, 'Go to Runs')

  write('report.sh', report.replace('done\n', 'done\nsleep 10\n'))
  // The new version loads by itself.
  await tool(page, 'Report').getByText('Day 3').waitFor({ state: 'detached' })
  await press()
  await mine.getByRole('button', { name: 'See the change' }).waitFor()
  await shot('changed')
  await mine.getByRole('button', { name: 'See the change' }).click()
  await page.getByRole('dialog').locator('.row.added').waitFor()
  await shot('difference')
  await answer('Allow')
  await mine.getByRole('button', { name: 'Stop report' }).waitFor()
  await shot('running')
  await tool(page, 'Report').getByText('took longer than').waitFor()
  await shot('time-limit')
  await bench.close()
}
