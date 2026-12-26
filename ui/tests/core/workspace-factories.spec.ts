/** The Factories workspace and the control room, with a real core. */
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { command, resize, selectRun, slot, tool } from '../flab.ts'
import { type Bench, expect, runsOf, start, test, viewer } from './base.ts'
import { bigFactory, workers } from './big-factory.ts'

const list = (page: Page) => tool(page, 'Factories')
const drawing = (page: Page) => tool(page, 'Drawing')
const file = (page: Page) => tool(page, 'File')
const field = (page: Page) => file(page).getByRole('textbox')
const status = (page: Page) => file(page).locator('#status')
const stage = (page: Page, name: string) =>
  drawing(page).getByRole('button', { name: new RegExp(`^${name}`, 'i') })
const PATH = 'flab/factories/feature/factory.yaml'
const read = (bench: Bench) => readFileSync(bench.path(PATH), { encoding: 'utf8' })

/** `first` is the factory that the list begins with. */
async function open(bench: Bench, page: Page, first = 'feature') {
  await bench.serve(undefined, [])
  await bench.openToday(page)
  await command(page, 'Go to Factories')
  await expect(field(page)).toHaveValue(new RegExp(`name: ${first}`))
}

test('a stage is marked in the drawing and in the file, from either side', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(bench, page)
  await expect(list(page).getByRole('button', { name: /feature/ })).toContainText('3 stages')
  // Who works, what is checked, where a person is asked, and every way back with its limit.
  await expect(stage(page, 'build')).toContainText('builder')
  await expect(stage(page, 'build')).toContainText('test')
  await expect(stage(page, 'ship')).toContainText('Asks you')
  await expect(stage(page, 'review')).toContainText('changes: back to build, up to 3 visits')

  await stage(page, 'review').click()
  await expect(status(page)).toContainText('Stage review is marked, line 5.')
  await expect(file(page).locator('#gutter .stage')).toHaveCount(1)

  // And the other way: the line of the caret.
  await field(page).click({ position: { x: 40, y: 8 + 20 * 5 + 10 } })
  await expect(status(page)).toContainText('Stage ship is marked, line 6.')
  await expect(stage(page, 'ship')).toHaveAttribute('aria-current', 'step')
  await field(page).press('ArrowUp')
  await field(page).press('ArrowUp')
  await expect(stage(page, 'build')).toHaveAttribute('aria-current', 'step')
})

test('typing shows mistakes, stays as a draft, and is saved as a commit that you see', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(bench, page)
  const before = read(bench)
  const save = file(page).getByRole('button', { name: 'Save…' })
  await expect(save).toHaveAttribute('aria-disabled', 'true')

  await field(page).click()
  await field(page).press('Control+End')
  // Enter keeps the indentation.
  await field(page).pressSequentially('  docs: { worker: writer, next: done }')
  await field(page).press('Enter')
  await field(page).pressSequentially('x')
  await expect(field(page)).toHaveValue(/next: done }\n {2}x$/)
  await field(page).press('Backspace')
  await field(page).press('Backspace')
  await field(page).press('Backspace')

  const mistake = file(page).getByRole('button', { name: /Line 7: There is no worker `writer`/ })
  await expect(mistake).toBeVisible()
  await expect(file(page).locator('#gutter .wrong')).toHaveCount(1)
  // The drawing follows the typing.
  await expect(stage(page, 'docs')).toContainText('writer')
  await expect(save).toHaveAttribute('aria-disabled', 'true')
  await mistake.click()
  await expect(field(page)).toBeFocused()
  // Tab leaves the field.
  await field(page).press('Tab')
  await expect(field(page)).not.toBeFocused()

  await page.reload()
  await expect(field(page)).toHaveValue(/writer/)
  await expect(drawing(page).locator('#note')).toContainText('your draft')
  expect(read(bench)).toBe(before)

  // Corrected, it can be saved.
  await field(page).fill(before.replace('Accept this change?', 'Ship it?'))
  await expect(status(page)).toContainText('No mistakes.')
  await expect(save).toHaveAttribute('aria-disabled', 'false')
  await save.click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('Ship it?')
  await dialog.getByRole('button', { name: 'Save it' }).click()
  await expect(status(page)).toContainText('Saved with a commit.')
  expect(read(bench)).toContain('Ship it?')
  expect(bench.git('flab', 'log', '-1', '--format=%s')).toBe('Change the factory feature')
})

