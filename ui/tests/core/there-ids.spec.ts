/** A connector without a token gets the ids of a conversation's tasks only after a yes. */
import { createServer } from 'node:http'
import type { Page } from '@playwright/test'
import { command, resize, tool } from '../flab.ts'
import { expect, test } from './base.ts'
import type { Bench as Options, Step } from './bench.ts'
import { line, uses } from './contexts.ts'
import { openTalk, talk, write } from './talking.ts'
import { startCall } from './there.ts'

test.describe.configure({ timeout: 90_000 })

const connector = {
  'extension.yaml': `kind: connector
title: Tasks
provides:
  flab/agent: { main: main.ts, seconds: 30 }
talks-to: ["{server}"]
settings:
  server: { title: Server }
  mcp_server: { title: Name in your harness, optional: true }
`,
  'main.ts': `import { connector } from '@forkline/flab-connector'

export default connector(async function* ({ fetch, settings, find }) {
  const { listed } = await (await fetch(settings.server + '/list')).json()
  for (const id of listed) yield { agent: { id, title: 'Listed ' + id, state: 'done' } }
  for (const id of find ?? []) {
    const task = await (await fetch(settings.server + '/task/' + id)).json()
    yield { agent: { id, asked: true, title: task.title, state: 'done' } }
  }
})
`,
}

const stops: (() => void)[] = []
test.afterEach(() => {
  for (const stop of stops.splice(0)) stop()
})

/** A service that writes down what it hears. */
async function service(listed: string[] = []) {
  const heard: string[] = []
  const server = createServer((request, response) => {
    heard.push(request.url ?? '')
    response.writeHead(200, { 'content-type': 'application/json', connection: 'close' })
    response.end(JSON.stringify({ listed, title: `Task ${request.url?.split('/').at(-1)}` }))
  })
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve))
  stops.push(() => {
    server.closeAllConnections()
    server.close()
  })
  const { port } = server.address() as { port: number }
  const ids = () => heard.filter((path) => path.startsWith('/task/'))
  return { url: `http://127.0.0.1:${port}`, heard, ids }
}

function connect(bench: Options, url: string) {
  for (const [file, text] of Object.entries(connector))
    bench.write(`flab/connectors/tasks/${file}`, text)
  const settings = { server: url, mcp_server: 'forkline' }
  bench.write(
    'flab/connections/t.yaml',
    JSON.stringify({ uses: 'tasks', title: 'Tasks', settings }),
  )
}

/** With `listed`, the first turn also starts a task that the service lists by itself. */
async function open(
  page: Page,
  create: typeof Options.create,
  listed: string[] = [],
  more: Step[] = [],
) {
  const tasks = await service(listed)
  const bench = await create({
    talk: [
      [
        ...listed.flatMap((id) => startCall(`f${id}`, id)),
        ...startCall('f1', 't1'),
        { say: 'Started it.' },
        ...more,
      ],
      [...startCall('f2', 't2'), { say: 'Started another.' }],
    ],
  })
  connect(bench, tasks.url)
  await bench.serve()
  await page.setViewportSize({ width: 1440, height: 900 })
  await openTalk(page, bench)
  await write(page, 'Do it on Tasks')
  return { tasks, bench }
}

const questions = (page: Page) => page.getByRole('region', { name: 'Send ids to Tasks?' })
const map = (page: Page) => tool(page, 'Agents')
const onMap = (page: Page, name: RegExp) => map(page).getByRole('treeitem', { name })

/** Opens the map from the line below the conversation, which counts what is there. */
async function openMap(page: Page) {
  const line = talk(page).locator('#agents')
  await expect(line).toContainText('agent', { timeout: 20_000 })
  // For 5 seconds after somebody typed in Flab's own part, Flab takes the keyboard back from tools.
  await page.waitForTimeout(5_500)
  await line.click()
}

/** Flab is made to ask the connection again, so that what it may send has had its chance. */
async function lookAgain(page: Page) {
  await page.evaluate(async () => {
    const headers = {
      Authorization: `Bearer ${localStorage.getItem('key')}`,
      'Content-Type': 'application/json',
    }
    const body = JSON.stringify({ again: true, within: null })
    for (let i = 0; i < 2; i++) {
      await fetch('/api/agents/look', { method: 'POST', headers, body })
      await new Promise((resolve) => setTimeout(resolve, 500))
    }
  })
}

