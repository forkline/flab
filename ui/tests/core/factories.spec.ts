/**
 * What a tool can do with a factory: keep a draft and ask to save it, where the person sees the
 * commit first. And `flab.choose`, which selects in the tool that another one follows.
 */
import { readFileSync, rmSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { command, resize, selectRun, slot, title, tool } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'

const editor = `import { connect } from '@forkline/flab-tool'

const flab = await connect<{}>()
const factory = { connection: 'local', kind: 'flab/factory', id: 'feature' } as const
const add = (tag: string, text = '') =>
  Object.assign(document.body.appendChild(document.createElement(tag)), { textContent: text })
const about = add('p')
const change = add('button', 'Change')
const save = add('button', 'Save')
const said = add('output')
let read: any
flab.watch(async (_, view) => {
  read = await view.read(factory)
  about.textContent = (read.draft ? 'draft ' : 'no draft ') + read.revision
})
change.onclick = async () => {
  const text = (read.draft ?? read).text.replace('Accept this change?', 'Ship it <b>now</b>?')
  const values = { revision: read.revision, text, base: read.base }
  said.textContent = (await flab.request('flab/factory.draft', factory, values)).result
}
save.onclick = async () => {
  said.textContent = 'asking'
  const answer = await flab.request('flab/factory.save', factory, { revision: read.revision })
  said.textContent = answer.result
}
`

async function open(bench: Bench, page: Page, name: string) {
  await bench.serve()
  await bench.open(page)
  await command(page, `Open ${name}`)
}

test('a tool keeps a draft, and the person sees the commit before it is made', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write(
    'flab/tools/editor/extension.yaml',
    'kind: tool\ntitle: Editor\nreads: [flab/factory]\n' +
      'requests: [flab/factory.draft, flab/factory.save]\n',
  )
  bench.write('flab/tools/editor/main.ts', editor)
  await open(bench, page, 'Editor')
  const file = () =>
    readFileSync(bench.path('flab/factories/feature/factory.yaml'), { encoding: 'utf8' })
  const frame = tool(page, 'Editor')
  const about = frame.locator('p')
  const said = frame.locator('output')
  const press = (name: string) => frame.getByRole('button', { name, exact: true }).click()
  const dialog = page.getByRole('dialog')
  // Nothing says when a file was changed by hand, so the page is loaded again.
  const reload = async () => {
    await page.reload()
    await command(page, 'Open Editor')
  }

  await expect(about).toHaveText('no draft 0')
  const before = file()
  await press('Change')
  await expect(about).toHaveText('draft 1')
  await press('Save')
  await expect(dialog).toContainText('Save the factory “feature”?')
  await expect(dialog).toContainText('The tool “Editor” asks for this.')
  // Text from the file is text.
  await expect(dialog).toContainText('Ship it <b>now</b>?')
  await expect(dialog.locator('b', { hasText: 'now' })).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(said).toHaveText('declined')
  expect(file()).toBe(before)

  await press('Save')
  await dialog.getByRole('button', { name: 'Save it' }).click()
  await expect(said).toHaveText('done')
  await expect(about).toHaveText('no draft 2')
  expect(file()).toContain('Ship it <b>now</b>?')
  expect(bench.git('flab', 'log', '-1', '--format=%s')).toBe('Change the factory feature')

  // The file changes underneath a draft.
  const theirs = before.replace('Accept this change?', 'Theirs?')
  bench.write('flab/factories/feature/factory.yaml', before)
  bench.commit('flab')
  await reload()
  await expect(about).toHaveText('no draft 2')
  await press('Change')
  await expect(about).toHaveText('draft 3')
  bench.write('flab/factories/feature/factory.yaml', theirs)
  await press('Save')
  await expect(dialog).toContainText('The file changed since your draft began')
  await dialog.getByRole('button', { name: 'Decide later' }).click()
  await expect(said).toHaveText('declined')
  await expect(about).toHaveText('draft 3')

  await press('Save')
  await dialog.getByRole('button', { name: 'Put mine over it' }).click()
  await dialog.getByRole('button', { name: 'Save it' }).click()
  await expect(said).toHaveText('done')
  expect(file()).toContain('Ship it <b>now</b>?')
  expect(bench.git('flab', 'show', 'HEAD~1:factories/feature/factory.yaml')).toBe(theirs.trim())

  // And the other way: the file stays, and the draft goes.
  bench.write('flab/factories/feature/factory.yaml', before)
  bench.commit('flab')
  await reload()
  await expect(about).toHaveText('no draft 4')
  await press('Change')
  await expect(about).toHaveText('draft 5')
  bench.write('flab/factories/feature/factory.yaml', theirs)
  await press('Save')
  await dialog.getByRole('button', { name: 'Take the file, and forget mine' }).click()
  await expect(said).toHaveText('declined')
  await expect(about).toHaveText('no draft 6')
  expect(file()).toBe(theirs)
})