test('a draft can be thrown away, and a change in your editor shows', async ({ page, create }) => {
  const bench = await create()
  await open(bench, page)
  const before = read(bench)
  await field(page).fill(before.replace('Accept this change?', 'Mine?'))
  await file(page).getByRole('button', { name: 'Throw away draft' }).click()
  await expect(field(page)).toHaveValue(before)
  await expect(status(page)).toContainText('The draft is gone.')
  // And there is a way back, also in a new page.
  await page.reload()
  await press(page, 'Bring back what was thrown away')
  await expect(field(page)).toHaveValue(/Mine\?/)
  await press(page, 'Throw away draft')
  await expect(field(page)).toHaveValue(before)

  // Without a draft, the file is shown as it is, a little later.
  bench.write(PATH, before.replace('Accept this change?', 'Theirs?'))
  await expect(field(page)).toHaveValue(/Theirs\?/, { timeout: 15_000 })
})

test('a run shows in the drawing, with the plan that it pinned', async ({ page, create }) => {
  const bench = await create()
  const run = await bench.start()
  await bench.waitFor(run, 'waiting')
  await open(bench, page)
  await drawing(page).getByLabel('Run').selectOption({ index: 1 })
  const note = drawing(page).locator('#note')
  await expect(note).toHaveText('Waiting for you at ship.')
  await expect(stage(page, 'build')).toContainText('1 of 3 visits')
  await expect(stage(page, 'ship')).toContainText('waiting')

  await field(page).fill(read(bench).replace('reviewer,', 'builder,'))
  await expect(status(page)).toContainText('No mistakes.')
  // A draft isn't the file yet.
  await expect(note).toHaveText('Waiting for you at ship.')
  bench.write(PATH, read(bench).replace('reviewer,', 'builder,'))
  await expect(note).toContainText('The file has another plan now than this run.', {
    timeout: 15_000,
  })
  await expect(stage(page, 'review')).toContainText('reviewer')

  // The same stages with another limit, or another one to begin with, are a difference too.
  const same = read(bench).replace('review: { worker: builder,', 'review: { worker: reviewer,')
  bench.write(PATH, `limits: { visits: 5 }\n${same}`)
  await expect(note).toContainText('a limit of 3 visits, and the file says 5 now.', {
    timeout: 15_000,
  })
  bench.write(PATH, same.replace('start: build', 'start: review'))
  await expect(note).toContainText('The file has another plan now than this run.', {
    timeout: 15_000,
  })
})

test('25 stages stay readable, without lines on top of each other', async ({ page, create }) => {
  const bench = await create()
  bench.write('flab/factories/big/factory.yaml', bigFactory())
  for (const [name, text] of workers) bench.write(`flab/factories/big/workers/${name}.md`, text)
  bench.commit('flab')
  await open(bench, page, 'big')
  await expect(drawing(page).locator('li')).toHaveCount(27 - 1)
  const boxes = await drawing(page)
    .locator('li')
    .evaluateAll((items) => items.map((item) => item.getBoundingClientRect().toJSON()))
  for (const [at, box] of boxes.entries()) {
    for (const other of boxes.slice(at + 1)) expect(box.bottom <= other.top).toBe(true)
  }
  expect(Math.min(...boxes.slice(0, 25).map((box) => box.width))).toBeGreaterThan(200)
})

test('the control room sorts runs, and shows spending against limits of one run', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.open(page)
  await page.getByRole('button', { name: 'Start a run' }).click()
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByLabel('Cost')).toBeHidden()
  await dialog.getByLabel('What to do').fill('Answer right')
  await dialog.getByText('Limits for this run').click()
  await dialog.getByLabel('Tokens').fill('many')
  await dialog.getByRole('button', { name: 'Start the run' }).click()
  await expect(dialog.getByRole('alert')).toHaveText(
    'The limit on tokens has to be a whole number.',
  )
  await dialog.getByLabel('Tokens').fill('1000000')
  await dialog.getByLabel('Time spent working').fill('2h')
  await dialog.getByRole('button', { name: 'Start the run' }).click()

  const runs = tool(page, 'Runs')
  await expect(runs.getByRole('heading', { name: 'Waiting for you (1)' })).toBeVisible()
  await expect(runs.getByRole('heading', { name: /Working|Finished/ })).toHaveCount(0)
  const spending = viewer(page).locator('.spending')
  await expect(spending).toContainText(/Cost\s*unknown, no limit/)
  await expect(spending).toContainText(/Tokens\s.*limit 1M/)
  await expect(spending).toContainText(/Worked\s.*limit 2 h/)
  await expect(spending).toContainText('build 1 of 3')

  // The row with the keyboard keeps it when the run goes on to another group.
  const row = runs.getByRole('button', { name: /Answer right/ })
  await row.focus()
  const [{ ref }] = await runsOf(bench)
  await bench.flab('answer', ref.id, 'accept')
  await expect(runs.getByRole('heading', { name: 'Finished (1)' })).toBeVisible()
  await expect(row).toBeFocused()
  await start(page, 'Answer right again')
  await expect(runs.getByRole('heading', { level: 2 })).toHaveCount(2)
  await selectRun(page, /Answer right.*Succeeded/i)
  await expect(viewer(page).getByRole('heading', { level: 1 })).toHaveText('Answer right')
})

