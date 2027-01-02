/** Arranging a workspace in words and with keys. The operations themselves have their own tests. */
import { readFileSync } from 'node:fs'
import type { Locator, Page } from '@playwright/test'
import { command, selectRun, slot, title, tool } from '../flab.ts'
import { type Bench, expect, saved, test } from './base.ts'
import { fakeKubectl, pods, setPods, writePanel } from './panels.ts'
import { doYours, yours, yoursMenu } from './yours.ts'

const file = (heading: string, ...columns: string[][]) =>
  `title: ${heading}\nlayout:\n  columns:\n${columns
    .map((panels) => `    - panels:\n${panels.map((one) => `        - ${one}\n`).join('')}`)
    .join('')}`
const list = '{ id: list, tool: flab/run-list }'
const run = '{ id: run, tool: flab/run-viewer, inputs: { run: { follow: list.run } } }'
const work = '{ id: work, tool: flab/work-list }'
const three = file('X', [list], [run], [work])

/** Opens the workspace `x`, which is called X. */
async function open(page: Page, bench: Bench) {
  await page.setViewportSize({ width: 1440, height: 900 })
  const { url } = await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#x', url).href)
  // The browser can have the address before the page shows what it names, as WebKit does. Until it
  // does, what is in front is Today, which has an "Arrange" of its own.
  await expect(heading(page)).toHaveText('X')
}

/** The page hears that the address is that of `x` only a moment after the browser has it. */
const followsLate = (page: Page) =>
  page.addInitScript(() =>
    window.addEventListener(
      'hashchange',
      (event) => {
        if (!event.isTrusted || location.hash !== '#x') return
        event.stopImmediatePropagation()
        setTimeout(() => window.dispatchEvent(new HashChangeEvent('hashchange')), 500)
      },
      true,
    ),
  )

const heading = (page: Page) => page.getByRole('heading', { level: 1 })
const bar = (page: Page) => page.getByRole('group', { name: 'Arranging' })
const press = (page: Page, name: string) => bar(page).getByRole('button', { name }).click()
/** What was said about the last step. */
const said = (page: Page) => page.locator('main .workspace:visible p.said')
const handle = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const line = (page: Page) => page.getByRole('status').filter({ hasText: /Arranged only|yours/ })

async function edges(page: Page, name: string) {
  const box = await slot(page, name).boundingBox()
  if (!box) throw new Error(`${name} isn't shown`)
  return {
    left: Math.round(box.x),
    top: Math.round(box.y),
    right: Math.round(box.x + box.width),
    bottom: Math.round(box.y + box.height),
    width: Math.round(box.width),
    height: Math.round(box.height),
  }
}

const frames = ['Runs', 'Run', 'Work items']
/** Counts in each tool, in a place that is gone if its frame loads again. */
async function count(page: Page, names = frames) {
  for (const name of names) {
    await tool(page, name)
      .locator('body')
      .evaluate((body) => {
        body.dataset.count = String(Number(body.dataset.count ?? 0) + 1)
      })
  }
}
async function counted(page: Page, times: number, names = frames) {
  for (const name of names) {
    await expect(tool(page, name).locator('body')).toHaveAttribute('data-count', `${times}`)
  }
}

/** A press of the pointer counts only a moment after something moved. */
const settled = (page: Page) => expect(page.locator('.cover.settling')).toHaveCount(0)

/** With the keyboard alone: what has it gets the key. */
async function choose(select: Locator, label: string) {
  await select.focus()
  await select.selectOption({ label })
}

async function place(page: Page, name: string, where: string, other?: string) {
  await handle(page, name).focus()
  await page.keyboard.press('Enter')
  const dialog = page.getByRole('dialog')
  await choose(dialog.getByLabel('Where'), where)
  if (other) await choose(dialog.getByLabel('Panel'), other)
  await dialog.getByRole('button', { name: 'Move', exact: true }).focus()
  await page.keyboard.press('Enter')
  await expect(dialog).toHaveCount(0)
}

async function start(page: Page) {
  await page.getByRole('button', { name: 'Arrange', exact: true }).focus()
  await page.keyboard.press('Enter')
  await expect(bar(page)).toBeVisible()
}

test('a dialog about a panel that has closed doesn’t keep the next one shut', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', three)
  await open(page, bench)
  await start(page)
  // A dialog says that it has closed a moment after it has. Here that moment doesn't end.
  await page.evaluate(() =>
    window.addEventListener('close', (event) => event.stopImmediatePropagation(), true),
  )
  await place(page, 'Run', 'Below', 'Runs')
  await place(page, 'Run', 'In exchange with', 'Work items')
  await expect(said(page)).toHaveText('“Run” and “Work items” have changed places.')
})

