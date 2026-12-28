/** The setting that tells agents about `flab` blocks, against a real core. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { allowClipboard } from '../flab.ts'
import { expectReadable } from '../look.ts'
import { expect, test } from './base.ts'
import { goTo } from './forms.ts'

const short = readFileSync(
  join(import.meta.dirname, '../../../crates/flab-core/src/blocks/short.md'),
  'utf8',
).trimEnd()

test('visual answers are on until you untick them, and stay as you left them', async ({
  page,
  create,
  context,
}) => {
  await allowClipboard(context)
  const bench = await create()
  await bench.serve()
  await bench.open(page)
  await goTo(page, 'settings/engines')
  const settings = page.getByRole('region', { name: 'Agents' })
  const box = settings.getByRole('checkbox', { name: 'Charts, plans and forms in answers' })
  await expect(box).toBeChecked()
  await expect(box).toHaveAccessibleDescription('Counts from the next start of an engine.')
  await settings.getByText('More options').click()
  await expectReadable(page)

  // The clipboard gets the instruction and nothing else.
  await settings.getByRole('button', { name: 'Copy the instruction' }).click()
  await expect(settings.getByRole('status').filter({ hasText: 'Copied.' })).toBeVisible()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(short)

  await box.uncheck()
  await expect(box).toBeEnabled()
  await expect(async () => {
    const choices = readFileSync(join(bench.data, 'choices.json'), 'utf8')
    expect(JSON.parse(choices)).toEqual({ tell_agents_about_blocks: false })
  }).toPass()
  await page.reload()
  await goTo(page, 'settings/engines')
  await expect(box).not.toBeChecked()
  await box.check()
  await expect(box).toBeEnabled()
  await page.reload()
  await goTo(page, 'settings/engines')
  await expect(box).toBeChecked()
})

test('on a phone, Settings can be left from wherever you are in it', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await page.setViewportSize({ width: 390, height: 700 })
  await bench.open(page)
  await goTo(page, 'settings/engines')
  const agents = page.getByRole('region', { name: 'Agents' })
  await agents.getByText('More options').click()
  // The navigation stays where it is, however far down you are.
  const today = page.getByRole('link', { name: 'Today', exact: true })
  for (const top of [0, 300, 100_000]) {
    await page.locator('main').evaluate((main, top) => main.scrollTo(0, top), top)
    await expect(today).toBeInViewport({ ratio: 1 })
  }
  await today.click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
})
