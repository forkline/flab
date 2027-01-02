/** What you arranged in a workspace, which counts before its file. */
import { existsSync, readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { command, selectRun, slot, title, tool } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import { doYours } from './yours.ts'

const file = (title: string, ...panels: string[]) =>
  `title: ${title}\nlayout:\n  columns:\n${panels.map((one) => `    - panels: [${one}]\n`).join('')}`
const list = '{ id: list, tool: flab/run-list }'
const run = '{ id: run, tool: flab/run-viewer, inputs: { run: { follow: list.run } } }'

async function open(page: Page, bench: Bench, name: string) {
  const { url } = await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL(`/#${name}`, url).href)
  return { address: url.replace('localhost', '127.0.0.1').replace(/\/$/, '') }
}

/** An arrangement with only one panel, as Flab keeps it. */
const kept = (turn: number, tool: string, base = 'before') =>
  JSON.stringify({
    turn,
    yours: { base, columns: [{ panels: [{ id: 'only', tool, height: 1, inputs: {} }] }] },
  })

const line = (page: Page) =>
  page.getByRole('status').filter({ hasText: /yours|arrange|different/i })

test('yours counts before the file, and going back can be undone', async ({ page, create }) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', file('X', list, run))
  bench.write('home/data/flab/workspaces/x.json', kept(3, 'flab/work-list'))
  await open(page, bench, 'x')
  await expect(slot(page, 'Work items')).toBeVisible()
  await expect(slot(page, 'Run')).toHaveCount(0)
  await expect(line(page)).toContainText('The file changed. You see yours.')
  await doYours(page, 'Show the difference')
  await expect(page.getByRole('dialog')).toContainText('1: Work items')
  await expect(page.getByRole('dialog')).toContainText('2: Run')
  await page.getByRole('dialog').getByRole('button', { name: 'Close' }).click()
  await doYours(page, 'Use the file')
  await expect(slot(page, 'Run')).toBeVisible()
  await line(page).getByRole('button', { name: 'Bring it back' }).click()
  await expect(slot(page, 'Work items')).toBeVisible()
})

test('that yours is put away is said until the next thing one does, and the menu has the way back', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('home/data/flab/workspaces/work.json', kept(1, 'flab/run-list'))
  await open(page, bench, 'work')
  await doYours(page, 'Back to Flab’s')
  await expect(line(page)).toContainText('Your arrangement is put away.')
  await page.keyboard.press('Control+k')
  await expect(line(page)).toHaveCount(0)
  await page.keyboard.press('Escape')
  await command(page, 'Bring back how you arranged it')
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect(slot(page, 'Conversation')).toHaveCount(0)
})

test('one of Flab’s own can be yours, without any file', async ({ page, create }) => {
  const bench = await create()
  bench.write('home/data/flab/workspaces/work.json', kept(1, 'flab/run-list'))
  await open(page, bench, 'work')
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect(slot(page, 'Conversation')).toHaveCount(0)
  await expect(line(page)).toContainText('Flab’s own one is different now.')
  await doYours(page, 'Back to Flab’s')
  await expect(slot(page, 'Conversation')).toBeVisible()
  await expect(slot(page, 'Runs')).toHaveCount(0)
})

test('a broken file of yours costs only yours, and isn’t lost', async ({ page, create }) => {
  const bench = await create()
  bench.write('home/data/flab/workspaces/work.json', '{ this is not it')
  bench.write(
    'home/data/flab/workspaces/runs.json',
    '{"turn": 2, "yours": {"from": "a newer Flab"}}',
  )
  await open(page, bench, 'work')
  await expect(line(page)).toContainText('can’t be read')
  await expect(slot(page, 'Conversation')).toBeVisible()
  await page
    .getByRole('navigation', { name: 'Workspaces' })
    .getByRole('link', { name: /Runs/ })
    .click()
  await expect(line(page)).toContainText('can’t be read')
  expect(readFileSync(bench.path('home/data/flab/workspaces/work.json'), 'utf8')).toContain(
    'this is not it',
  )
})

test('two tabs, and nobody but Flab’s page', async ({ page, create }) => {
  const bench = await create()
  bench.write('home/data/flab/workspaces/work.json', kept(1, 'flab/run-list'))
  const { address } = await open(page, bench, 'work')
  await expect(slot(page, 'Runs')).toBeVisible()
  // Another tab is faster, right before this one is heard.
  await page.route('**/api/workspaces/work/arrange', async (route) => {
    bench.write('home/data/flab/workspaces/work.json', kept(2, 'flab/factory-list'))
    await route.continue()
  })
  await doYours(page, 'Back to Flab’s')
  await expect(page.getByText('Another tab arranged this workspace first.')).toBeVisible()
  expect(readFileSync(bench.path('home/data/flab/workspaces/work.json'), 'utf8')).toContain(
    'factory-list',
  )

  const token = readFileSync(`${bench.data}/token`, 'utf8').trim()
  const answer = await fetch(`${address}/api/workspaces/work/arrange`, {
    method: 'POST',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: JSON.stringify({ seen: 2 }),
  })
  expect(answer.status).toBe(403)
  expect(existsSync(bench.path('home/data/flab/workspaces/work.json'))).toBe(true)
})

