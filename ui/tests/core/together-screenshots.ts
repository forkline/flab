/** How tools work together, in Paper and Night, on a wide screen and on a phone. */
import { mkdirSync } from 'node:fs'
import { rename } from 'node:fs/promises'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { Bench } from './bench.ts'
import { writeTool } from './together.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'together',
)
mkdirSync(folder, { recursive: true })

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
  const dialog = page.getByRole('dialog')
  const more = (name: string) => page.getByRole('button', { name: `More about ${name}` })

  /** A phone shows one panel at a time. */
  const show = async (title: string) => {
    const choice = page.getByRole('group', { name: 'Panels' }).getByText(title, { exact: true })
    if (width < 760) await choice.first().click()
  }

  const bench = await Bench.create()
  writeTool(bench, 'writer')
  writeTool(bench, 'reader')
  writeTool(bench, 'mirror')
  await bench.serve(undefined, [])
  await bench.start('Round the total once')
  await page.goto(await bench.link())
  await page.getByRole('heading', { level: 1 }).waitFor()

  await command(page, 'Open Writer')
  const writer = tool(page, 'Writer')
  for (const text of [
    'Traffic doubled',
    'The certificate ends on Friday',
    'Ask about the refunds',
  ]) {
    await writer.getByLabel('New note').fill(text)
    await writer.getByRole('button', { name: 'Add' }).click()
    await writer.getByRole('listitem').filter({ hasText: text }).waitFor()
  }
  await writer.getByRole('button', { name: 'Traffic doubled' }).click()
  await command(page, 'Open Reader')
  const reader = tool(page, 'Reader')
  await reader.getByText('Note: Traffic doubled').waitFor()
  await show('Writer')
  await writer.getByRole('button', { name: 'Finish' }).click()
  await show('Reader')
  await reader.getByText('Heard 1').waitFor()
  await slot(page, 'Reader').scrollIntoViewIfNeeded()
  await shot('two-tools')

  await more('Reader').click()
  await dialog.waitFor()
  await shot('more')
  await page.keyboard.press('Escape')
  await reader.getByRole('button', { name: 'Pass on' }).click()
  await dialog.waitFor()
  await shot('another-tool-asks')
  await dialog.getByRole('button', { name: 'Pass on' }).click()
  await dialog.getByText('Allow “pass”?').waitFor()
  await shot('its-command')
  await dialog.getByRole('button', { name: 'Allow', exact: true }).click()
  await reader.getByText('done').waitFor()

  await more('Reader').click()
  await dialog.getByRole('button', { name: 'Send' }).click()
  await dialog.getByRole('button', { name: 'Allow', exact: true }).click()
  await page.getByText('Send: done').waitFor()
  await shot('done')
  await more('Reader').click()
  await dialog.getByRole('button', { name: 'Details' }).click()
  await dialog.getByText('What was asked for').waitFor()
  await shot('details')
  await page.keyboard.press('Escape')

  await command(page, 'Open Mirror')
  await command(page, 'Open Mirror')
  await more('Mirror').first().click()
  await dialog.waitFor()
  await shot('circle')
  await page.keyboard.press('Escape')

  await command(page, 'Go to Tools')
  const shared = page.getByRole('region', { name: 'Shared things' })
  await shared.getByRole('listitem').first().waitFor()
  await shared.scrollIntoViewIfNeeded()
  await shot('shared-things')
  await rename(bench.path('flab/tools/writer'), bench.path('elsewhere'))
  await shared.getByText('No tool here describes this kind.').waitFor()
  await shot('nobody-describes-it')
  await command(page, 'Go to Runs')
  await show('Writer')
  await page.getByText('The folder of this tool is gone').first().scrollIntoViewIfNeeded()
  await shot('gone')
  await context.close()
  await bench.close()
}
