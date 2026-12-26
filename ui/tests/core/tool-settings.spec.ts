/** Settings of tools and panels: the file's for everybody, yours for you. */
import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { type Bench, expect, saved, test } from './base.ts'
import { writePanel } from './panels.ts'

const says = `kind: tool
title: Says
settings:
  greeting: { title: Greeting, hint: hello }
  tone: { title: Tone, choices: [calm, kind] }
`
/** Shows what it is given, and all of it. */
const code = `import { connect } from '@forkline/flab-tool'

const flab = await connect()
const show = () => {
  document.body.textContent = JSON.stringify(flab.settings)
}
flab.onSettings(show)
show()
`

const file = (greeting: string) => `title: X
layout:
  columns:
    - panels:
        - id: mine
          title: Mine
          query: { from: flab/run, where: { factory: "{factory}" }, since: "{period}" }
          settings:
            factory: { title: Only this factory, hint: fix, optional: true, value: nothing }
            period: { title: From the last, choices: [30d, 1d] }
          show: list
    - panels:
        - { id: code, tool: local/says, settings: { greeting: ${greeting}, tone: loud, gone: x } }
`

async function open(page: Page, bench: Bench) {
  const { url } = await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#x', url).href)
  return url.replace('localhost', '127.0.0.1').replace(/\/$/, '')
}

async function settings(page: Page, title: string) {
  await slot(page, title)
    .getByRole('button', { name: `More about ${title}` })
    .click()
  await page.getByRole('dialog').getByRole('button', { name: 'Settings' }).click()
  return page.getByRole('dialog')
}

const save = (page: Page) =>
  page.getByRole('dialog').getByRole('button', { name: 'Save', exact: true }).click()
const said = (page: Page) => tool(page, 'Says').locator('body')
const workspace = (bench: Bench) => readFileSync(bench.path('flab/workspaces/x.yaml'), 'utf8')
const kept = (bench: Bench) =>
  JSON.parse(readFileSync(bench.path('home/data/flab/workspaces/x.json'), 'utf8'))

test('the file sets for everybody, you for yourself, and a tool hears it without loading again', async ({
  page,
  create,
}) => {
  const bench = await create()
  writePanel(bench, 'says', says)
  bench.write('flab/tools/says/main.ts', code)
  bench.write('flab/workspaces/x.yaml', file('hi'))
  const address = await open(page, bench)
  await bench.start()

  // A value that isn't a choice costs only itself, and one that the tool doesn't declare never
  // gets there.
  await expect(said(page)).toHaveText('{"greeting":"hi","tone":"calm"}')
  await expect(tool(page, 'Mine').locator('body')).not.toContainText('Answer right')
  await said(page).evaluate((body) => {
    body.dataset.mark = 'still here'
  })

  let form = await settings(page, 'Says')
  await expect(form).toContainText('The file says “loud”, which isn’t one of the choices.')
  await expect(form).toContainText('The file sets “gone”, which this tool doesn’t have.')
  await expect(form).not.toContainText('Only here')
  await form.getByLabel('Greeting').fill('moin')
  await save(page)
  await expect(said(page)).toHaveText('{"greeting":"moin","tone":"calm"}')
  await expect(said(page)).toHaveAttribute('data-mark', 'still here')
  expect(kept(bench).settings).toEqual({ code: { greeting: 'moin' } })
  expect(workspace(bench)).toBe(file('hi'))

  // The file moves on, and yours stays.
  bench.write('flab/workspaces/x.yaml', file('hello'))
  form = await settings(page, 'Says')
  await expect(form).toContainText('Only here. In the file it’s “hello”.')
  await form.getByRole('button', { name: 'Back to the file' }).click()
  await expect(form.getByLabel('Greeting')).toBeFocused()
  await save(page)
  await expect(said(page)).toHaveText('{"greeting":"hello","tone":"calm"}')
  expect(kept(bench).settings).toEqual(undefined)

  // In a panel without code, `{name}` stands for the value, and without one it asks for all.
  form = await settings(page, 'Mine')
  await expect(form).toContainText('Such as fix')
  await form.getByLabel('Only this factory (can be empty)').fill('')
  await save(page)
  await expect(tool(page, 'Mine').getByText('Answer right')).toBeVisible()
  await page.reload()
  await expect(tool(page, 'Mine').getByText('Answer right')).toBeVisible()

  // Only Flab's page sets them.
  const token = readFileSync(`${bench.data}/token`, 'utf8').trim()
  const answer = await fetch(`${address}/api/workspaces/x/settings`, {
    method: 'POST',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: JSON.stringify({ panel: 'code', values: { greeting: 'x' } }),
  })
  expect(answer.status).toBe(403)
})