/**
 * Presses until it counts: a button that has just appeared or moved takes no press, so a person
 * presses again.
 */
async function press(page: Page, name: string, how?: () => Promise<void>) {
  const button = questions(page).getByRole('button', { name })
  await expect(button).toBeVisible()
  await expect(async () => {
    if (await button.isVisible()) {
      await expect(button).not.toHaveAttribute('aria-disabled', 'true')
      await (how ? how() : button.click())
    }
    await expect(button).toHaveCount(0, { timeout: 2_000 })
  }).toPass({ timeout: 20_000 })
}

test('nothing goes before a yes, one for this conversation is for it alone, and it is taken back', async ({
  page,
  create,
}) => {
  const { tasks } = await open(page, create)
  await expect(questions(page)).toHaveCount(1)
  await expect(questions(page)).toContainText('the id of 1 task')
  await expect(questions(page)).toContainText(tasks.url)
  await lookAgain(page)
  expect(tasks.heard).toContain('/list')
  expect(tasks.ids()).toEqual([])
  await expect(onMap(page, /Task t1/)).toHaveCount(0)
  await page.screenshot({ path: test.info().outputPath('asked.png') })

  await press(page, 'Allow in this conversation')
  await openMap(page)
  await expect(onMap(page, /^Elsewhere: Task t1/)).toBeVisible({ timeout: 15_000 })
  await expect(questions(page)).toHaveCount(0)
  expect(tasks.ids()).toEqual(['/task/t1'])

  // Another conversation has its own question, and its id waits.
  await command(page, 'New conversation')
  await write(page, 'And this')
  await expect(questions(page)).toHaveCount(1)
  await lookAgain(page)
  expect(tasks.ids()).not.toContain('/task/t2')

  await command(page, 'Connections')
  await page.getByRole('listitem', { name: 'Tasks' }).locator('.line').click()
  await page.getByRole('button', { name: 'Don’t send Tasks ids any more' }).click()
  await expect(page.getByText('It gets the ids of tasks')).toHaveCount(0)
})

test('“Always allow” holds in two tabs at once, until the server changes', async ({
  page,
  create,
}) => {
  const { bench } = await open(page, create)
  await expect(questions(page)).toHaveCount(1)
  const other = await beside(page)
  await expect(questions(other)).toHaveCount(1)

  await press(page, 'Always allow')
  await expect(questions(page)).toHaveCount(0)
  await expect(questions(other)).toHaveCount(0, { timeout: 15_000 })
  await openMap(page)
  await expect(onMap(page, /^Elsewhere: Task t1/)).toBeVisible({ timeout: 15_000 })

  const moved = await service()
  connect(bench, moved.url)
  await page.reload()
  await expect(questions(page)).toHaveCount(1, { timeout: 30_000 })
  await expect(questions(page)).toContainText(moved.url)
  await lookAgain(page)
  expect(moved.ids()).toEqual([])
})