const tabs = (page: Page) => page.getByRole('group', { name: 'Panels here' }).getByRole('button')
const forNow = (page: Page) => page.getByRole('group', { name: 'Changed for now' })

/** Leaves something in a frame, which is gone if the frame loads again. */
const mark = (page: Page, name: string) =>
  tool(page, name)
    .locator('body')
    .evaluate((body) => {
      body.dataset.mark = 'still here'
    })
const marked = (page: Page, name: string) =>
  expect(tool(page, name).locator('body')).toHaveAttribute('data-mark', 'still here')

test('what you opened, closed and pinned is there after a reload, until you put it back', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', file('X', list, run))
  await open(page, bench, 'x')
  await bench.start()
  await selectRun(page, /Answer right/)
  await expect(forNow(page)).toHaveCount(0)
  await slot(page, 'Run').getByRole('button', { name: 'Pin' }).click()
  await command(page, 'Open Work items')
  await expect(forNow(page)).toBeVisible()
  await page.reload()
  await expect(slot(page, 'Run').getByRole('button', { name: 'Pinned' })).toBeVisible()
  await slot(page, 'Runs').getByRole('button', { name: 'Close Runs' }).click()
  await page.reload()
  await expect(slot(page, 'Work items')).toBeVisible()
  await expect(slot(page, 'Runs')).toHaveCount(0)
  await expect(title(page)).toHaveText('Answer right')

  // The file loses the panel that was pinned, and the rest of what you did stays.
  bench.write('flab/workspaces/x.yaml', file('X', list))
  await expect(slot(page, 'Run')).toHaveCount(0)
  await expect(slot(page, 'Work items')).toBeVisible()
  await page.reload()
  await expect(slot(page, 'Work items')).toBeVisible()

  await forNow(page).getByRole('button', { name: 'Put back' }).click()
  await expect(slot(page, 'Work items')).toHaveCount(0)
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect(forNow(page)).toHaveCount(0)
})

test('Keep makes it yours without loading a panel again, and it’s there in another tab', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench, 'runs')
  await bench.start()
  await selectRun(page, /Answer right/)
  await command(page, 'Open Work items')
  await slot(page, 'Run').getByRole('button', { name: 'Close Run' }).click()
  await mark(page, 'Runs')
  await mark(page, 'Work items')
  await forNow(page).getByRole('button', { name: 'Keep' }).click()
  await expect(line(page)).toContainText('Arranged only on this computer.')
  await expect(forNow(page)).toHaveCount(0)
  await marked(page, 'Runs')
  await marked(page, 'Work items')
  const other = await page.context().newPage()
  await other.goto(page.url())
  await expect(slot(other, 'Work items')).toBeVisible()
  await expect(slot(other, 'Run')).toHaveCount(0)
  await doYours(other, 'Back to Flab’s')
  await expect(slot(other, 'Run')).toBeVisible()
  // This tab hears of it, and what stays isn't loaded again.
  await expect(slot(page, 'Run')).toBeVisible()
  await marked(page, 'Runs')
})

test('what you open comes where the detail is, and the list stays in sight', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create()
  bench.write('flab/products/shop/notes/round-once.md', 'Round once, at the total.\n')
  bench.write('flab/products/shop/notes/money.md', 'Amounts are integers.\n')
  await bench.flab('add', 'Move billing', '--as-is')
  await open(page, bench, 'work')
  await tool(page, 'Work items')
    .getByRole('button', { name: /^Move billing/ })
    .click()
  const notes = tool(page, 'Product notes')
  await mark(page, 'Work item')
  await notes.getByRole('button', { name: /money/i }).click()
  await expect(slot(page, 'Product note')).toBeVisible()
  await expect(tabs(page)).toHaveCount(2)
  await expect(slot(page, 'Work item')).toBeHidden()
  await expect(slot(page, 'Product notes')).toBeInViewport({ ratio: 1 })
  await expect(slot(page, 'Work items')).toBeInViewport({ ratio: 1 })
  // Another one is shown in the same place.
  await notes.getByRole('button', { name: /round/i }).click()
  await expect(tool(page, 'Product note').getByText('Round once, at the total.')).toBeVisible()
  await expect(page.locator('iframe[title="Product note"]')).toHaveCount(1)
  await tabs(page).first().click()
  await expect(slot(page, 'Work item')).toBeVisible()
  await marked(page, 'Work item')
  // Flab opened it by itself, so nothing was changed for now.
  await expect(forNow(page)).toHaveCount(0)
})

test('opening what is open goes to it, and another one only if you ask for one', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', file('X', list, run))
  await open(page, bench, 'x')
  await bench.start()
  await command(page, 'Open Work items')
  await expect(slot(page, 'Work items')).toBeVisible()
  await page.reload()
  await command(page, 'Open Work items')
  await expect(slot(page, 'Work items')).toBeFocused()
  await expect(slot(page, 'Work items')).toHaveCount(1)
  // Also one that the file has.
  await command(page, 'Open Runs')
  await expect(slot(page, 'Runs')).toBeFocused()
  await expect(slot(page, 'Runs')).toHaveCount(1)
  await command(page, 'Another Work items')
  await expect(slot(page, 'Work items')).toHaveCount(2)
})