const runner = `kind: tool
title: Says
settings:
  greeting: { title: Greeting }
commands:
  hi: echo hello
`

test('a tool with commands waits again when the file sets another value, and not when you do', async ({
  page,
  create,
}) => {
  const bench = await create()
  writePanel(bench, 'says', runner)
  bench.write('flab/tools/says/main.ts', code)
  const one = (greeting: string) =>
    `title: X\nlayout:\n  columns:\n    - panels:\n        - { id: code, tool: local/says, settings: { greeting: ${greeting} } }\n`
  bench.write('flab/workspaces/x.yaml', one('hi'))
  await open(page, bench)
  const openIt = slot(page, 'Says').getByRole('button', { name: 'Open it' })
  await expect(slot(page, 'Says')).toContainText('Setting greeting, from the file')
  await openIt.click()
  await expect(said(page)).toHaveText('{"greeting":"hi"}')
  const form = await settings(page, 'Says')
  await form.getByLabel('Greeting').fill('mine')
  await save(page)
  await expect(said(page)).toHaveText('{"greeting":"mine"}')
  await expect(openIt).toHaveCount(0)
  bench.write('flab/workspaces/x.yaml', one('other'))
  await expect(openIt).toBeVisible()
  await expect(page.locator('iframe[title="Says"]')).toHaveCount(0)
})

