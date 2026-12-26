/** What a person arranged isn't lost when the page goes, or while Flab doesn't answer. */
import { readFileSync, rmSync } from 'node:fs'
import type { Page, Route } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { type Bench, expect, saved, test } from './base.ts'
import { writePanel } from './panels.ts'

const file = `title: X
layout:
  columns:
    - panels: [{ id: list, tool: flab/run-list }]
    - panels: [{ id: says, tool: local/says }]
`
const says = `kind: tool
title: Says
settings:
  tone: { title: Tone, choices: [calm, kind] }
`
const code = `import { connect } from '@forkline/flab-tool'

const flab = await connect()
const show = () => {
  document.body.textContent = JSON.stringify(flab.settings)
}
flab.onSettings(show)
show()
`

async function open(page: Page, create: typeof Bench.create) {
  const bench = await create()
  writePanel(bench, 'says', says)
  bench.write('flab/tools/says/main.ts', code)
  bench.write('flab/workspaces/x.yaml', file)
  await page.setViewportSize({ width: 1440, height: 900 })
  const server = await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#x', server.url).href)
  await expect(tool(page, 'Says').locator('body')).toHaveText('{"tone":"calm"}')
  return { bench, server }
}

/** The file that Flab keeps of what is yours in the workspace, or nothing yet. */
function kept(bench: Bench) {
  try {
    return readFileSync(bench.path('home/data/flab/workspaces/x.json'), 'utf8')
  } catch {
    return '{}'
  }
}
const yours = (bench: Bench) => JSON.stringify(JSON.parse(kept(bench)).yours ?? null)

const bar = (page: Page) => page.getByRole('group', { name: 'Arranging' })
const press = (page: Page, name: string) => bar(page).getByRole('button', { name }).click()
async function arrange(page: Page) {
  await page.getByRole('button', { name: 'Arrange', exact: true }).click()
  await expect(bar(page)).toBeVisible()
}
async function remove(page: Page, name: string) {
  await page.getByRole('button', { name, exact: true }).focus()
  await page.keyboard.press('Delete')
  await expect(page.locator(`iframe[title="${name}"]`)).toHaveCount(0)
}

/** Keeps what the page sends to this address on its way, until it is let go. */
async function hold(page: Page, address: RegExp) {
  let release = () => {}
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  const onTheWay = async (route: Route) => {
    if (route.request().method() === 'POST') await held
    await route.continue()
  }
  await page.route(address, onTheWay)
  return release
}

/** The browser asks before it goes, and the person stays. */
async function asksBeforeGoing(page: Page, go: () => Promise<unknown>) {
  const asked = page.waitForEvent('dialog')
  await go()
  const dialog = await asked
  expect(dialog.type()).toBe('beforeunload')
  await dialog.dismiss()
}
const reload = (page: Page) => () => page.evaluate(() => void setTimeout(() => location.reload()))

const arranged = /\/api\/workspaces\/x\/arrange$/

test('a reload or a closed tab right after “Done” asks first, and nothing is lost', async ({
  page,
  create,
}) => {
  const { bench } = await open(page, create)
  const release = await hold(page, arranged)
  await arrange(page)
  // Three steps, of which the last two wait for the first.
  await remove(page, 'Says')
  await press(page, 'Undo')
  await expect(tool(page, 'Says').locator('body')).toBeVisible()
  await remove(page, 'Says')
  await press(page, 'Done')
  await asksBeforeGoing(page, reload(page))
  await asksBeforeGoing(page, () => page.close({ runBeforeUnload: true }))
  expect(yours(bench)).toBe('null')

  release()
  await expect.poll(() => JSON.parse(kept(bench)).turn).toBe(3)
  expect(yours(bench)).not.toContain('local/says')
  await page.reload()
  await expect(tool(page, 'Runs').locator('body')).toBeVisible()
  await expect(page.locator('iframe[title="Says"]')).toHaveCount(0)
})

test('what Flab doesn’t take stays in the tab, and it gets it when it answers again', async ({
  page,
  create,
}) => {
  const { bench, server } = await open(page, create)
  await arrange(page)
  await server.stop()
  await remove(page, 'Says')
  await expect(page.getByText('It is still in this tab, so leave it open.')).toBeVisible()
  await press(page, 'Done')
  await expect(page.locator('iframe[title="Says"]')).toHaveCount(0)
  await asksBeforeGoing(page, reload(page))

  await bench.serve(server.port)
  await expect.poll(() => yours(bench), { timeout: 30_000 }).toContain('flab/run-list')
  expect(yours(bench)).not.toContain('local/says')
  await page.reload()
  await expect(tool(page, 'Runs').locator('body')).toBeVisible()
  await expect(page.locator('iframe[title="Says"]')).toHaveCount(0)
})

test('an answer that got lost makes no other tab of this one', async ({ page, create }) => {
  const { bench } = await open(page, create)
  await arrange(page)
  // Flab has it, and the page never hears so.
  await page.route(
    arranged,
    async (route) => {
      await route.fetch()
      await route.abort()
    },
    { times: 1 },
  )
  await remove(page, 'Says')
  await expect(page.getByText('It is still in this tab, so leave it open.')).toBeVisible()
  await remove(page, 'Runs')
  await expect.poll(() => JSON.parse(kept(bench)).turn).toBe(2)
  await expect(page.getByText('Another tab arranged')).toHaveCount(0)
  await expect(bar(page)).toBeVisible()
  expect(yours(bench)).not.toContain('flab/run-list')
})

