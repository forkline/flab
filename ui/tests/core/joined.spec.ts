/** A workspace whose panels reach the edges and that has no row above them (`joined: true`). */
import type { Page } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'

const workspace = `title: All day
joined: true
layout:
  columns:
    - panels: [{ id: items, tool: flab/work-list }]
    - panels: [{ id: talk, tool: flab/conversation }]
    - panels: [{ id: runs, tool: flab/run-list }]
`

async function open(page: Page, bench: Bench) {
  bench.write('flab/workspaces/day.yaml', workspace)
  await page.setViewportSize({ width: 1280, height: 800 })
  const { url } = await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#day', url).href)
  await expect(slot(page, 'Work items')).toBeVisible()
}

const box = async (page: Page, title: string) => {
  const found = await slot(page, title).boundingBox()
  if (!found) throw new Error(`${title} isn't there`)
  return { ...found, right: found.x + found.width, bottom: found.y + found.height }
}
const arrange = (page: Page) => page.getByRole('button', { name: 'Arrange', exact: true })
const menu = (page: Page) => page.getByRole('dialog')

test('a joined workspace has lines for frames, and its row is in the menus', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench)
  // Edge to edge, with a line between.
  const [items, talk] = [await box(page, 'Work items'), await box(page, 'Conversation')]
  expect(items.y).toBe(0)
  expect(items.bottom).toBe(800)
  expect(talk.x - items.right).toBe(1)
  expect((await box(page, 'Runs')).right).toBe(1280)
  // Its title is still the heading of the page.
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('All day')
  await expect(arrange(page)).toHaveCount(0)

  // What is open for now is kept or put back from any panel, with the keyboard.
  await command(page, 'Open Agents')
  await expect(slot(page, 'Agents')).toBeVisible()
  await slot(page, 'Work items').getByRole('button', { name: 'More about Work items' }).focus()
  await page.keyboard.press('Enter')
  await menu(page).getByRole('button', { name: 'Put back what was here' }).press('Enter')
  await expect(slot(page, 'Agents')).toHaveCount(0)

  // Arranging brings the row, and its end gives the keyboard back.
  await slot(page, 'Work items').getByRole('button', { name: 'More about Work items' }).click()
  await menu(page).getByRole('button', { name: 'Arrange this workspace' }).click()
  const bar = page.getByRole('group', { name: 'Arranging' })
  await expect(bar).toBeVisible()
  await bar.getByRole('button', { name: 'Done' }).click()
  await expect(bar).toHaveCount(0)
  await expect(slot(page, 'Runs')).toBeVisible()

  await resize(page, { width: 390, height: 844 })
  await expect(arrange(page)).toBeVisible()
})