/** The tool that keeps a draft, open, with a draft that it just made. */
async function withDraft(bench: Bench, page: Page) {
  bench.write(
    'flab/tools/editor/extension.yaml',
    'kind: tool\ntitle: Editor\nreads: [flab/factory]\n' +
      'requests: [flab/factory.draft, flab/factory.save]\n',
  )
  bench.write('flab/tools/editor/main.ts', editor)
  await open(bench, page, 'Editor')
  const frame = tool(page, 'Editor')
  await expect(frame.locator('p')).toHaveText('no draft 0')
  await frame.getByRole('button', { name: 'Change', exact: true }).click()
  await expect(frame.locator('p')).toHaveText('draft 1')
  return frame
}

test('a save whose reply is lost is never called declined', async ({ page, create }) => {
  const bench = await create()
  const frame = await withDraft(bench, page)
  const said = frame.locator('output')
  const dialog = page.getByRole('dialog')
  const isLost = true
  // Flab does what it is asked, and the answer to the yes never arrives.
  await page.route('**/api/factories/feature/save', async (route) => {
    if (!isLost || !route.request().postData()?.includes('"agree"')) return route.continue()
    await route.fetch()
    await route.abort()
  })
  await frame.getByRole('button', { name: 'Save', exact: true }).click()
  await dialog.getByRole('button', { name: 'Save it' }).click()
  await expect(dialog.getByRole('alert')).toContainText('Flab doesn’t answer')
  expect(bench.git('flab', 'log', '-1', '--format=%s')).toBe('Change the factory feature')
  await page.keyboard.press('Escape')
  await expect(said).toHaveText('unknown')

  // Asking again, once Flab is back, says that it is done.
  await expect(frame.locator('p')).toHaveText('no draft 2')
  await frame.getByRole('button', { name: 'Change', exact: true }).click()
  await expect(frame.locator('p')).toHaveText('draft 3')
  await frame.getByRole('button', { name: 'Save', exact: true }).click()
  await expect(said).toHaveText('done')
})

test('a save that is asked again after a lost reply goes through', async ({ page, create }) => {
  const bench = await create()
  const frame = await withDraft(bench, page)
  const dialog = page.getByRole('dialog')
  let isLost = true
  await page.route('**/api/factories/feature/save', async (route) => {
    if (!isLost || !route.request().postData()?.includes('"agree"')) return route.continue()
    isLost = false
    await route.fetch()
    await route.abort()
  })
  await frame.getByRole('button', { name: 'Save', exact: true }).click()
  await dialog.getByRole('button', { name: 'Save it' }).click()
  await expect(dialog.getByRole('alert')).toContainText('Flab doesn’t answer')
  await dialog.getByRole('button', { name: 'Save it' }).click()
  await expect(frame.locator('output')).toHaveText('done')
  expect(bench.git('flab', 'log', '--format=%s').split('\n')).toHaveLength(2)
})

