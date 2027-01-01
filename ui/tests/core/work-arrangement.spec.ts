/** Flab's own Work: the list, the conversation, and one place for what one looks at. And Today's order. */
import type { Page } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import { asks, field, openTalk, rowOf } from './talking.ts'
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

const items = ['Move billing', 'Answer the letter'] as const
const inList = (page: Page, title: string) =>
  page
    .frameLocator('iframe[title="Work items"]')
    .getByRole('button', { name: new RegExp(`^${title}`) })
const detail = (page: Page) =>
  page.frameLocator('iframe[title="Work item"]').locator('h2.panel-title')

/** The item that the list selected by itself and the detail shows, and the one that it doesn't. */
async function shownFirst(page: Page) {
  await expect(detail(page)).toHaveText(/^(Move billing|Answer the letter)$/)
  // In a narrow window it is there and not seen.
  const was = (await detail(page).textContent())?.trim()
  return was === items[0] ? { was: items[0], other: items[1] } : { was: items[1], other: items[0] }
}

test('a list that was closed comes back to its place, and leads to the detail', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  for (const title of items) await bench.flab('add', title, '--as-is')
  await work(page, bench, 1440)
  const { was, other } = await shownFirst(page)
  await slot(page, 'Work items').getByRole('button', { name: 'Close Work items' }).click()
  await expect(slot(page, 'Work items')).toHaveCount(0)

  await command(page, 'Open Work items')
  await expect(slot(page, 'Work items')).toBeVisible()
  const isAtLeft = async () =>
    (await box(page, 'Work items')).right <= (await box(page, 'Conversation')).left
  expect(await isAtLeft()).toBe(true)
  await expect(tabs(page)).toHaveCount(0)
  await expect(slot(page, 'Work item')).toBeVisible()

  // It has the one selected that is shown, and the detail goes on with what is pressed there.
  await expect(inList(page, was)).toHaveAttribute('aria-current', 'true')
  await expect(detail(page)).toHaveText(was)
  await inList(page, other).click()
  await expect(detail(page)).toHaveText(other)

  await page.getByRole('button', { name: 'Keep', exact: true }).click()
  await expect(yours(page)).toHaveText('Arranged by you')
  await expect.poll(isAtLeft).toBe(true)
  await expect(slot(page, 'Work items')).toHaveCount(1)
})

test('in a narrow window, a press in a list that was closed and opened shows the detail', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  for (const title of items) await bench.flab('add', title, '--as-is')
  await work(page, bench, 1024)
  const { was, other } = await shownFirst(page)
  await slot(page, 'Work items').getByRole('button', { name: 'Close Work items' }).click()
  await expect(slot(page, 'Work items')).toHaveCount(0)
  await command(page, 'Open Work items')
  await expect(inList(page, was)).toHaveAttribute('aria-current', 'true')
  await expect(slot(page, 'Work item')).toBeHidden()
  await inList(page, other).click()
  await expect(slot(page, 'Work item')).toBeVisible()
  await expect(detail(page)).toHaveText(other)
  await expect(slot(page, 'Work items')).toBeHidden()
})

test('a list that “Put back” brings leads to the detail too', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  for (const title of items) await bench.flab('add', title, '--as-is')
  await work(page, bench, 1440)
  const { was, other } = await shownFirst(page)
  await slot(page, 'Work items').getByRole('button', { name: 'Close Work items' }).click()
  await expect(slot(page, 'Work items')).toHaveCount(0)
  await page.getByRole('button', { name: 'Put back', exact: true }).click()
  await expect(inList(page, was)).toHaveAttribute('aria-current', 'true')
  await inList(page, other).click()
  await expect(detail(page)).toHaveText(other)
})