test('"Save to the file" writes only what you tick, and warns about what is about you', async ({
  page,
  create,
}) => {
  const bench = await create()
  writePanel(bench, 'says', says)
  bench.write('flab/tools/says/main.ts', code)
  const one =
    'title: X\nlayout:\n  columns:\n    - panels:\n        # Mine\n        - { id: code, tool: local/says }\n'
  bench.write('flab/workspaces/x.yaml', one)
  bench.commit('flab')
  await open(page, bench)
  let form = await settings(page, 'Says')
  // Nothing of yours yet, so there is nothing to save there.
  await expect(form.getByRole('button', { name: 'Save to the file' })).toHaveCount(0)
  await form.getByLabel('Greeting').fill('~/notes of Someone')
  await form.getByLabel('Tone').selectOption('kind')
  await save(page)
  await expect(said(page)).toHaveText('{"greeting":"~/notes of Someone","tone":"kind"}')

  form = await settings(page, 'Says')
  await form.getByRole('button', { name: 'Save to the file' }).click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('Nothing is ticked, so the file stays as it is.')
  const greeting = dialog.getByRole('checkbox', { name: /Greeting/ })
  const tone = dialog.getByRole('checkbox', { name: /Tone/ })
  await expect(greeting).not.toBeChecked()
  await expect(tone).not.toBeChecked()
  await expect(dialog).toContainText('This is a path that only fits one computer.')
  await tone.check()
  await expect(dialog).toContainText('tone: kind')
  await dialog.getByRole('button', { name: 'Save to the file' }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  expect(workspace(bench)).toContain('# Mine')
  expect(workspace(bench)).toContain('kind')
  expect(workspace(bench)).not.toContain('notes')
  expect(bench.git('flab', 'status', '--porcelain')).toBe('')
  expect(kept(bench).settings).toEqual({ code: { greeting: '~/notes of Someone' } })
  await expect(said(page)).toHaveText('{"greeting":"~/notes of Someone","tone":"kind"}')
})

test('a panel keeps its settings when it is moved, put in tabs, split, undone and opened again', async ({
  page,
  create,
}) => {
  const bench = await create()
  writePanel(bench, 'says', says)
  bench.write('flab/tools/says/main.ts', code)
  bench.write('flab/workspaces/x.yaml', file('hi'))
  await page.setViewportSize({ width: 1440, height: 900 })
  await open(page, bench)
  const form = await settings(page, 'Says')
  await form.getByLabel('Tone').selectOption('kind')
  await save(page)
  const both = '{"greeting":"hi","tone":"kind"}'
  await expect(said(page)).toHaveText(both)

  const bar = page.getByRole('group', { name: 'Arranging' })
  const press = (name: string) => bar.getByRole('button', { name }).click()
  const place = async (where: string) => {
    await page.getByRole('button', { name: 'Says', exact: true }).focus()
    await page.keyboard.press('Enter')
    const dialog = page.getByRole('dialog')
    await dialog.getByLabel('Where').selectOption({ label: where })
    await dialog.getByLabel('Panel').selectOption({ label: 'Mine' })
    await dialog.getByRole('button', { name: 'Move', exact: true }).click()
    await expect(dialog).toHaveCount(0)
  }
  await page.getByRole('button', { name: 'Arrange', exact: true }).click()
  // Moved and split, what the file sets and what you set are both still there.
  for (const where of ['Below', 'Right of', 'As a tab with']) {
    await place(where)
    await expect(said(page)).toHaveText(both)
  }
  await press('Undo')
  await expect(said(page)).toHaveText(both)
  await press('Redo')
  await press('Done')
  await saved(page)
  await page.reload()
  await expect(said(page)).toHaveText(both)
  expect(kept(bench).settings).toEqual({ code: { tone: 'kind' } })
  expect(JSON.stringify(kept(bench).yours)).not.toContain('greeting')

  // A second one is another panel, with none of them.
  await command(page, 'Another Says')
  await expect(page.locator('iframe[title="Says"]')).toHaveCount(2)
  const frames = page.locator('iframe[title="Says"]')
  const texts = async () =>
    Promise.all([0, 1].map((n) => frames.nth(n).contentFrame().locator('body').textContent()))
  await expect
    .poll(async () => (await texts()).sort())
    .toEqual([both, '{"greeting":"","tone":"calm"}'].sort())
})

test('a panel that is added after one was removed gets none of its settings', async ({
  page,
  create,
}) => {
  const bench = await create()
  writePanel(bench, 'says', says)
  bench.write('flab/tools/says/main.ts', code)
  bench.write(
    'flab/workspaces/x.yaml',
    'title: X\nlayout:\n  columns:\n    - panels: [{ id: list, tool: flab/run-list }]\n' +
      '    - panels: [{ id: says, tool: local/says }]\n',
  )
  await open(page, bench)
  const form = await settings(page, 'Says')
  await form.getByLabel('Tone').selectOption('kind')
  await save(page)
  const kind = '{"greeting":"","tone":"kind"}'
  await expect(said(page)).toHaveText(kind)

  const bar = page.getByRole('group', { name: 'Arranging' })
  const press = (name: string) => bar.getByRole('button', { name }).click()
  const remove = async () => {
    await page.getByRole('button', { name: 'Says', exact: true }).focus()
    await page.keyboard.press('Delete')
    await expect(page.locator('iframe[title="Says"]')).toHaveCount(0)
  }
  await page.getByRole('button', { name: 'Arrange', exact: true }).click()
  await remove()
  await press('Undo')
  await expect(said(page)).toHaveText(kind)
  await remove()
  await press('Done')

  await saved(page)
  await page.reload()
  await page.getByRole('button', { name: 'Arrange', exact: true }).click()
  await press('Add a panel')
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Tool').selectOption({ label: 'Says' })
  await dialog.getByRole('button', { name: 'Add' }).click()
  await expect(said(page)).toHaveText('{"greeting":"","tone":"calm"}')
})