test('leaving asks while a setting of a panel is on its way', async ({ page, create }) => {
  const { bench } = await open(page, create)
  const release = await hold(page, /\/api\/workspaces\/x\/settings$/)
  await slot(page, 'Says').getByRole('button', { name: 'More about Says' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('button', { name: 'Settings' }).click()
  await dialog.getByLabel('Tone').selectOption('kind')
  await dialog.getByRole('button', { name: 'Save', exact: true }).click()
  await asksBeforeGoing(page, reload(page))
  release()
  await expect.poll(() => kept(bench)).toContain('kind')
})

test('leaving asks while the order of the workspaces is on its way', async ({ page, create }) => {
  await open(page, create)
  const release = await hold(page, /\/api\/workspaces-order$/)
  await page
    .getByRole('navigation', { name: 'Workspaces' })
    .getByRole('button', { name: 'Workspaces' })
    .click()
  await page.getByRole('dialog').getByRole('button', { name: 'Hide X' }).click()
  await asksBeforeGoing(page, reload(page))
  release()
  await expect(page.getByRole('dialog').getByRole('status')).toContainText('X is hidden now.')
  await page.reload()
  await expect(
    page.getByRole('navigation', { name: 'Workspaces' }).getByRole('link', { name: 'Today' }),
  ).toBeVisible()
  await expect(
    page.getByRole('navigation', { name: 'Workspaces' }).getByRole('link', { name: 'X' }),
  ).toHaveCount(0)
})

test('leaving asks while a new workspace is being made', async ({ page, create }) => {
  const { bench } = await open(page, create)
  const release = await hold(page, /\/api\/workspaces$/)
  await command(page, 'New workspace')
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Name', { exact: true }).fill('Mine')
  await page.keyboard.press('Enter')
  await asksBeforeGoing(page, reload(page))
  release()
  await expect(page.getByRole('heading', { level: 1, name: 'Mine' })).toBeVisible()
  expect(readFileSync(bench.path('home/data/flab/workspaces/mine.json'), 'utf8')).toContain('Mine')
})

test('a removal, or bringing one back, that Flab doesn’t answer is said', async ({
  page,
  create,
}) => {
  await open(page, create)
  await command(page, 'New workspace')
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Name', { exact: true }).fill('Mine')
  await dialog.getByRole('button', { name: 'Make it' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Mine' })).toBeVisible()
  const link = page
    .getByRole('navigation', { name: 'Workspaces', includeHidden: true })
    .getByRole('link', { name: 'Mine', includeHidden: true })
  const remove = /\/api\/workspaces\/mine\/remove$/

  await command(page, 'Workspaces')
  await page.route(remove, (route) => route.abort(), { times: 1 })
  await dialog.getByRole('button', { name: 'Remove Mine' }).click()
  await expect(dialog.getByRole('status')).toContainText('Flab couldn’t remove “Mine”.')
  await expect(page).toHaveURL(/#mine$/)
  await expect(link).toHaveCount(1)

  await dialog.getByRole('button', { name: 'Remove Mine' }).click()
  await expect(link).toHaveCount(0)
  await page.route(remove, (route) => route.abort(), { times: 1 })
  await dialog.getByRole('button', { name: 'Bring back Mine' }).click()
  await expect(dialog.getByRole('status')).toContainText('Flab couldn’t bring “Mine” back.')
  await expect(link).toHaveCount(0)
})

test('a change between the file and Flab’s own that Flab doesn’t answer is said', async ({
  page,
  create,
}) => {
  const { bench, server } = await open(page, create)
  bench.write('flab/workspaces/today.yaml', file.replace('title: X', 'title: Mine'))
  await page.goto(new URL('/#today', server.url).href)
  const heading = page.getByRole('heading', { level: 1 })
  const use = /\/api\/workspaces\/today\/use$/

  await page.route(use, (route) => route.abort(), { times: 1 })
  await page.getByRole('button', { name: 'Use the file' }).click()
  await expect(page.getByText('Flab couldn’t use the file.')).toBeVisible()
  await expect(heading).toHaveText('Today')

  await page.getByRole('button', { name: 'Use the file' }).click()
  await expect(heading).toHaveText('Mine')
  await page.route(use, (route) => route.abort(), { times: 1 })
  await page.getByRole('button', { name: 'Show Flab’s own' }).click()
  await expect(page.getByText('Flab couldn’t show its own one.')).toBeVisible()
  await expect(heading).toHaveText('Mine')
})

test('a step for a workspace that is gone is given up, and leaving asks no more', async ({
  page,
  create,
}) => {
  const { bench } = await open(page, create)
  // Held, so that the step is seen before Flab has said no to it.
  const release = await hold(page, arranged)
  await arrange(page)
  await remove(page, 'Says')
  rmSync(bench.path('flab/workspaces/x.yaml'))
  release()
  await expect(
    page.getByText('Flab couldn’t keep your arrangement. There is no such'),
  ).toBeVisible()
  await saved(page)
  // The page says so of the workspace itself too, and there is nothing to arrange any more.
  await expect(page.getByText('is gone.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Arrange', exact: true })).toHaveCount(0)
  await expect(bar(page)).toHaveCount(0)
})