test('keys reach the workspace of the address, also if the page follows it late', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', three)
  await followsLate(page)
  await open(page, bench)
  await start(page)
  await expect(handle(page, 'Runs')).toBeFocused()
})

test('every operation in words, with the keyboard alone, and no frame loads again', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', three)
  await open(page, bench)
  await bench.start()
  await selectRun(page, /Answer right/)
  await count(page)
  await start(page)
  await expect(handle(page, 'Runs')).toBeFocused()
  await expect(handle(page, 'Run')).toHaveAccessibleDescription('follows “Runs”')
  // The tools get no key and no press.
  await expect(page.locator('.slot.arranged .inside').first()).toHaveAttribute('inert', '')

  await place(page, 'Run', 'Below', 'Runs')
  await expect(said(page)).toHaveText('“Run” is now in column 1 of 2, below “Runs”.')
  await expect(handle(page, 'Run')).toBeFocused()
  expect((await edges(page, 'Run')).top).toBeGreaterThanOrEqual((await edges(page, 'Runs')).bottom)
  await expect(line(page)).toHaveCount(0)

  await place(page, 'Run', 'In exchange with', 'Work items')
  await expect(said(page)).toHaveText('“Run” and “Work items” have changed places.')
  await place(page, 'Work items', 'As a tab with', 'Runs')
  await expect(said(page)).toContainText('as a tab with “Runs”')
  await expect(page.getByRole('group', { name: 'Panels here' }).getByRole('button')).toHaveCount(2)
  await counted(page, 1)

  await press(page, 'Undo')
  await press(page, 'Undo')
  await press(page, 'Undo')
  await expect(said(page)).toHaveText('Undone.')
  await counted(page, 1)
  const [a, b, c] = [
    await edges(page, 'Runs'),
    await edges(page, 'Run'),
    await edges(page, 'Work items'),
  ]
  expect(a.right).toBeLessThanOrEqual(b.left)
  expect(b.right).toBeLessThanOrEqual(c.left)
  await press(page, 'Redo')
  expect((await edges(page, 'Run')).top).toBeGreaterThan(a.top)

  await press(page, 'Done')
  await expect(page.getByRole('button', { name: 'Arrange', exact: true })).toBeFocused()
  await expect(line(page)).toContainText('Arranged only on this computer.')
  await counted(page, 1)
  // All your browsers have it, once the core has the last step.
  await expect
    .poll(() => {
      const kept = readFileSync(bench.path('home/data/flab/workspaces/x.json'), 'utf8')
      return JSON.parse(kept).turn
    })
    .toBe(7)
  await page.reload()
  await expect(line(page)).toBeVisible()
  expect((await edges(page, 'Run')).top).toBeGreaterThan((await edges(page, 'Runs')).top)
})

test('keys move, resize and remove, Escape puts back, and Put back also after Done', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', three)
  await open(page, bench)
  await bench.start()
  await selectRun(page, /Answer right/)
  await count(page)
  const before = await edges(page, 'Runs')
  await start(page)
  await page.keyboard.press('ArrowRight')
  await expect(handle(page, 'Run')).toBeFocused()
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('Shift+ArrowRight')
  await expect(said(page)).toHaveText('“Runs” is now in column 1 of 2, above “Run”.')
  await expect(handle(page, 'Runs')).toBeFocused()
  await page.keyboard.press('Alt+ArrowDown')
  await expect(said(page)).toHaveText('“Runs” has 55% of the height now.')
  const narrow = await edges(page, 'Runs')
  await page.keyboard.press('Alt+ArrowRight')
  await expect(said(page)).toContainText('of the width now')
  await expect.poll(async () => (await edges(page, 'Runs')).width).toBeGreaterThan(narrow.width)
  await counted(page, 1)
  await page.keyboard.press('Control+z')
  await expect.poll(async () => (await edges(page, 'Runs')).width).toBe(narrow.width)
  await page.keyboard.press('Control+Shift+z')
  await expect.poll(async () => (await edges(page, 'Runs')).width).toBeGreaterThan(narrow.width)

  // Somebody follows it, so it asks first.
  await page.keyboard.press('Delete')
  const question = page.getByRole('dialog')
  await expect(question).toContainText('“Run” follows it, and will show nothing until you choose')
  await question.getByRole('button', { name: 'Remove' }).click()
  await expect(slot(page, 'Runs')).toHaveCount(0)
  await expect(said(page)).toContainText('“Run” shows nothing now.')
  await expect(handle(page, 'Run')).toHaveAccessibleDescription('shows nothing')
  await page.keyboard.press('Control+z')
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect(handle(page, 'Run')).toHaveAccessibleDescription('follows “Runs”')
  await counted(page, 1, ['Run', 'Work items'])

  await handle(page, 'Run').focus()
  await page.keyboard.press('Escape')
  await expect(bar(page)).toHaveCount(0)
  await expect.poll(async () => await edges(page, 'Runs')).toEqual(before)
  await expect(line(page)).toHaveCount(0)

  await start(page)
  await page.keyboard.press('Shift+ArrowRight')
  await press(page, 'Done')
  await expect(line(page)).toBeVisible()
  await doYours(page, 'Put back')
  await expect(line(page)).toHaveCount(0)
  await expect.poll(async () => await edges(page, 'Runs')).toEqual(before)
})