const end = async (page: Page, typed: string) => {
  await field(page).click()
  await field(page).press('Control+End')
  await field(page).pressSequentially(typed)
}
const another = (bench: Bench) => {
  bench.write('flab/factories/other/factory.yaml', 'name: other\n')
  bench.commit('flab')
}
const pick = (page: Page, name: string) =>
  list(page)
    .getByRole('button', { name: new RegExp(`^${name}`) })
    .click()
const draftOf = (bench: Bench) => join(bench.data, 'drafts/factories/feature.json')
const press = (page: Page, name: string) => file(page).getByRole('button', { name }).click()

/** Holds what matches until the returned function is called. */
async function hold(page: Page, url: string | RegExp, which: (body: string | null) => boolean) {
  const { promise, resolve } = Promise.withResolvers<void>()
  await page.route(url, async (route) => {
    if (which(route.request().postData())) await promise
    await route.continue()
  })
  return resolve
}

test('a draft that was changed in another tab is neither saved nor thrown away unseen', async ({
  page,
  context,
  create,
}) => {
  const bench = await create()
  another(bench)
  await open(bench, page)
  const second = await context.newPage()
  await second.goto(page.url())
  await expect(field(second)).toHaveValue(/name: feature/)

  await page.bringToFront()
  const release = await hold(page, '**/factories/feature/draft', () => true)
  await end(page, '# mine')
  await second.bringToFront()
  await end(second, '# theirs')
  await expect.poll(() => existsSync(draftOf(bench))).toBe(true)
  await expect.poll(() => readFileSync(draftOf(bench), 'utf8')).toContain('# theirs')
  await page.bringToFront()
  release()
  await expect(file(page).getByRole('alert')).toContainText('changed somewhere else')

  await press(page, 'Save…')
  await expect(status(page)).toContainText('Not saved: the draft was changed somewhere else.')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await press(page, 'Throw away draft')
  await expect(status(page)).toContainText('Not thrown away')
  expect(readFileSync(draftOf(bench), 'utf8')).toContain('# theirs')

  // Looking at another factory drops nothing.
  await pick(page, 'other')
  await expect(status(page)).toContainText('What you typed into feature isn’t kept yet.')
  await pick(page, 'feature')
  await expect(field(page)).toHaveValue(/# mine/)
  await expect(file(page).getByRole('alert')).toContainText('changed somewhere else')
})

test('what Flab doesn’t have yet is neither saved nor forgotten', async ({ page, create }) => {
  const bench = await create()
  another(bench)
  await open(bench, page)
  await page.route('**/factories/feature/draft', (route) => route.abort())
  await end(page, '# typed')
  await expect(status(page)).toContainText('Your draft isn’t kept yet.')
  await press(page, 'Save…')
  await expect(status(page)).toContainText('Flab doesn’t have what you typed yet.')
  await expect(page.getByRole('dialog')).toHaveCount(0)

  await pick(page, 'other')
  await expect(status(page)).toContainText('What you typed into feature isn’t kept yet.')
  await page.unroute('**/factories/feature/draft')
  await pick(page, 'feature')
  await expect(field(page)).toHaveValue(/# typed/)
  await expect.poll(() => existsSync(draftOf(bench))).toBe(true)
})

test('a factory that was left and arrives late doesn’t take the place of the next one', async ({
  page,
  create,
}) => {
  const bench = await create()
  another(bench)
  await open(bench, page)
  await page.route('**/factories/feature/draft', (route) => route.abort())
  await end(page, '# typed')
  await expect(status(page)).toContainText('Your draft isn’t kept yet.')

  // The file of the other one waits for what was thrown away from it.
  const late = /\/stored\/flab\/factory-file\?key=thrown(\+|%20)other/
  const release = await hold(page, late, () => true)
  const asked = page.waitForRequest(late)
  await pick(page, 'other')
  await asked
  await pick(page, 'feature')
  await expect(field(page)).toHaveValue(/# typed/)
  const answered = page.waitForResponse(late)
  release()
  await (await answered).finished()
  await end(page, ' and more')
  await expect(field(page)).toHaveValue(/# typed and more/)
  await expect(field(page)).toHaveAccessibleName('factory.yaml of feature')
})

test('a file keeps its kind of line breaks', async ({ page, create }) => {
  const bench = await create()
  const before = read(bench).replaceAll('\n', '\r\n')
  bench.write(PATH, before)
  bench.commit('flab')
  await open(bench, page)
  await end(page, 'x')
  await expect.poll(() => existsSync(draftOf(bench))).toBe(true)
  await field(page).press('Backspace')
  await expect(file(page).locator('header p')).toContainText('as committed')
  await expect(file(page).getByRole('button', { name: 'Throw away draft' })).toBeHidden()

  await field(page).fill(before.replaceAll('\r', '').replace('Accept this change?', 'Ship it?'))
  await expect(status(page)).toContainText('No mistakes.')
  await press(page, 'Save…')
  await page.getByRole('dialog').getByRole('button', { name: 'Save it' }).click()
  await expect(status(page)).toContainText('Saved with a commit.')
  expect(read(bench)).toBe(before.replace('Accept this change?', 'Ship it?'))
  expect(bench.git('flab', 'log', '-1', '--numstat', '--format=')).toMatch(/^1\s+1\s/)
})

test('another factory, chosen while saving, stays itself', async ({ page, create }) => {
  const bench = await create()
  another(bench)
  await open(bench, page)
  const release = await hold(page, '**/api/factories/feature', () => true)
  const kept = page.waitForResponse('**/factories/feature/draft')
  await end(page, '# x')
  await kept
  await press(page, 'Save…')
  await pick(page, 'other')
  await expect(field(page)).toHaveValue('name: other\n')
  release()
  await page.waitForTimeout(500)
  await end(page, '# y')
  await expect(field(page)).toHaveAttribute('aria-label', 'factory.yaml of other')
  await expect(file(page).locator('header p')).toContainText('factories/other/')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  // And Save still answers. It says that it looks disabled, as there are mistakes. Only once the
  // other button is there, as that moves Save.
  await expect(file(page).locator('header p')).toContainText('a draft')
  await file(page).getByRole('button', { name: 'Save…' }).click({ force: true })
  await expect(status(page)).toContainText('Correct the mistakes first.')
})

test('what you type is sent at once, and stays while a draft is thrown away', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(bench, page)
  await end(page, '#')
  await page.getByRole('button', { name: 'Close File' }).click()
  await expect.poll(() => existsSync(draftOf(bench))).toBe(true)

  // What you closed stays closed after a reload.
  await page.reload()
  await page.getByRole('button', { name: 'Put back' }).click()
  await expect(field(page)).toHaveValue(/#$/)
  const release = await hold(
    page,
    '**/factories/feature/draft',
    (body) => !body?.includes('"text"'),
  )
  await press(page, 'Throw away draft')
  await end(page, ' typed meanwhile')
  release()
  await expect(status(page)).toContainText('What you typed since is a new one.')
  await expect(field(page)).toHaveValue(/# typed meanwhile$/)
  await expect.poll(() => readFileSync(draftOf(bench), 'utf8')).toContain('typed meanwhile')
})

test('a panel that follows two things has one button to pin it', async ({ page, create }) => {
  const bench = await create()
  another(bench)
  await open(bench, page)
  await stage(page, 'review').click()
  const pin = slot(page, 'File').getByRole('button', { name: /^Pin/ })
  await expect(pin).toHaveText('Pin')
  await pin.click()
  await expect(pin).toHaveText('Pinned')
  // Both are pinned, so neither the factory nor the stage moves it.
  await pick(page, 'other')
  await expect(field(page)).toHaveAttribute('aria-label', 'factory.yaml of feature')
  await pin.click()
  await expect(field(page)).toHaveAttribute('aria-label', 'factory.yaml of other')

  await resize(page, { width: 390, height: 844 })
  await page.getByRole('group', { name: 'Panels' }).getByRole('button', { name: 'File' }).click()
  await expect(pin).toHaveCount(1)
  // The title is whole.
  const title = slot(page, 'File').getByRole('heading', { name: 'File' })
  expect(await title.evaluate((one) => one.scrollWidth <= one.clientWidth)).toBe(true)
})

test('a panel of which only one thing is pinned says so', async ({ page, create }) => {
  const bench = await create()
  await open(bench, page)
  await stage(page, 'review').click()
  await slot(page, 'File').getByRole('button', { name: 'More about File' }).click()
  const menu = page.getByRole('dialog')
  await menu.getByRole('radio', { name: 'Always the one it shows now' }).first().check()
  await page.keyboard.press('Escape')

  const pin = slot(page, 'File').getByRole('button', { name: /^Pin/ })
  await expect(pin).toHaveText('Pin the rest')
  await expect(pin).toHaveAttribute('aria-pressed', 'mixed')

  await resize(page, { width: 390, height: 844 })
  await page.getByRole('group', { name: 'Panels' }).getByRole('button', { name: 'File' }).click()
  const title = slot(page, 'File').getByRole('heading', { name: 'File' })
  expect(await title.evaluate((one) => one.scrollWidth <= one.clientWidth)).toBe(true)

  await pin.click()
  await expect(pin).toHaveText('Pinned')
  await expect(pin).toHaveAttribute('aria-pressed', 'true')
})
