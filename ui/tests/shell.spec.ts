import { expect } from '@playwright/test'
import { command, openRaw, openRuns, run, selectRun, slot, title, tool } from './flab.ts'
import { test } from './pressing.ts'

test('the viewer follows the run list until it is pinned', async ({ page }) => {
  await openRuns(page)
  const heading = title(page)
  await expect(heading).toHaveText('Receipt total is one cent off')

  await selectRun(page, /Split the currency/)
  await expect(heading).toHaveText('Split the currency module by region')

  await slot(page, 'Run').getByRole('button', { name: 'Pin', exact: true }).click()
  await selectRun(page, /Update dependencies/)
  await expect(tool(page, 'Runs').locator('[aria-current]')).toContainText('Update dependencies')
  await expect(heading).toHaveText('Split the currency module by region')

  await slot(page, 'Run').getByRole('button', { name: 'Pinned' }).click()
  await expect(heading).toHaveText('Update dependencies')

  await slot(page, 'Runs').getByRole('button', { name: 'Close Runs' }).click()
  await expect(heading).toHaveText('Update dependencies')
})

test('answers for an old binding are dropped', async ({ page }) => {
  await openRuns(page, '?delay=300')
  await expect(tool(page, 'Runs').getByRole('button')).toHaveCount(3)
  const frame = await openRaw(page)
  await expect(tool(page, 'Raw').getByText('Raw tool')).toBeVisible()
  const old = await frame.evaluate((ref) => {
    const binding = window.start.inputs.run?.binding
    window.port.postMessage({ type: 'read', id: 900, binding, ref })
    return binding
  }, run('dependencies'))
  await selectRun(page, /Split the currency/)
  await expect
    .poll(() => frame.evaluate(() => window.received.map(({ type }) => type)))
    .toEqual(['input'])

  // A read for the old binding that is sent after the change gets nothing either.
  await frame.evaluate(
    ([binding, ref]) => window.port.postMessage({ type: 'read', id: 901, binding, ref }),
    [old, run('dependencies')] as const,
  )
  await page.waitForTimeout(700)
  expect(await frame.evaluate(() => window.received.map(({ type }) => type))).toEqual(['input'])
})

test('switching quickly ends on the last run', async ({ page }) => {
  await openRuns(page, '?delay=150')
  const list = tool(page, 'Runs').getByRole('button')
  await expect(list).toHaveCount(3)
  for (const index of [1, 2, 1, 0, 2]) await list.nth(index).click()
  const heading = title(page)
  await expect(heading).toHaveText('Update dependencies')
  await page.waitForTimeout(600)
  await expect(heading).toHaveText('Update dependencies')
})

test('the viewer shows stages, checks and unknown cost', async ({ page }) => {
  await openRuns(page)
  const viewer = tool(page, 'Run')
  await expect(viewer.getByRole('list', { name: 'Stages' }).getByRole('button')).toHaveText([
    /^build\s+builder\s+passed\s*2 visits/,
    /^review\s+reviewer\s+approved/,
    /^ship\s+Accept this change\?\s+waiting/,
  ])
  const visits = viewer.getByRole('group', { name: 'Every visit, in order' })
  await expect(visits.getByRole('button')).toHaveText(['build', 'build 2', 'review', 'ship'])
  await expect(viewer.getByText('$1.87')).toBeVisible()
  await visits.getByRole('button', { name: 'build', exact: true }).click()
  await expect(viewer.getByText('expected 1234 cents, got 1235')).toBeVisible()

  await selectRun(page, /Split the currency/)
  await expect(viewer.locator('.spending')).toContainText(/Cost\s*unknown/)
})

test('a tool can request an action, and Flab asks before a run is cancelled', async ({ page }) => {
  await openRuns(page)
  const cancel = tool(page, 'Run').getByRole('button', { name: 'Cancel run' })
  await cancel.click()
  await expect(page.getByRole('dialog')).toContainText('Receipt total is one cent off')
  await page.getByRole('button', { name: 'Keep it' }).click()
  await expect(cancel).toBeFocused()
  await expect(tool(page, 'Run').locator('.state')).toHaveText('waiting')

  await cancel.click()
  await page.getByRole('button', { name: 'Cancel the run' }).click()
  await expect(tool(page, 'Run').locator('.state')).toHaveText('cancelled')
  await expect(tool(page, 'Run').getByRole('button', { name: 'Cancel run' })).toHaveCount(0)
})

test('a tool gets its stored data back after a reload', async ({ page }) => {
  await openRuns(page)
  await selectRun(page, /Update dependencies/)
  await slot(page, 'Runs').getByRole('button', { name: 'Close Runs' }).click()
  await command(page, 'Open Runs')
  await expect(tool(page, 'Runs').locator('[aria-current]')).toContainText('Update dependencies')
})

test('a 50,000-line diff can be read with the keyboard', async ({ page }) => {
  await openRuns(page)
  const viewer = tool(page, 'Run')
  await selectRun(page, /Split the currency/)
  await expect(viewer.getByText('200 files')).toBeVisible()
  const diff = viewer.getByRole('region', { name: 'Diff' })
  await diff.focus()
  for (const key of ['n', 'n', 'n', 'p']) await page.keyboard.press(key)
  await expect(viewer.locator('nav [aria-current]')).toContainText('rates-2.ts')
  await page.keyboard.press('End')
  await expect(diff.getByText('convert49(', { exact: false }).last()).toBeInViewport()
  expect(await diff.locator('.row').count()).toBeLessThan(200)
})