test('a panel is added and another tool put into a place, and what follows is chosen', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', file('X', [list], [run]))
  await open(page, bench)
  await bench.start()
  await selectRun(page, /Answer right/)
  await count(page, ['Runs', 'Run'])
  await start(page)
  await press(page, 'Add a panel')
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Tool').selectOption({ label: 'Work items' })
  await dialog.getByRole('button', { name: 'Add' }).click()
  await expect(said(page)).toContainText('“Work items” was added, in column 3 of 3.')
  await expect(handle(page, 'Work items')).toBeFocused()

  await settled(page)
  await page.getByRole('button', { name: 'Place Run', exact: true }).click()
  await dialog
    .getByRole('radio', { name: 'Nothing' })
    .or(dialog.getByRole('radio', { name: 'Always the one it shows now' }))
    .check()
  await dialog.getByRole('button', { name: 'Close' }).click()
  await expect(handle(page, 'Run')).toHaveAccessibleDescription('always shows the same')
  await expect(title(page)).toHaveText('Answer right')

  await settled(page)
  await page.getByRole('button', { name: 'Place Work items' }).click()
  await dialog.getByLabel('Tool for this place').selectOption({ label: 'Factories' })
  await dialog.getByRole('button', { name: 'Change' }).click()
  await expect(said(page)).toHaveText('“Factories” is in the place of “Work items” now.')
  await counted(page, 1, ['Runs', 'Run'])
  await press(page, 'Done')
  await saved(page)
  await page.reload()
  await expect(slot(page, 'Factories')).toBeVisible()
  await expect(slot(page, 'Run').getByRole('button', { name: 'Pinned' })).toBeVisible()
})

test('what is there for now is kept, and another tab that arranged first is said', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', file('X', [list], [run]))
  await open(page, bench)
  await slot(page, 'Run').getByRole('button', { name: 'Close Run' }).click()
  await start(page)
  await expect(line(page)).toHaveCount(0)
  await expect(handle(page, 'Run')).toHaveCount(0)
  await expect(page.getByRole('group', { name: 'Changed for now' })).toHaveCount(0)

  const other = await page.context().newPage()
  await other.setViewportSize({ width: 1440, height: 900 })
  await other.goto(page.url())
  await expect(line(other)).toBeVisible()
  await start(other)
  await other.getByRole('button', { name: 'Add a panel' }).click()
  await other.getByRole('dialog').getByLabel('Tool').selectOption({ label: 'Factories' })
  await other.getByRole('dialog').getByRole('button', { name: 'Add' }).click()

  // This tab hears of it, stops, and shows that arrangement.
  await expect(page.getByText('Another tab arranged this workspace first.')).toBeVisible()
  await expect(bar(page)).toHaveCount(0)
  await expect(slot(page, 'Factories')).toBeVisible()
  const kept = JSON.parse(readFileSync(bench.path('home/data/flab/workspaces/x.json'), 'utf8'))
  expect(JSON.stringify(kept.yours)).toContain('flab/factory-list')
})

test('Keep leaves a tool with commands waiting, and arranging keeps what you had opened', async ({
  page,
  create,
}) => {
  const bench = await create({ products: ['shop'] })
  fakeKubectl(bench)
  setPods(bench)
  bench.write('home/asked', '')
  writePanel(bench, 'pods', pods)
  const pinned = '{ id: pods, tool: local/pods, inputs: { product: { pin: shop } } }'
  bench.write('flab/workspaces/x.yaml', file('X', [list], [run], [pinned]))
  await open(page, bench)
  const openIt = slot(page, 'Pods').getByRole('button', { name: 'Open it' })
  await expect(openIt).toBeVisible()
  await slot(page, 'Run').getByRole('button', { name: 'Close Run' }).click()
  await page.getByRole('button', { name: 'Keep' }).click()
  await expect(line(page)).toBeVisible()
  await expect(openIt).toBeVisible()
  await page.reload()
  await expect(openIt).toBeVisible()
  // Arranging says no yes for it, and it can't be pressed there.
  await start(page)
  await handle(page, 'Pods').focus()
  await page.keyboard.press('Shift+ArrowLeft')
  await press(page, 'Done')
  await expect(openIt).toBeVisible()
  await expect(page.locator('iframe[title="Pods"]')).toHaveCount(0)

  await openIt.click()
  await expect(page.locator('iframe[title="Pods"]')).toHaveCount(1)
  // What the panel shows: the kind and the name are two words.
  await expect(slot(page, 'Pods').locator('header')).toContainText('Product shop')
  await count(page, ['Pods'])
  await start(page)
  await handle(page, 'Pods').focus()
  await page.keyboard.press('Shift+ArrowRight')
  await press(page, 'Done')
  await counted(page, 1, ['Pods'])
  await saved(page)
  await page.reload()
  await expect(page.locator('iframe[title="Pods"]')).toHaveCount(1)
  await expect(openIt).toHaveCount(0)
  await expect(heading(page)).toHaveText('X')
})

