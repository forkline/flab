/** The setting that tells agents about `flab` blocks, against a real core. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { command } from '../flab.ts'
import { expectReadable } from '../look.ts'
import { expect, test } from './base.ts'

const short = readFileSync(
  join(import.meta.dirname, '../../../crates/flab-core/src/blocks/short.md'),
  'utf8',
).trimEnd()

test('visual answers are on until you untick them, and stay as you left them', async ({
  page,
  create,
  context,
}) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  const bench = await create()
  await bench.serve()
  await bench.open(page)
  await command(page, 'Settings')
  const settings = page.getByRole('dialog', { name: 'Settings' })
  const box = settings.getByRole('checkbox', { name: 'Visual answers' })
  await expect(box).toBeChecked()
  await expect(box).toHaveAccessibleDescription('Agents can answer with charts, plans and forms.')
  await expect(settings.getByText('Runs aren’t told.')).toBeHidden()
  await settings.getByText('More', { exact: true }).click()
  await expect(settings.getByText('Runs aren’t told.')).toBeVisible()
  await expectReadable(page)

  // The clipboard gets the instruction and nothing else.
  await settings
    .getByRole('button', { name: 'Copy the instruction for a foreman elsewhere' })
    .click()
  await expect(settings.getByRole('status')).toHaveText('Copied.')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(short)

  await box.uncheck()
  await expect(box).toBeEnabled()
  await expect(async () => {
    const choices = readFileSync(join(bench.data, 'choices.json'), 'utf8')
    expect(JSON.parse(choices)).toEqual({ tell_agents_about_blocks: false })
  }).toPass()
  await page.reload()
  await command(page, 'Settings')
  await expect(box).not.toBeChecked()
  await box.check()
  await expect(box).toBeEnabled()
  await page.reload()
  await command(page, 'Settings')
  await expect(box).toBeChecked()
})

test('on a phone, Settings can be closed from wherever you are in it', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await page.setViewportSize({ width: 390, height: 700 })
  await bench.open(page)
  await command(page, 'Settings')
  const settings = page.getByRole('dialog', { name: 'Settings' })
  const close = settings.getByRole('button', { name: 'Close' })
  await settings.getByText('More', { exact: true }).click()
  for (const top of [0, 300, 100_000]) {
    await settings.evaluate((dialog, top) => dialog.scrollTo(0, top), top)
    await expect(close).toBeInViewport({ ratio: 1 })
  }
  await settings.evaluate((dialog) => dialog.scrollTo(0, 0))
  await close.click()
  await expect(settings).toBeHidden()
})
