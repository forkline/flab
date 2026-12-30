/** Arranging on a phone, which is a list, and arranged workspaces at 390 px. */
import type { Page } from '@playwright/test'
import { resize, slot, tool } from '../flab.ts'
import { fits, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, saved, test } from './base.ts'

const workspace = `title: X
layout:
  columns:
    - panels:
        - { id: list, tool: flab/run-list }
    - panels:
        - { id: run, tool: flab/run-viewer, inputs: { run: { follow: list.run } } }
    - panels:
        - { id: work, tool: flab/work-list }
`

const large = { width: 1440, height: 900 }
const small = { width: 390, height: 844 }

async function open(page: Page, bench: Bench, name: string) {
  const { url } = await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL(`/#${name}`, url).href)
}

const bar = (page: Page) => page.getByRole('group', { name: 'Arranging' })
const said = (page: Page) => page.locator('main .workspace:visible p.said')
const rows = (page: Page) =>
  page.getByRole('list', { name: 'Panels, in the order on a phone' }).getByRole('listitem')
const tabs = (page: Page) =>
  page.getByRole('group', { name: 'Panels', exact: true }).locator('button[aria-pressed]')

/** Across the screen. Below the heading there is a line about yours now, which takes a little. */
async function places(page: Page, names: string[]) {
  const all = []
  for (const name of names) {
    const box = await slot(page, name).boundingBox()
    all.push(box && [Math.round(box.x), Math.round(box.width)])
  }
  return all
}

test('a phone changes only its own order, and the large screen is the same afterwards', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', workspace)
  await page.setViewportSize(large)
  await open(page, bench, 'x')
  const names = ['Runs', 'Run', 'Work items']
  for (const name of names) await expect(tool(page, name).locator('body')).toBeVisible()
  const before = await places(page, names)

  await resize(page, small)
  for (const name of names) {
    await tool(page, name)
      .locator('body')
      .evaluate((body) => {
        body.dataset.count = '1'
      })
  }
  await page.getByRole('button', { name: 'Arrange', exact: true }).click()
  await expect(rows(page)).toHaveText([/^Runs/, /^Run follows “Runs”/, /^Work items/])
  await expect(bar(page).getByRole('button', { name: 'Connections' })).toHaveCount(0)
  expect(await lowControls(page)).toEqual([])
  expect(await sticksOut(page)).toEqual(fits)

  await page.getByRole('button', { name: 'Move Work items up' }).click()
  await expect(said(page)).toHaveText('“Work items” is now 2 of 3 on a phone.')
  await page.getByRole('button', { name: 'Move Work items up' }).press('Enter')
  await expect(rows(page)).toHaveText([/^Work items/, /^Runs/, /^Run follows “Runs”/])

  // Adding and removing are for every screen, and it says so.
  await expect(page.getByText('Adding and removing count on every screen.')).toBeVisible()
  await page.getByRole('button', { name: 'More about Run', exact: true }).click()
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByLabel('Where')).toHaveCount(0)
  await expect(dialog.getByRole('button', { name: 'Wider' })).toHaveCount(0)
  expect(await lowControls(page)).toEqual([])
  await dialog.getByRole('button', { name: 'Close' }).click()
  await bar(page).getByRole('button', { name: 'Done' }).click()

  await expect(tabs(page)).toHaveText(['Work items', 'Runs', 'Run'])
  for (const name of names) {
    await expect(tool(page, name).locator('body')).toHaveAttribute('data-count', '1')
  }
  await resize(page, large)
  await expect.poll(() => places(page, names)).toEqual(before)
  await page.reload()
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect.poll(() => places(page, names)).toEqual(before)
})

test('what was arranged on a large screen is all there at 390 px', async ({ page, create }) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', workspace)
  await page.setViewportSize(large)
  await open(page, bench, 'x')
  await page.getByRole('button', { name: 'Arrange', exact: true }).click()
  await page.getByRole('button', { name: 'Run', exact: true }).focus()
  await page.keyboard.press('Shift+ArrowLeft')
  await page.getByRole('button', { name: 'Place Work items' }).focus()
  await page.keyboard.press('Enter')
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Where').selectOption({ label: 'As a tab with' })
  await dialog.getByLabel('Panel').selectOption({ label: 'Runs' })
  await dialog.getByRole('button', { name: 'Move', exact: true }).click()
  await bar(page).getByRole('button', { name: 'Done' }).click()

  await resize(page, small)
  await saved(page)
  await page.reload()
  await expect(tabs(page)).toHaveCount(3)
  for (const name of ['Runs', 'Run', 'Work items']) {
    await tabs(page).getByText(name, { exact: true }).click()
    await expect(slot(page, name)).toBeInViewport()
  }
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
})

test('Today, which flows, is arranged too, on both screens', async ({ page, create }) => {
  const bench = await create()
  await page.setViewportSize(large)
  await open(page, bench, 'today')
  const needs = slot(page, 'Needs you')
  await expect(needs).toBeVisible()
  await page.locator('main .workspace:visible').getByRole('button', { name: 'Arrange' }).click()
  await page.getByRole('button', { name: 'Needs you', exact: true }).focus()
  await page.keyboard.press('Shift+ArrowRight')
  await expect(said(page)).toContainText('“Needs you” is now in column 2 of 2')
  // Its panels are as high as what they show.
  await page.keyboard.press('Alt+ArrowDown')
  await expect(said(page)).toHaveText('On this page a panel is as high as what it shows.')
  await bar(page).getByRole('button', { name: 'Done' }).click()
  await resize(page, small)
  await expect(needs).toBeVisible()
  expect(await sticksOut(page)).toEqual(fits)
})