test('the questions about saving fit on a phone', async ({ page, create }) => {
  const bench = await create()
  const frame = await withDraft(bench, page)
  await resize(page, { width: 360, height: 700 })
  const dialog = page.getByRole('dialog')
  const fits = async (...buttons: string[]) => {
    const box = await dialog.boundingBox()
    expect(box && box.x >= 0 && box.x + box.width <= 360 && box.height <= 700).toBe(true)
    expect(await dialog.evaluate((one) => one.scrollWidth <= one.clientWidth)).toBe(true)
    for (const name of buttons) {
      await expect(dialog.getByRole('button', { name })).toBeInViewport({ ratio: 1 })
    }
  }
  await frame.getByRole('button', { name: 'Save', exact: true }).click()
  await expect(dialog).toContainText('Save the factory')
  await fits('Save it', 'Leave it as it is')
  await page.keyboard.press('Escape')

  const file = 'flab/factories/feature/factory.yaml'
  const before = readFileSync(bench.path(file), { encoding: 'utf8' })
  bench.write(file, before.replace('Accept this change?', `Theirs ${'and long '.repeat(20)}?`))
  await frame.getByRole('button', { name: 'Save', exact: true }).click()
  await expect(dialog).toContainText('The file changed since your draft began')
  await fits('Take the file, and forget mine', 'Put mine over it', 'Decide later')
})

const chooser = `import { connect } from '@forkline/flab-tool'

const flab = await connect<{ inputs: { run: 'flab/run' } }>()
const add = (tag: string, text = '') =>
  Object.assign(document.body.appendChild(document.createElement(tag)), { textContent: text })
const about = add('p')
const choose = add('button', 'Choose the other')
const said = add('output')
const unasked = add('em')
let other: any
flab.watch('run', async (ref, view) => {
  const runs = await view.list('flab/run')
  other = runs.find((one) => one.ref.id !== ref?.id)?.ref
  // Without a click or a key, before anybody touched this tool.
  if (ref && !unasked.textContent) unasked.textContent = String(await flab.choose('run', other))
  about.textContent = ref ? (await view.read(ref)).title : 'No run'
})
choose.onclick = async () => (said.textContent = String(await flab.choose('run', other)))
`

test('the start form offers only factories that are in a commit', async ({ page, create }) => {
  const bench = await create()
  bench.write('flab/factories/draft/factory.yaml', 'name: draft\nstart: a\n')
  await bench.serve()
  await bench.open(page)
  await page.getByRole('button', { name: 'Start a run' }).click()
  const offered = page.getByRole('dialog').getByLabel('Factory').locator('option')
  await expect(offered.filter({ hasText: 'feature, its latest version' })).toHaveCount(1)
  await expect(offered.filter({ hasText: 'draft' })).toHaveCount(0)
})

test('a tool chooses in the one that it follows, after a click in it', async ({ page, create }) => {
  const bench = await create({ builder: [[{ say: 'x' }], [{ say: 'x' }]] })
  bench.write(
    'flab/tools/chooser/extension.yaml',
    'kind: tool\ntitle: Chooser\ninputs: { run: flab/run }\nreads: [flab/run]\n',
  )
  bench.write('flab/tools/chooser/main.ts', chooser)
  await bench.serve()
  for (const text of ['Mine', 'Other']) await bench.waitFor(await bench.start(text), 'waiting')
  await bench.open(page)
  await selectRun(page, /Mine/)
  await command(page, 'Open Chooser')
  const frame = tool(page, 'Chooser')
  await expect(frame.locator('p')).toHaveText('Mine')
  await expect(frame.locator('em')).toHaveText('false')
  await expect(title(page)).toHaveText('Mine')

  await frame.getByRole('button', { name: 'Choose the other' }).click()
  await expect(frame.locator('output')).toHaveText('true')
  await expect(frame.locator('p')).toHaveText('Other')
  await expect(title(page)).toHaveText('Other')

  // Pinned, it follows nothing.
  await slot(page, 'Chooser').getByRole('button', { name: 'Pin', exact: true }).click()
  await frame.getByRole('button', { name: 'Choose the other' }).click()
  await expect(frame.locator('output')).toHaveText('false')
  await expect(title(page)).toHaveText('Other')
})

test('without any factory, a button leads to the one that comes with Flab', async ({
  page,
  create,
}) => {
  const bench = await create()
  rmSync(bench.path('flab/factories'), { recursive: true })
  bench.commit('flab')
  await bench.serve()
  await bench.open(page)
  await page.goto(new URL('/#factories', page.url()).href)
  await page.getByRole('button', { name: 'Use Flab’s first factory' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Get ready')
})
