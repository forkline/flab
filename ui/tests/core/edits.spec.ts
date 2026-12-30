/** Tools that somebody makes, changes and takes back without leaving Flab. */
import { execFile } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { promisify } from 'node:util'
import type { Page } from '@playwright/test'
import { command, selectRun, slot, title, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { expect, test, viewer } from './base.ts'
import { approve, type Bench, write } from './bench.ts'
import { panels, sharingTool } from './docs.ts'
import {
  choose,
  dialog,
  file,
  fill,
  form,
  goTo,
  log,
  makeCost,
  makePods,
  preview,
  save,
} from './forms.ts'
import { cost, fakeKubectl, pod, pods, runs, setPods, writePanel } from './panels.ts'

const ui = join(import.meta.dirname, '../..')
const docs = (name: string) => panels()[`tools/${name}/extension.yaml`] ?? ''

test('the form makes “Cost by factory” exactly as it is in the documents', async ({
  page,
  create,
}) => {
  const bench = await create({
    builder: [[{ cost: 0.25 }, write('right')]],
    reviewer: approve(1).map((turn) => [{ cost: 0.1 }, ...turn]),
  })
  await bench.serve(undefined, [])
  await bench.waitFor(await bench.start(), 'waiting')
  await bench.open(page)
  await makeCost(page)
  await expect(file(page)).toHaveText(docs('cost'), { useInnerText: true })
  const shown = tool(page, 'Cost by factory').getByRole('listitem')
  await expect(shown).toHaveText([/feature.*\$0\.35/])
  expect(existsSync(bench.path('flab/tools'))).toBe(false)

  await save(page)
  expect(readFileSync(bench.path('flab/tools/cost/extension.yaml'), 'utf8')).toBe(docs('cost'))
  expect(log(bench)[0]).toBe('Add the panel cost')
})

test('the form makes “Pods” exactly as it is in the documents', async ({ page, create }) => {
  const bench = await create()
  fakeKubectl(bench)
  setPods(bench, pod('web-2', 'Pending'), pod('web-1', 'Running'))
  await bench.serve(undefined, [])
  await bench.open(page)
  await makePods(page)
  await expect(file(page)).toHaveText(docs('pods'), { useInnerText: true })
  await preview(page).getByRole('button', { name: 'Look at it' }).click()
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(tool(page, 'Pods').getByRole('listitem')).toHaveText([/web-1/, /web-2/])
  await save(page)
  expect(readFileSync(bench.path('flab/tools/pods/extension.yaml'), 'utf8')).toBe(docs('pods'))
  await command(page, 'Open Pods')
  // In its panel: the preview has the same title, and can still be there.
  const kept = slot(page, 'Pods').frameLocator('iframe')
  await expect(kept.getByRole('listitem')).toHaveText([/web-1/, /web-2/])
})

test('the form makes a board exactly as it is in the documents', async ({ page, create }) => {
  const bench = await create()
  await bench.serve(undefined, [])
  await bench.waitFor(await bench.start('Round it once'), 'waiting')
  await bench.open(page)
  await goTo(page, 'tools/new')
  await fill(page, 'Title', 'My work')
  await fill(page, 'Folder', 'work')
  await choose(page, 'Show', 'flab/work')
  await fill(page, 'Follow one more kind', 'flab/product')
  // It starts with a table, whose columns are something else.
  await choose(page, 'Show it as', 'board')
  await expect(tool(page, 'My work').getByRole('list', { name: 'open 1' })).toBeVisible()
  await expect(form(page).getByText('Columns that are always there')).toBeVisible()
  await fill(page, 'Add a column', 'closed')
  await fill(page, 'Add a column', 'open')
  await form(page).getByRole('button', { name: 'Move open forward' }).click()
  await expect(file(page)).toContainText('order: [open, closed]')
  await fill(page, 'Add a column', 'done')
  await expect(form(page).getByText('The `state` of a `flab/work` is never `done`.')).toBeVisible()
  for (const word of ['done', 'open', 'closed']) {
    await form(page)
      .getByRole('button', { name: `Remove ${word}` })
      .click()
  }
  await choose(page, 'A column for each', 'state')
  await choose(page, 'Second line', 'next_step')
  await fill(page, 'Let others follow a kind', 'flab/work')
  await expect(file(page)).toHaveText(docs('work'), { useInnerText: true })
  await save(page)
  expect(yaml(bench, 'work')).toBe(docs('work'))
  // And back to a table, which needs columns of its own.
  await goTo(page, 'tools/edit/work')
  await choose(page, 'Show it as', 'table')
  await choose(page, 'Add a column', 'title')
  await expect(file(page)).toContainText('table: { columns: [title] }')
})

/** What was asked of the fake `kubectl`. */
const asked = (bench: Bench) => {
  const file = bench.path('home/asked')
  return existsSync(file) ? readFileSync(file, 'utf8').trim().split('\n') : []
}
const yaml = (bench: Bench, name: string) =>
  readFileSync(bench.path(`flab/tools/${name}/extension.yaml`), 'utf8')
const saveButton = (page: Page) => form(page).getByRole('button', { name: 'Save', exact: true })

/** Everything that a panel has on the screen, as the browser drew it. */
async function drawn(page: Page, name: string) {
  const frame = slot(page, name).locator('iframe')
  await expect(slot(page, name).locator('iframe:not(.starting)')).toBeVisible()
  const text = await tool(page, name).locator('body').innerText()
  // The mouse and the focus aren't part of it.
  await page.mouse.move(0, 0)
  // A ring around the panel with the focus shows in its corners.
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
  // Nor is the font that stands in until the theme's own is there.
  await tool(page, name)
    .locator('body')
    .evaluate(async () => {
      await document.fonts.ready
      // And two frames, so that what is there has been painted.
      await new Promise((painted) => requestAnimationFrame(() => requestAnimationFrame(painted)))
    })
  return { text, picture: await frame.screenshot({ animations: 'disabled' }) }
}

async function withRuns(create: (options: object) => Promise<Bench>) {
  const bench = await create({
    builder: [
      [{ cost: 0.25 }, write('right')],
      [{ cost: 0.5 }, write('right')],
    ],
    reviewer: approve(2).map((turn) => [{ cost: 0.1 }, ...turn]),
  })
  for (const name of ['Round the total once', 'Say hello']) {
    await bench.waitFor(await bench.start(name), 'waiting')
  }
  return bench
}

test('a command in a preview asks first, and doesn’t run again when you type', async ({
  page,
  create,
}) => {
  const bench = await create()
  fakeKubectl(bench)
  setPods(bench, pod('web-2', 'Pending'), pod('web-1', 'Running'))
  await bench.serve(undefined, [])
  await bench.open(page)
  await makePods(page)
  expect(asked(bench)).toEqual([])
  await preview(page).getByRole('button', { name: 'Look at it' }).click()
  await expect(dialog(page)).toContainText('kubectl get pods --namespace={product} -o json')
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  const rows = tool(page, 'Pods').getByRole('listitem')
  await expect(rows).toHaveText([/web-1/, /web-2/])
  expect(asked(bench)).toHaveLength(1)

  // The fields come from what it printed.
  const field = form(page).getByLabel('Second line')
  const known = field.locator('xpath=following-sibling::datalist/option')
  await expect(known.first()).toBeAttached()
  expect(
    await known.evaluateAll((all) => all.map((one) => (one as HTMLOptionElement).value)),
  ).toEqual(['metadata.name', 'status.phase', 'status.startTime'])
  await fill(page, 'Second line', 'status.startTime')
  await expect(rows.first()).toContainText('2026')
  const typed = form(page).getByLabel('When there is nothing, say')
  await typed.pressSequentially('No pods here', { delay: 120 })
  await fill(page, 'Sort by', 'status.phase')
  await expect(rows).toHaveText([/web-2/, /web-1/])
  expect(asked(bench)).toHaveLength(1)

  // This does run it. Another command asks first, although the tool has a yes: who writes it isn't done.
  await tool(page, 'Pods').getByRole('button', { name: 'Run again' }).click()
  await expect.poll(() => asked(bench)).toHaveLength(2)
  await fill(page, 'Command', 'kubectl get pods --all --namespace={product} -o json')
  await expect(preview(page).getByRole('button', { name: 'Look at it' })).toBeVisible()
  expect(asked(bench)).toHaveLength(2)
})

test('the preview is the same as the saved panel', async ({ page, create }) => {
  const bench = await withRuns(create)
  await bench.serve(undefined, [])
  await bench.open(page)
  await goTo(page, 'tools/new')
  await fill(page, 'Title', 'All runs')
  await choose(page, 'Group by', '')
  await choose(page, 'Show it as', 'table')
  for (const name of ['title', 'state', 'cost']) await choose(page, 'Add a column', name)
  await expect(tool(page, 'All runs').getByRole('row')).toHaveCount(3)
  const size = await slot(page, 'All runs').boundingBox()
  const before = await drawn(page, 'All runs')
  await save(page)
  await goTo(page, 'tools/edit/all-runs')
  await expect(tool(page, 'All runs').getByRole('row')).toHaveCount(3)
  expect(await slot(page, 'All runs').boundingBox()).toMatchObject({ width: size?.width })
  const after = await drawn(page, 'All runs')
  expect(after.text).toBe(before.text)
  await goTo(page, 'tools')
  await command(page, 'Open All runs')
  await expect(tool(page, 'All runs').getByRole('row')).toHaveCount(3)
  expect((await drawn(page, 'All runs')).text).toBe(before.text)
})

test('every earlier state comes back, also after the tool was removed', async ({
  page,
  create,
}) => {
  const bench = await create()
  const first = `# Mine, don't touch\n${cost.replace('group: factory', 'group: factory # each one')}`
  writePanel(bench, 'cost', first)
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await goTo(page, 'tools/edit/cost')
  await fill(page, 'Title', 'What it costs')
  await expect(file(page)).toContainText('# each one')
  await save(page)
  const second = first.replace('Cost by factory', 'What it costs')
  expect(yaml(bench, 'cost')).toBe(second)

  await goTo(page, 'tools')
  await page.getByRole('button', { name: 'Remove What it costs' }).click()
  await expect(dialog(page)).toContainText('Removed tools/cost/extension.yaml')
  await dialog(page).getByRole('button', { name: 'Remove it' }).click()
  await expect(page.getByRole('region', { name: 'Removed tools' })).toContainText('tools/cost')
  expect(existsSync(bench.path('flab/tools/cost'))).toBe(false)

  await page.getByRole('link', { name: 'History of cost' }).click()
  const changes = page.getByRole('main').locator('ol > li')
  await expect(changes).toHaveCount(3)
  await expect(changes.first()).toContainText('It isn’t there now')
  for (const [at, text, count] of [
    [1, second, 4],
    [3, first, 5],
  ] as const) {
    await changes.nth(at).getByRole('button').click()
    await dialog(page).getByRole('button', { name: 'Go back to this' }).click()
    await expect(dialog(page)).toHaveCount(0)
    await expect(changes).toHaveCount(count)
    await expect(changes.first()).toContainText('This is what you have')
    expect(yaml(bench, 'cost')).toBe(text)
  }
  expect(log(bench)).toHaveLength(6)
  expect(bench.git('flab', 'status', '--porcelain')).toBe('')
})

test('a file that changed on the disk is never replaced without a word', async ({
  page,
  create,
}) => {
  const bench = await create()
  writePanel(bench, 'cost', cost)
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await goTo(page, 'tools/edit/cost')
  await fill(page, 'Title', 'From the form')
  const theirs = cost.replace('Cost by factory', 'From the editor')
  writePanel(bench, 'cost', theirs)
  await saveButton(page).click()
  const conflict = form(page).getByRole('alert')
  await expect(conflict).toContainText('From the editor')
  await expect(conflict).toContainText('From the form')
  expect(yaml(bench, 'cost')).toBe(theirs)

  await conflict.getByRole('button', { name: 'Put mine over it' }).click()
  await expect(dialog(page)).toContainText('Flab makes two commits')
  await dialog(page).getByRole('button', { name: 'Save it' }).click()
  await expect(dialog(page)).toHaveCount(0)
  expect(yaml(bench, 'cost')).toBe(cost.replace('Cost by factory', 'From the form'))
  expect(bench.git('flab', 'show', 'HEAD~1:tools/cost/extension.yaml')).toBe(theirs.trim())
})

test('a mistake is at its field, in the words of `flab check`', async ({ page, create }) => {
  const bench = await create()
  writePanel(bench, 'cost', cost)
  await bench.serve(undefined, [])
  await bench.open(page)
  await goTo(page, 'tools/edit/cost')
  await expect(slot(page, 'Cost by factory')).toBeVisible()
  await fill(page, 'At most', '5000')
  const field = form(page).getByLabel('At most')
  await expect(field).toHaveAttribute('aria-invalid', 'true')
  await expect(field).toHaveAccessibleDescription(/limit.*5000.*from 1 to 1000/)
  await expect(preview(page)).toContainText('This is the last preview without a mistake.')
  await saveButton(page).press('Enter')
  await expect(dialog(page)).toHaveCount(0)
  await expect(field).toBeFocused()
  expect(yaml(bench, 'cost')).toBe(cost)

  const words = await field.evaluate(
    (field) => document.getElementById(field.getAttribute('aria-describedby') ?? '')?.textContent,
  )
  writePanel(bench, 'cost', cost.replace('group: factory', 'group: factory\n  limit: 5000'))
  const said = await bench
    .flab('check', bench.path('flab'))
    .catch((error) => JSON.parse(error.stdout))
  const message = /`limit`[^"]*?\./.exec(JSON.stringify(said))?.[0]
  expect(words).toContain(message ?? 'nothing found')
})

test('“Turn into code” gives a tool that shows the same', async ({ page, create }) => {
  const bench = await withRuns(create)
  writePanel(bench, 'runs', runs.replace(', started, cost, seconds', ', cost'))
  await bench.serve(undefined, [])
  await bench.open(page)
  const rows = tool(page, 'Latest runs').getByRole('row')
  await command(page, 'Open Latest runs')
  await expect(rows).toHaveCount(3)
  // The same twice in a row, so that it isn't a picture of something half painted.
  let before = await drawn(page, 'Latest runs')
  await expect(async () => {
    const again = await drawn(page, 'Latest runs')
    const isSame = again.picture.equals(before.picture)
    before = again
    expect(isSame).toBe(true)
  }).toPass()

  await goTo(page, 'tools/edit/runs')
  await form(page).getByRole('button', { name: 'Turn into code' }).click()
  await expect(dialog(page)).toContainText('tools/runs/main.ts')
  await dialog(page).getByRole('button', { name: 'Turn it into code' }).click()
  await expect(dialog(page)).toHaveCount(0)
  expect(yaml(bench, 'runs')).not.toContain('query')
  expect(readFileSync(bench.path('flab/tools/runs/main.ts'), 'utf8')).toContain('await panel({')

  await page.reload()
  await command(page, 'Open Latest runs')
  await expect(rows).toHaveCount(3)
  // Under load a frame can be there before it's painted, so this looks until both are the same.
  let after = before
  try {
    await expect(async () => {
      after = await drawn(page, 'Latest runs')
      expect(after.text).toBe(before.text)
      expect(after.picture.equals(before.picture)).toBe(true)
    }).toPass({ timeout: 15_000 })
  } catch (error) {
    for (const [title, { picture }] of Object.entries({ before, after })) {
      await test.info().attach(title, { body: picture, contentType: 'image/png' })
      writeFileSync(test.info().outputPath(`${title}.png`), picture)
    }
    throw error
  }

  await goTo(page, 'tools/edit/runs')
  await expect(page.getByRole('main')).toContainText('This tool is code')
})

test('your own copy of the run viewer takes its place, until you go back', async ({
  page,
  create,
}) => {
  test.setTimeout(90_000)
  const bench = await create()
  await bench.serve(undefined, [])
  await bench.waitFor(await bench.start(), 'waiting')
  await bench.open(page)
  await selectRun(page, /Answer right/)
  await expect(title(page)).toHaveText('Answer right')

  await goTo(page, 'tools')
  const flab = page.getByRole('region', { name: 'From Flab' })
  await flab.getByRole('button', { name: 'Make your own copy of Run', exact: true }).click()
  await expect(dialog(page)).toContainText('New tools/run-viewer/extension.yaml')
  await dialog(page).getByRole('button', { name: 'Make the copy' }).click()
  const back = page.getByRole('button', { name: 'Back to the original of Run', exact: true })
  await expect(back).toBeVisible()
  expect(log(bench)[0]).toBe("Copy Flab's tool run-viewer")

  // Change it, with the programs that are here already.
  const copy = bench.path('flab/tools/run-viewer')
  mkdirSync(join(copy, 'node_modules'))
  const { devDependencies } = JSON.parse(readFileSync(join(copy, 'package.json'), 'utf8'))
  for (const name of Object.keys(devDependencies)) {
    const from = name === 'marked' ? 'tool' : 'tools/run-viewer'
    mkdirSync(dirname(join(copy, 'node_modules', name)), { recursive: true })
    symlinkSync(join(ui, from, 'node_modules', name), join(copy, 'node_modules', name))
  }
  const manifest = yaml(bench, 'run-viewer')
  bench.write(
    'flab/tools/run-viewer/extension.yaml',
    manifest.replace('title: Run', 'title: My run'),
  )
  const app = readFileSync(join(copy, 'src/RunViewer.svelte'), 'utf8')
  bench.write(
    'flab/tools/run-viewer/src/RunViewer.svelte',
    `${app}\n<footer>Changed by me</footer>\n`,
  )
  // Not execFileSync: while that waits, the test's own time limit can't say so. It says it only
  // later, at another line, when Flab is stopped already and the page says that it isn't answering.
  await test.step('build the copy with Vite', () =>
    promisify(execFile)(
      process.execPath,
      [join(copy, 'node_modules/vite/bin/vite.js'), 'build', '--logLevel=error'],
      { cwd: copy, env: bench.env, timeout: 60_000 },
    ))

  await goTo(page, 'runs')
  const mine = tool(page, 'My run')
  await expect(mine.getByText('Changed by me')).toBeVisible()
  await expect(mine.getByRole('heading', { level: 1 })).toHaveText('Answer right')
  // It isn't Flab's own any more, so Flab says what it did.
  await mine.getByRole('button', { name: 'Accept', exact: true }).click()
  await expect(page.getByText('You answered “accept” for “Answer right”.')).toBeVisible()
  await expect(dialog(page)).toHaveCount(0)

  await goTo(page, 'tools')
  await page.getByRole('button', { name: 'Back to the original of My run' }).click()
  await expect(dialog(page)).toContainText('node_modules')
  await dialog(page).getByRole('button', { name: 'Remove my copy' }).click()
  await expect(
    flab.getByRole('button', { name: 'Make your own copy of Run', exact: true }),
  ).toBeVisible()
  await goTo(page, 'runs')
  await expect(title(page)).toHaveText('Answer right')
  await expect(viewer(page).getByText('Changed by me')).toHaveCount(0)
  expect(existsSync(join(copy, 'extension.yaml'))).toBe(false)
  // What was changed by hand went into a commit first.
  expect(bench.git('flab', 'show', 'HEAD~1:tools/run-viewer/src/RunViewer.svelte')).toContain(
    'by me',
  )
})

test('the history of a shared thing, and what was asked for', async ({ page, create }) => {
  const bench = await create()
  for (const [path, text] of Object.entries(sharingTool())) bench.write(`flab/${path}`, text)
  fakeKubectl(bench)
  setPods(bench, pod('web-1', 'Running'))
  writePanel(bench, 'pods', pods)
  await bench.serve(undefined, [])
  await bench.start()
  await bench.open(page)
  await selectRun(page, /Answer right/)
  await command(page, 'Open Run notes')
  await tool(page, 'Run notes').getByLabel('New note').fill('Half a <b>cent</b>\u202e')
  await tool(page, 'Run notes').getByLabel('New note').press('Enter')
  await goTo(page, 'tools')
  const shared = page.getByRole('region', { name: 'Shared things' })
  await shared.getByRole('listitem').getByRole('button').click()
  await dialog(page).getByRole('button', { name: 'History' }).click()
  const versions = page.getByRole('main').locator('ol > li')
  await expect(versions).toHaveCount(1)
  await expect(versions).toContainText('Made')
  await expect(versions).toContainText('by the tool local/run-notes')
  await expect(versions).toContainText('Half a <b>cent</b>')
  expect(await versions.innerText()).not.toContain('\u202e')

  await goTo(page, 'tools/journal')
  await expect(page.getByText('Nobody has asked for an action of a tool yet.')).toBeVisible()
  await command(page, 'Open Pods')
  await slot(page, 'Pods').getByRole('button', { name: 'Look at it' }).click()
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  await tool(page, 'Pods').getByRole('button', { name: /web-1/ }).click()
  await command(page, 'Restart: web-1')
  await goTo(page, 'tools/journal')
  await expect(versions).toHaveText([/Restart.*you, in Flab’s page.*Done/s])
})

test('a panel without a mouse, on a phone', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  const bench = await create()
  await bench.serve(undefined, [])
  await bench.open(page)
  await goTo(page, 'tools/new')
  const now = () => page.evaluate(() => (document.activeElement as HTMLElement)?.textContent)
  await expect(form(page).getByLabel('Title')).toBeVisible()
  await page.keyboard.press('Tab')
  await page.keyboard.type('Runs by state')
  await page.keyboard.press('Tab')
  await expect(form(page).getByLabel('Folder')).toHaveValue('runs-by-state')
  await expect(form(page).getByLabel('Folder')).toBeFocused()
  await page.keyboard.press('Tab')
  await page.keyboard.press('Tab')
  await page.keyboard.type('flab/product')
  // Enter takes the kind. It doesn't save the form.
  await page.keyboard.press('Enter')
  await expect(form(page).getByLabel('Kind', { exact: true })).toHaveValue('flab/product')
  await expect(form(page).getByLabel('Follow one more kind')).toBeFocused()
  await expect(form(page).getByLabel('Follow one more kind')).toHaveValue('')
  await expect(dialog(page)).toHaveCount(0)
  await expect(file(page)).toContainText('inputs: { product: flab/product }')
  for (let steps = 0; steps < 40 && (await now()) !== 'Save'; steps++) {
    await page.keyboard.press('Tab')
  }
  await page.keyboard.press('Enter')
  await expect(dialog(page).getByRole('button', { name: 'Leave it as it is' })).toBeFocused()
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  await expect(dialog(page)).toHaveCount(0)
  expect(yaml(bench, 'runs-by-state')).toContain('title: Runs by state')
})

for (const theme of ['paper', 'night'])
  for (const width of [390, 1440])
    test(`everything fits and can be read, in ${theme} at ${width}`, async ({ page, create }) => {
      await page.setViewportSize({ width, height: 844 })
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      const bench = await create()
      const long = 'A_very_long_name_without_any_place_to_break_it_into_two_line'
      writePanel(bench, 'runs', runs.replace('Latest runs', long).replace('limit: 50', 'limit: 0'))
      writePanel(bench, 'pods', pods)
      bench.commit('flab')
      await bench.serve(undefined, [])
      await bench.open(page)
      const look = async () => {
        await expectReadable(page)
        expect(await sticksOut(page)).toEqual(fits)
        if (width < 760) expect(await lowControls(page)).toEqual([])
      }
      await goTo(page, 'tools')
      await expect(page.getByRole('link', { name: 'Change Pods', exact: true })).toBeVisible()
      await look()
      await goTo(page, 'tools/edit/runs')
      await expect(form(page).locator('[aria-invalid]')).toHaveCount(1)
      await look()
      await goTo(page, 'tools/edit/pods')
      await expect(slot(page, 'Pods')).toBeVisible()
      await look()
      await fill(page, 'Title', long)
      await saveButton(page).click()
      await expect(dialog(page)).toBeVisible()
      await look()
      await page.keyboard.press('Escape')
      await goTo(page, 'tools/history/pods')
      await expect(page.getByText('This is what you have')).toBeVisible()
      await look()
    })

test('what you wrote is still there after you looked at something else', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve(undefined, [])
  await bench.open(page)
  await makeCost(page)
  await goTo(page, 'tools')
  await page.getByRole('link', { name: 'Make a panel' }).click()
  await expect(form(page).getByLabel('Title')).toHaveValue('Cost by factory')
  await form(page).getByRole('button', { name: 'Start again' }).click()
  await expect(form(page).getByLabel('Title')).toHaveValue('')
})