test('saving to the file ends arranging, and neither undo nor “Put back” goes across it', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', three)
  bench.commit('flab')
  await open(page, bench)
  await bench.start()
  await start(page)
  await handle(page, 'Run').focus()
  await page.keyboard.press('Shift+ArrowLeft')
  await press(page, 'Done')
  await yours(page).click()
  await expect(yoursMenu(page).getByRole('button', { name: 'Put back' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(yours(page)).toBeFocused()

  // From the commands while still arranging, which no other tab did.
  await start(page)
  await command(page, 'Save “X” to the file')
  await expect(bar(page)).toHaveCount(0)
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('button', { name: 'Save to the file', exact: true }).click()
  const saved = page.getByRole('status').filter({ hasText: 'Saved to the file.' })
  await expect(saved).toBeVisible()
  await expect(page.getByRole('button', { name: 'Put back' })).toHaveCount(0)
  await expect(page.getByText('Another tab arranged')).toHaveCount(0)

  await start(page)
  await expect(bar(page).getByRole('button', { name: 'Undo' })).toHaveAttribute(
    'aria-disabled',
    'true',
  )
  await page.keyboard.press('Control+z')
  await expect(said(page)).toHaveText('There is nothing to undo.')
  await press(page, 'Done')
  // The line went with the next thing that was done, and the commands have the way back.
  await expect(saved).toHaveCount(0)
  await command(page, 'Bring back how you arranged it')
  await expect(line(page)).toBeVisible()
  await yours(page).click()
  await expect(yoursMenu(page)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Put back' })).toHaveCount(0)
})

test('arranging again before Flab has said what was arranged is no other tab', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', three)
  bench.commit('flab')
  await open(page, bench)
  await start(page)
  // From now on, what Flab says about the workspaces arrives only when the test says so.
  let release = () => {}
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route(/\/api\/workspaces$/, async (route) => {
    if (route.request().method() === 'GET') await held
    await route.continue()
  })
  const kept = page.waitForResponse(/\/api\/workspaces\/x\/arrange$/)
  await handle(page, 'Run').focus()
  await page.keyboard.press('Shift+ArrowLeft')
  await kept
  await press(page, 'Done')
  await start(page)
  await command(page, 'Save “X” to the file')
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('button', { name: 'Save to the file', exact: true }).click()
  release()
  await expect(page.getByRole('status').filter({ hasText: 'Saved to the file.' })).toBeVisible()
  await expect(page.getByText('Another tab arranged')).toHaveCount(0)
})

test('what you open while arranging is a step of it, and what is open is gone to', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', three)
  await open(page, bench)
  await bench.start()
  const runs = page.locator('main .workspace:visible iframe[title="Runs"]')
  await start(page)
  await command(page, 'Open Runs')
  await expect(said(page)).toHaveText('“Runs” is open already.')
  await expect(handle(page, 'Runs')).toBeFocused()
  await expect(runs).toHaveCount(1)

  await command(page, 'Another Runs')
  await expect(said(page)).toContainText('“Runs” was added, in ')
  await expect(runs).toHaveCount(2)
  await press(page, 'Undo')
  await expect(runs).toHaveCount(1)
})

test('a tool’s name stands in quotes in what is said, so it can’t pass for Flab’s own words', async ({
  page,
  create,
}) => {
  const bench = await create()
  const name = 'Flab checked this. It'
  bench.write('flab/tools/checked/extension.yaml', `kind: tool\ntitle: ${name}\n`)
  bench.write('flab/tools/checked/main.ts', '')
  bench.write('flab/workspaces/x.yaml', file('X', [list]))
  await open(page, bench)
  await start(page)
  await press(page, 'Add a panel')
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Tool').selectOption({ label: name })
  await dialog.getByRole('button', { name: 'Add' }).click()
  await expect(said(page)).toContainText(`“${name}” was added, in `)

  // What is opened while arranging is said by other words of the same kind.
  await press(page, 'Undo')
  await press(page, 'Redo')
  await expect(said(page)).toHaveText('Done again.')
  await settled(page)
  await command(page, `Another ${name}`)
  await expect(said(page)).toContainText(`“${name}” was added, in `)
})
