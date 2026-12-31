/** Flab's own Work: the list, the conversation, and one place for what one looks at. And Today's order. */
import type { Page } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import { field, openTalk } from './talking.ts'
import { doYours, yours, yoursMenu } from './yours.ts'

const list = (page: Page) => slot(page, 'Conversations')
const tabs = (page: Page) =>
  page.getByRole('group', { name: 'Panels here', exact: true }).getByRole('button')
const nav = (page: Page) => page.getByRole('navigation', { name: 'Workspaces' })

async function box(page: Page, name: string) {
  const one = await slot(page, name).boundingBox()
  if (!one) throw new Error(`${name} isn't seen`)
  return { left: one.x, right: one.x + one.width, width: one.width, top: one.y }
}

/** One conversation, so that the list is there, in Work. */
async function work(page: Page, bench: Bench, width: number) {
  await page.setViewportSize({ width, height: 900 })
  await bench.talk('An answer')
  await bench.serve()
  await openTalk(page, bench)
  await expect(list(page)).toBeVisible()
}

test('the list is at the left, and what you open has one place at the right', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await work(page, bench, 1440)
  // The bar is the narrow one here, and only here.
  await expect.poll(async () => (await nav(page).boundingBox())?.width).toBeLessThan(100)
  const [first, talking] = [await box(page, 'Conversations'), await box(page, 'Conversation')]
  expect(first.right).toBeLessThanOrEqual(talking.left)
  expect(talking.right).toBeGreaterThan(1400)

  await command(page, 'Open Runs')
  await expect(slot(page, 'Runs')).toBeVisible()
  const beside = await box(page, 'Runs')
  const [left, middle] = [await box(page, 'Conversations'), await box(page, 'Conversation')]
  expect(left.width).toBeGreaterThan(220)
  expect(left.right).toBeLessThanOrEqual(middle.left)
  expect(middle.right).toBeLessThanOrEqual(beside.left)
  expect(Math.abs(middle.width - beside.width)).toBeLessThan(3)

  // The next one comes to the same place, and nothing else gets narrower.
  await command(page, 'Open Agents')
  await expect(slot(page, 'Agents')).toBeVisible()
  await expect(slot(page, 'Runs')).toBeHidden()
  await expect(tabs(page)).toHaveCount(2)
  expect((await box(page, 'Conversation')).width).toBeCloseTo(middle.width, 0)

  // “Keep” keeps what one sees.
  const agents = await box(page, 'Agents')
  await page.getByRole('button', { name: 'Keep', exact: true }).click()
  await expect(yours(page)).toHaveText('Arranged by you')
  await expect
    .poll(async () => Math.abs((await box(page, 'Agents')).left - agents.left))
    .toBeLessThan(30)
  expect((await box(page, 'Conversations')).right).toBeLessThanOrEqual(
    (await box(page, 'Conversation')).left,
  )

  await command(page, 'Go to Today')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
  await expect.poll(async () => (await nav(page).boundingBox())?.width).toBeGreaterThan(150)
})

test('in a narrow window the list gives way, and comes back', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await work(page, bench, 1024)
  await command(page, 'Open Runs')
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect(list(page)).toBeHidden()
  const [middle, beside] = [await box(page, 'Conversation'), await box(page, 'Runs')]
  expect(middle.width).toBeGreaterThan(400)
  expect(middle.right).toBeLessThanOrEqual(beside.left)
  expect(beside.right).toBeLessThanOrEqual(1024)

  // Who asks for the list by its name gets it.
  await command(page, 'Open Conversations')
  await expect(list(page)).toBeVisible()
  await expect(list(page)).toBeFocused()

  await slot(page, 'Runs').getByRole('button', { name: 'Close Runs' }).click()
  await expect(slot(page, 'Runs')).toHaveCount(0)
  await expect(list(page)).toBeVisible()

  // And with room for three columns, all are there.
  await command(page, 'Open Runs')
  await expect(slot(page, 'Runs')).toBeVisible()
  await resize(page, { width: 1440, height: 900 })
  await expect(list(page)).toBeVisible()
  await expect(slot(page, 'Runs')).toBeVisible()
})