test('the copy of the run viewer names the versions that Flab uses', () => {
  const read = (path: string) => readFileSync(join(ui, path), 'utf8')
  const { devDependencies } = JSON.parse(read('tools/run-viewer/copy/package.json'))
  const catalog = read('pnpm-workspace.yaml')
  for (const [name, version] of Object.entries(devDependencies)) {
    expect(catalog).toMatch(
      new RegExp(`^  "?${name}"?: ${String(version).replace(/[.^]/g, '\\$&')}$`, 'm'),
    )
  }
})

test('a tool whose save lost its reply is never called declined', async ({ page, create }) => {
  const bench = await create()
  writePanel(bench, 'cost', cost)
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await goTo(page, 'tools/edit/cost')
  await fill(page, 'Title', 'Saved unseen')
  await saveButton(page).click()
  await page.route('**/api/**', async (route) => {
    if (!route.request().postData()?.includes('"agree"')) return route.fallback()
    await route.fetch()
    await route.abort()
  })
  await dialog(page).getByRole('button', { name: 'Save it' }).click()
  await expect(dialog(page).getByRole('alert')).toContainText('Flab doesn’t answer')
  expect(yaml(bench, 'cost')).toContain('Saved unseen')
  await page.keyboard.press('Escape')
  await expect(page.getByRole('main')).toContainText('nobody knows whether it happened')
})

test('a panel of tickets reads work items only if the form is told to', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve(undefined, [])
  await bench.open(page)
  await goTo(page, 'tools/new')
  await fill(page, 'Title', 'Mine')
  await choose(page, 'Show', 'flab/ticket')
  const notes = form(page).getByRole('checkbox', { name: /Also read my work items/ })
  await notes.check()
  await expect(file(page)).toContainText('reads: [flab/work]')
  await notes.uncheck()
  await expect(file(page)).not.toContainText('reads')
  await notes.check()
  await choose(page, 'Show', 'flab/run')
  await expect(file(page)).not.toContainText('reads')
  await expect(notes).toHaveCount(0)
})