test('on a phone the question fits, and the keyboard answers it', async ({ page, create }) => {
  const { tasks } = await open(page, create)
  await expect(questions(page)).toHaveCount(1)
  await resize(page, { width: 390, height: 780 })
  await expect(questions(page)).toBeVisible()
  const width = await page.evaluate(() => document.documentElement.scrollWidth)
  expect(width).toBeLessThanOrEqual(390)
  // What is hidden from the eye in a panel is placed within the panels, so it can't widen the page.
  const loose = await page.locator('.workspace:visible .slots').evaluate((slots) =>
    [...slots.querySelectorAll<HTMLElement>('*')]
      // A panel that isn't shown on a phone takes no room at all.
      .filter((one) => one.checkVisibility() && getComputedStyle(one).position === 'absolute')
      .filter((one) => !slots.contains(one.offsetParent))
      .map((one) => one.outerHTML),
  )
  expect(loose).toEqual([])
  const always = questions(page).getByRole('button', { name: 'Always allow' })
  await expect(always).toBeInViewport()
  await expect(always).not.toHaveAttribute('aria-disabled', 'true')
  // The conversation can still be read above the question and the field.
  const read = await page.locator('iframe[title="Conversation"]').boundingBox()
  expect(read?.height).toBeGreaterThan(100)
  const line = questions(page).getByRole('button', { name: /^Show what this conversation/ })
  await expect(line).toHaveAttribute('aria-expanded', 'false')
  await page.screenshot({ path: test.info().outputPath('phone.png') })
  await line.click()
  await expect(questions(page)).toContainText(tasks.url)
  await line.click()
  await questions(page).getByRole('button', { name: 'Allow in this conversation' }).focus()
  await page.keyboard.press('Tab')
  await expect(always).toBeFocused()
  expect(tasks.ids()).toEqual([])
  await press(page, 'Always allow', () => page.keyboard.press('Enter'))
  await expect(questions(page)).toHaveCount(0)
  await expect.poll(() => tasks.ids(), { timeout: 20_000 }).toEqual(['/task/t1'])
})

test('that the context gets full gives way to the question', async ({ page, create }) => {
  await open(page, create, [], [uses(85_000)])
  await expect(questions(page)).toHaveCount(1)
  // Flab knows it, and doesn't say it now.
  await expect(page.getByRole('status').filter({ hasText: 'The context gets full.' })).toHaveCount(
    1,
  )
  await expect(line(page)).toHaveCount(0)
  await press(page, 'Allow in this conversation')
  await expect(questions(page)).toHaveCount(0)
  await expect(line(page)).toBeVisible()
})

/** The same conversation in another tab. */
async function beside(page: Page) {
  const other = await page.context().newPage()
  await other.setViewportSize({ width: 1440, height: 900 })
  const id = await page.evaluate(() => sessionStorage.getItem('conversation'))
  // Before the page's own scripts: a tab that has no conversation takes away what is put there, also
  // a moment after it has loaded.
  await other.addInitScript((id) => sessionStorage.setItem('conversation', id ?? ''), id)
  await other.goto(page.url())
  return other
}

test('with the map beside the conversation there is one question, and one answer for all', async ({
  page,
  create,
}) => {
  const { tasks } = await open(page, create, ['t0'])
  await openMap(page)
  await expect(onMap(page, /^Elsewhere: Listed t0/)).toBeVisible()
  await expect(talk(page).getByRole('main')).toBeVisible()
  const other = await beside(page)
  await openMap(other)
  await expect(onMap(other, /^Elsewhere: Listed t0/)).toBeVisible()
  for (const one of [page, other]) await expect(questions(one)).toHaveCount(1)
  await page.screenshot({ path: test.info().outputPath('beside.png') })
  expect(tasks.ids()).toEqual([])

  await press(page, 'Allow in this conversation')
  for (const one of [page, other]) {
    await expect(questions(one)).toHaveCount(0, { timeout: 15_000 })
    await expect(onMap(one, /^Elsewhere: Task t1/)).toBeVisible({ timeout: 15_000 })
  }
})

test('after taking it back no id goes, also after a reload, and the question is there again', async ({
  page,
  create,
}) => {
  const { tasks } = await open(page, create)
  await press(page, 'Always allow')
  await expect.poll(() => tasks.ids(), { timeout: 20_000 }).toEqual(['/task/t1'])

  await command(page, 'Connections')
  await page.getByRole('listitem', { name: 'Tasks' }).locator('.line').click()
  await page.getByRole('button', { name: 'Don’t send Tasks ids any more' }).click()
  await expect(page.getByText('It gets the ids of tasks')).toHaveCount(0)
  const before = tasks.ids().length
  const lists = () => tasks.heard.filter((path) => path === '/list').length
  const listed = lists()

  await page.getByRole('link', { name: 'Work', exact: true }).click()
  await expect(questions(page)).toHaveCount(1)
  await lookAgain(page)
  await page.reload()
  await expect(questions(page)).toHaveCount(1)
  await lookAgain(page)
  // It was asked again, and heard no id.
  expect(lists()).toBeGreaterThan(listed)
  expect(tasks.ids()).toHaveLength(before)
})