test('the keyboard goes on in what came instead of the list', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await bench.flab('add', 'Move billing', '--as-is')
  await work(page, bench, 1024)
  const item = page
    .frameLocator('iframe[title="Work items"]')
    .getByRole('button', { name: /^Move billing/ })
  // Its list selects the first one by itself, and that takes nothing away.
  await expect(item).toHaveAttribute('aria-current', 'true')
  await page.waitForTimeout(500)
  await expect(list(page)).toBeVisible()
  await expect(slot(page, 'Work item')).toBeHidden()
  // Somebody goes there. What takes the keyboard from the field by itself doesn't keep it.
  await command(page, 'Open Work items')
  await expect(slot(page, 'Work items')).toBeFocused()
  await item.press('Enter')
  await expect(slot(page, 'Work item')).toBeVisible()
  await expect(slot(page, 'Work items')).toBeHidden()
  await expect(slot(page, 'Work item')).toBeFocused()
})

test('what somebody arranged, and where they put the bar, stays theirs', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  const panel = (id: string, tool: string) => ({ id, tool, height: 1, inputs: {} })
  bench.write(
    'home/data/flab/workspaces/work.json',
    JSON.stringify({
      turn: 1,
      yours: {
        base: 'before',
        columns: [
          { panels: [panel('talk', 'flab/conversation')] },
          { panels: [panel('talks', 'flab/conversations')] },
        ],
      },
    }),
  )
  await page.addInitScript(() => localStorage.setItem('navigation', 'side'))
  await work(page, bench, 1440)
  await expect.poll(async () => (await nav(page).boundingBox())?.width).toBeGreaterThan(150)
  const theirs = await box(page, 'Conversations')
  expect((await box(page, 'Conversation')).right).toBeLessThanOrEqual(theirs.left)
  // Nothing gives way in it either.
  await resize(page, { width: 1024, height: 900 })
  await command(page, 'Open Runs')
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect(list(page)).toBeVisible()

  // Flab's own one is different, which the button says.
  await page.getByRole('button', { name: 'Put back', exact: true }).click()
  await expect(yours(page)).toHaveText('Flab’s own one is different now')
  await yours(page).focus()
  await page.keyboard.press('Enter')
  await expect(yoursMenu(page)).toContainText('You see yours.')
  await page.keyboard.press('Escape')
  await expect(yours(page)).toBeFocused()
  await doYours(page, 'Back to Flab’s')
  await expect(yours(page)).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Arrange', exact: true })).toBeFocused()
  await expect
    .poll(async () => (await box(page, 'Conversations')).left)
    .toBeLessThan((await box(page, 'Conversation')).left)
  await expect(field(page)).toBeVisible()
})

for (const width of [1440, 390]) {
  test(`“Needs you” stands above “First steps” on Today, at ${width}`, async ({ page, create }) => {
    await page.setViewportSize({ width, height: 900 })
    const bench = await create()
    await bench.serve()
    await bench.openToday(page)
    const steps = page.getByRole('region', { name: 'First steps', exact: true })
    await expect(steps).toBeVisible()
    // On a phone, the panels of the other column come first.
    const next = width < 500 ? 'Agenda' : 'Now'
    // The page may still be getting its height from what the panels say.
    await expect(async () => {
      const [needs, below, after] = [
        await box(page, 'Needs you'),
        await steps.boundingBox(),
        await box(page, next),
      ]
      expect(below?.y).toBeGreaterThan(needs.top)
      expect(after.top).toBeGreaterThanOrEqual((below?.y ?? 0) + (below?.height ?? 0))
      expect(below?.x).toBeCloseTo(needs.left, 0)
      expect(below?.width).toBeCloseTo(needs.width, 0)
    }).toPass({ timeout: 10_000 })

    // Closing them leaves no hole.
    await steps.getByRole('button', { name: 'Don’t show this again' }).click()
    await expect(steps).toHaveCount(0)
    await expect
      .poll(async () => {
        const one = await slot(page, 'Needs you').boundingBox()
        return (await box(page, next)).top - ((one?.y ?? 0) + (one?.height ?? 0))
      })
      .toBeLessThan(40)
  })
}
