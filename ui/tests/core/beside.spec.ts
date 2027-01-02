/** What is open beside a conversation belongs to it, and leaves it the room to be read. */
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import type { Page } from '@playwright/test'
import { command, slot } from '../flab.ts'
import { expect, saved, test } from './base.ts'
import type { Bench, Step } from './bench.ts'
import { change, talk as changing, fill } from './changing.ts'
import { writePanel } from './panels.ts'
import { choose, field, more, openTalk, ran, strip, talk } from './talking.ts'
import { isArranged } from './yours.ts'

const opener = (page: Page) => strip(page).getByRole('button', { name: /^[\d,]+ files? changed$/ })
const shown = (page: Page) => change(page).getByRole('region')

/** Conversations of the shop, each with an engine that does this, and all of them ready. */
async function begin(page: Page, bench: Bench, all: Record<string, Step[]>, width = 1440) {
  fill(bench)
  for (const [title, steps] of Object.entries(all)) {
    const name = title.toLowerCase().replaceAll(' ', '-')
    bench.changeSettings({ engines: { opencode: bench.engine(name, [steps]) } })
    await bench.talk(title, 'shop')
  }
  const states = async () =>
    (await bench.flab('conversations')).conversations.map(({ state }: { state: string }) => state)
  await expect.poll(states, { timeout: 30_000 }).toEqual(Object.keys(all).map(() => 'ready'))
  await page.setViewportSize({ width, height: 900 })
  await bench.serve()
  await openTalk(page, bench)
}
const changes = changing[0] ?? []
const yes: Step[] = [{ say: 'Yes.' }]

test('a change stays with its conversation, also after a reload', async ({ page, create }) => {
  const bench = await create()
  await begin(page, bench, { 'Round it once': changes, 'Something else': yes })
  const list = slot(page, 'Conversations')
  const before = await list.boundingBox()

  await choose(page, /^Round it once/)
  await opener(page).click()
  await expect(shown(page)).toHaveCount(2)
  await choose(page, /^Something else/)
  await expect(slot(page, 'Change')).toHaveCount(0)
  await choose(page, /^Round it once/)
  await expect(shown(page)).toHaveCount(2)
  expect(await list.boundingBox()).toEqual(before)

  // A new one begins with nothing beside it.
  await command(page, 'New conversation')
  await expect(field(page)).toBeFocused()
  await expect(slot(page, 'Change')).toHaveCount(0)
  await saved(page)
  await page.reload()
  await choose(page, /^Round it once/)
  await expect(shown(page)).toHaveCount(2)

  // Whoever closes it has closed it, and whoever pins it sees it beside every other one.
  await slot(page, 'Change').getByRole('button', { name: 'Close Change' }).click()
  await choose(page, /^Something else/)
  await choose(page, /^Round it once/)
  await expect(slot(page, 'Change')).toHaveCount(0)
  await opener(page).click()
  await slot(page, 'Change').getByRole('button', { name: 'Pin', exact: true }).click()
  await choose(page, /^Something else/)
  await expect(shown(page)).toHaveCount(2)
})

test('the page of a server stays with its conversation too', async ({
  page,
  create,
  browserName,
}) => {
  test.skip(browserName === 'webkit', 'The window of the app opens the browser')
  const server = createServer((_, response) => {
    response.writeHead(200, { 'Content-Type': 'text/html' })
    response.end('<!doctype html><title>Shop</title><h1>The shop</h1>')
  })
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done))
  try {
    const { port } = server.address() as AddressInfo
    const address = `http://localhost:${port}/`
    const bench = await create()
    await begin(page, bench, {
      'Start the server': [ran('1', 'npm run dev', `${address}\n`), { say: 'Started.' }],
      'Round it once': changes,
    })
    const served = page.getByRole('region', { name: `The page at localhost:${port}` })
    await choose(page, /^Start the server/)
    const line = talk(page).locator('article.tool')
    await line.locator('summary').click()
    await line.locator('pre:not(.exact)').getByRole('link', { name: address }).click()
    await expect(served).toBeVisible()
    await choose(page, /^Round it once/)
    await expect(served).toHaveCount(0)
    await opener(page).click()
    await expect(shown(page)).toHaveCount(2)
    await choose(page, /^Start the server/)
    await expect(served).toBeVisible()
    await expect(slot(page, 'Change')).toHaveCount(0)
  } finally {
    server.closeAllConnections()
    await new Promise((done) => server.close(done))
  }
})

test('beside a tool of your own, the change is a tab, and what you arranged stays', async ({
  page,
  create,
}) => {
  const bench = await create()
  writePanel(bench, 'before', 'kind: tool\ntitle: Before I ship\n')
  bench.write('flab/tools/before/main.ts', "document.body.textContent = 'Read it once more.'\n")
  await begin(page, bench, { 'Round it once': changes, 'Something else': yes })
  const mine = page.frameLocator('iframe[title="Before I ship"]').locator('body')
  const bar = page.getByRole('group', { name: 'Arranging' })

  await command(page, 'Arrange this workspace')
  await bar.getByRole('button', { name: 'Add a panel' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Tool').selectOption({ label: 'Before I ship' })
  await dialog.getByLabel('Where').selectOption({ label: 'Right of' })
  await dialog.getByLabel('Panel').selectOption({ label: 'Conversation' })
  await dialog.getByRole('button', { name: 'Add' }).click()
  await bar.getByRole('button', { name: 'Done' }).click()
  await expect(mine).toHaveText('Read it once more.')

  const wide = async () => (await slot(page, 'Conversation').boundingBox())?.width ?? 0
  await choose(page, /^Round it once/)
  await opener(page).click()
  await expect(shown(page)).toHaveCount(2)
  await expect(mine).toBeHidden()
  expect(await wide()).toBeGreaterThanOrEqual(480)
  const tabs = page.getByRole('group', { name: 'Panels here' })
  await expect(tabs.getByRole('button')).toHaveText(['Before I ship', 'Change'])
  await tabs.getByRole('button', { name: 'Before I ship' }).click()
  await expect(mine).toBeVisible()
  await expect(slot(page, 'Change')).toBeHidden()
  await choose(page, /^Something else/)
  await expect(tabs).toHaveCount(0)
  await expect(mine).toBeVisible()

  // It is still theirs to change, and to give up.
  await saved(page)
  await page.reload()
  await expect(mine).toHaveText('Read it once more.')
  await isArranged(page)
  await more(page, 'Back to Flab’s')
  await expect(mine).toHaveCount(0)
  await expect(slot(page, 'Conversations')).toBeVisible()
})