test('what somebody pinned stays when its list is closed and opened again', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  for (const title of items) await bench.flab('add', title, '--as-is')
  await work(page, bench, 1440)
  const { was, other } = await shownFirst(page)
  await slot(page, 'Work item').getByRole('button', { name: 'Pin', exact: true }).click()
  await slot(page, 'Work items').getByRole('button', { name: 'Close Work items' }).click()
  await expect(slot(page, 'Work items')).toHaveCount(0)
  await command(page, 'Open Work items')
  await inList(page, other).click()
  await expect(inList(page, other)).toHaveAttribute('aria-current', 'true')
  await page.waitForTimeout(300)
  await expect(detail(page)).toHaveText(was)
  // And “Pinned” lets go of it, to the list that is there now.
  await slot(page, 'Work item').getByRole('button', { name: 'Pinned', exact: true }).click()
  await expect(detail(page)).toHaveText(other)
})

test('nothing in the list sticks out of the corners of its panel', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await work(page, bench, 1440)
  const box = await list(page).boundingBox()
  if (!box) throw new Error("The list isn't seen")
  const { x, y, width, height } = box
  const [right, bottom] = [x + width - 4, y + height - 4]
  const places = [
    [x, y],
    [right, y],
    [x, bottom],
    [right, bottom],
    [x + width / 2, bottom - 2],
  ] as const
  const pictures = async () => {
    const all: string[] = []
    for (const [x, y] of places) {
      const clip = { x: Math.round(x), y: Math.round(y), width: 4, height: 4 }
      all.push((await page.screenshot({ animations: 'disabled', clip })).toString('base64'))
    }
    return all
  }
  // By what is painted, and not by `elementFromPoint`: for that, WebKit takes what scrolls in a
  // round clip as if the clip had square corners, although it paints round ones.
  const before = await pictures()
  await page.addStyleTag({
    content: '.listed, .listed > * { background: rgb(224, 0, 122) !important }',
  })
  const after = await pictures()
  const isColored = after.map((picture, at) => picture !== before[at])
  expect(isColored).toEqual([false, false, false, false, true])
})

/** Work with a work item, which its list selects by itself, and with two conversations that ask. */
async function busyWork(page: Page, bench: Bench, width: number) {
  await bench.flab('add', 'Move billing', '--as-is')
  await page.setViewportSize({ width, height: 900 })
  for (const title of ['The first', 'The second']) {
    const engine = bench.engine(title.replace(' ', '-'), [[asks('make'), 'answered']])
    bench.changeSettings({ engines: { opencode: engine } })
    await bench.talk(title)
  }
  const states = async () =>
    (await bench.flab('conversations')).conversations.map(({ state }: { state: string }) => state)
  await expect.poll(states, { timeout: 20_000 }).toEqual(['asking', 'asking'])
  await bench.serve()
  await openTalk(page, bench)
  await rowOf(page, /^The first/).click()
  await expect(rowOf(page, /^The first/)).toHaveAttribute('aria-current', 'true')
  await itemIsThere(page)
}

/** The first work item came by itself. */
async function itemIsThere(page: Page) {
  await expect(
    page.frameLocator('iframe[title="Work items"]').getByRole('button', { name: /^Move billing/ }),
  ).toHaveAttribute('aria-current', 'true')
  await expect(page.locator('iframe[title="Work item"]')).toHaveCount(1)
}

test('who else needs you leads back to the list that gave way', async ({ page, create }) => {
  const bench = await create()
  await busyWork(page, bench, 1024)
  await command(page, 'Open Runs')
  await expect(list(page)).toBeHidden()
  await slot(page, 'Conversation').getByRole('button', { name: '1 more needs you' }).click()
  await expect(list(page)).toBeVisible()
  await expect(list(page)).toBeFocused()
  // The conversation stays the one that it was.
  await expect(rowOf(page, /^The first/)).toHaveAttribute('aria-current', 'true')
})

test('a list that somebody brought back stays until they open something', async ({
  page,
  create,
}) => {
  const bench = await create()
  await busyWork(page, bench, 1024)
  await command(page, 'Open Runs')
  await expect(list(page)).toBeHidden()
  await command(page, 'Open Conversations')
  await expect(list(page)).toBeVisible()
  // All three have room.
  expect((await box(page, 'Runs')).right).toBeLessThanOrEqual(1024)
  // One press for each that waits.
  for (const title of [/^The second/, /^The first/]) {
    await page.waitForTimeout(600)
    await rowOf(page, title).click()
    await expect(rowOf(page, title)).toHaveAttribute('aria-current', 'true')
    await expect(list(page)).toBeVisible()
  }
  await command(page, 'Open Agents')
  await expect(slot(page, 'Agents')).toBeVisible()
  await expect(list(page)).toBeHidden()
})

test('closing what is at the right gives the keyboard to what is seen', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await bench.flab('add', 'Move billing', '--as-is')
  await work(page, bench, 1024)
  await itemIsThere(page)
  const close = (name: string) =>
    slot(page, name)
      .getByRole('button', { name: `Close ${name}`, exact: true })
      .press('Enter')

  // The work item that nobody opened stays away.
  await command(page, 'Open Runs')
  await expect(slot(page, 'Runs')).toBeVisible()
  await close('Runs')
  await expect(slot(page, 'Runs')).toHaveCount(0)
  await expect(list(page)).toBeVisible()
  await expect(slot(page, 'Work item')).toBeHidden()
  await expect(slot(page, 'Conversation')).toBeFocused()

  // Of several, it is the one in front, and not the next in the page.
  await resize(page, { width: 1440, height: 900 })
  for (const name of ['Runs', 'Agents', 'Work item']) {
    await command(page, `Open ${name}`)
    await expect(slot(page, name)).toBeVisible()
  }
  await close('Work item')
  await expect(slot(page, 'Agents')).toBeVisible()
  await expect(slot(page, 'Agents')).toBeFocused()
})

test('closing a note leaves Work as it was before it was opened', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  bench.write('flab/products/shop/notes/money.md', 'Amounts are integers.\n')
  bench.commit('flab')
  await bench.flab('add', 'Move billing', '--as-is')
  await work(page, bench, 1024)
  await itemIsThere(page)
  await page
    .frameLocator('iframe[title="Product notes"]')
    .getByRole('button', { name: /money/ })
    .click()
  await expect(slot(page, 'Product note')).toBeVisible()
  await expect(list(page)).toBeHidden()

  await slot(page, 'Product note')
    .getByRole('button', { name: 'Close Product note', exact: true })
    .press('Enter')
  await expect(slot(page, 'Product note')).toHaveCount(0)
  await expect(list(page)).toBeVisible()
  await expect(slot(page, 'Work item')).toBeHidden()
  // In the list that it was chosen from.
  await expect(page.locator('iframe[title="Product notes"]')).toBeFocused()
})

test('the ring around “Arranged by you” is whole on a phone', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await work(page, bench, 1440)
  await command(page, 'Open Runs')
  await page.getByRole('button', { name: 'Keep', exact: true }).click()
  await expect(yours(page)).toBeVisible()
  // Runs is in front there, below the row with the button.
  await resize(page, { width: 390, height: 844 })
  await expect(slot(page, 'Runs')).toBeVisible()
  await page.getByRole('button', { name: 'Arrange', exact: true }).focus()
  await page.keyboard.press('Tab')
  await expect(yours(page)).toBeFocused()
  // How far the ring is within the row that cuts off what sticks out, at each side.
  const room = await yours(page).evaluate((button) => {
    const { outlineWidth, outlineOffset } = getComputedStyle(button)
    const ring = Number.parseFloat(outlineWidth) + Number.parseFloat(outlineOffset)
    const row = button.closest('fieldset')?.getBoundingClientRect()
    if (!row) throw new Error('it is in no row')
    const { left, right, top, bottom } = button.getBoundingClientRect()
    return {
      ring,
      least:
        Math.min(left - row.left, row.right - right, top - row.top, row.bottom - bottom) - ring,
    }
  })
  expect(room.ring).toBeGreaterThan(0)
  expect(room.least).toBeGreaterThanOrEqual(0)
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
    // On a phone, Today has an order of its own, in which the agenda is second.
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
