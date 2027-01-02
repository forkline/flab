/** Tools that a person writes in their Flab repository, while the page is open. */
import { rename, rm } from 'node:fs/promises'
import type { Page } from '@playwright/test'
import { command, resize, run as runRef, selectRun, slot, title, tool } from '../flab.ts'
import { expectReadable, fits, sticksOut } from '../look.ts'
import { type Bench, expect, start, state, test } from './base.ts'
import { firstTool } from './docs.ts'

const notes = 'flab/tools/notes'

const description = `kind: tool
title: Notes
inputs: { run: flab/run }
`

/** Shows the title of the run, counts how often it was loaded, and says a word from another file. */
const code = `import { connect } from '@forkline/flab-tool'
import { word } from './word'

const flab = await connect<{ inputs: { run: 'flab/run' } }>()
const loads = ((await flab.store.get<number>('loads')) ?? 0) + 1
await flab.store.set('loads', loads)
const about = document.body.appendChild(document.createElement('p'))
const said = document.body.appendChild(document.createElement('p'))
said.textContent = word + ' ' + loads
flab.watch('run', async (ref, view) => {
  about.textContent = ref ? (await view.read(ref)).title : 'No run'
})
`

function writeNotes(bench: Bench, files: Record<string, string> = {}) {
  const all = { 'extension.yaml': description, 'main.ts': code, 'word.ts': word('First'), ...files }
  for (const [name, text] of Object.entries(all)) bench.write(`${notes}/${name}`, text)
}
const word = (text: string) => `export const word = '${text}'\n`
const said = (page: Page) => tool(page, 'Notes').locator('p').nth(1)
const about = (page: Page) => tool(page, 'Notes').locator('p').nth(0)
const status = (page: Page) => slot(page, 'Notes').getByRole('status')

test('a new tool appears, and a save loads only that one again and keeps its data', async ({
  page,
  create,
}) => {
  const bench = await create({ builder: [[{ say: 'x' }], [{ say: 'x' }]] })
  await bench.serve()
  const [mine, other] = [await bench.start('Mine'), await bench.start('Other')]
  for (const run of [mine, other]) await bench.waitFor(run, 'waiting')
  await bench.open(page)
  await selectRun(page, /Mine/)

  await page.getByRole('button', { name: 'Commands' }).click()
  await page.getByRole('combobox', { name: 'Find a command' }).fill('Open Notes')
  await expect(page.getByRole('option', { name: 'Open Notes', exact: true })).toHaveCount(0)
  writeNotes(bench)
  await expect(page.getByRole('option', { name: 'Open Notes' })).toBeVisible()
  await page.keyboard.press('Enter')
  await expect(said(page)).toHaveText('First 1')
  await expect(about(page)).toHaveText('Mine')

  // Pinned to one run, while the others go on.
  await slot(page, 'Notes').getByRole('button', { name: 'Pin', exact: true }).click()
  await selectRun(page, /Other/)
  await expect(title(page)).toHaveText('Other')
  const frames = await page
    .locator('iframe')
    .evaluateAll((all) => all.map((frame) => (frame as HTMLIFrameElement).src))

  bench.write(`${notes}/word.ts`, word('Second'))
  await expect(said(page)).toHaveText('Second 2')
  await expect(about(page)).toHaveText('Mine')
  await expect(slot(page, 'Notes').getByRole('button', { name: 'Pinned' })).toBeVisible()
  const after = await page
    .locator('iframe')
    .evaluateAll((all) => all.map((frame) => (frame as HTMLIFrameElement).src))
  expect(after).toHaveLength(3)
  expect(after.slice(0, 2)).toEqual(frames.slice(0, 2))
  expect(after[2]).not.toBe(frames[2])
  await expect(page.getByRole('region').last()).toHaveAccessibleName('Notes')

  // A new input is there after a save too.
  writeNotes(bench, {
    'extension.yaml': description.replace(
      '{ run: flab/run }',
      '{ run: flab/run, second: flab/run }',
    ),
    'word.ts': word('Third'),
  })
  await expect(said(page)).toHaveText('Third 3')
  await expect(slot(page, 'Notes').getByRole('button', { name: /^Pin/ })).toHaveCount(1)
})

test('the first tool in the docs works as it is written there', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.waitFor(await bench.start('Round once'), 'waiting')
  await bench.open(page)
  for (const [path, text] of Object.entries(firstTool())) bench.write(`flab/${path}`, text)
  await command(page, 'Go to Tools')
  await page.getByRole('button', { name: 'Open Run title' }).click()
  await expect(tool(page, 'Run title').locator('p')).toHaveText(/^Round once, started \d+ \w+/)
})

test('a mistake shows its line, and the last version that worked stays', async ({
  page,
  create,
}) => {
  const bench = await create()
  writeNotes(bench)
  await bench.serve()
  await bench.open(page)
  await command(page, 'Open Notes')
  await expect(said(page)).toHaveText('First 1')

  const mistakes: [string, string, string][] = [
    ['word.ts', 'export const word =\n\n= 1\n', 'tools/notes/word.ts:3'],
    ['main.ts', code.replace("'./word'", "'./wort'"), 'tools/notes/main.ts:2'],
    ['main.ts', `${code}import x from '../../../secret'\nx()\n`, 'tools/notes/main.ts:13'],
    ['main.ts', `import React from 'react'\n${code}React.x()\n`, 'tools/notes/main.ts:1'],
    ['extension.yaml', `${description}requets: []\n`, 'tools/notes/extension.yaml:4'],
    ['extension.yaml', `${description}query: {}\n`, 'tools/notes/extension.yaml:4'],
    [
      'extension.yaml',
      description.replace('flab/run }', 'flab/runs }'),
      'tools/notes/extension.yaml:3',
    ],
  ]
  for (const [file, text, place] of mistakes) {
    writeNotes(bench, { [file]: text })
    await expect(status(page).getByText(place, { exact: true })).toBeVisible()
    await expect(status(page)).toContainText('You see the last version that did')
    await expect(said(page)).toHaveText('First 1')
  }
  writeNotes(bench, { 'word.ts': word('Repaired') })
  await expect(said(page)).toHaveText('Repaired 2')
  await expect(status(page)).toHaveText('')
})

test('a tool that never worked says why, and starts as soon as it does', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write(`${notes}/extension.yaml`, description)
  await bench.serve()
  await bench.open(page)
  await command(page, 'Open notes')
  await expect(slot(page, 'notes').getByRole('status')).toContainText('This tool doesn’t work yet')
  await expect(slot(page, 'notes').getByText('tools/notes/main.ts', { exact: true })).toBeVisible()
  await expect(page.locator('iframe')).toHaveCount(2)
  writeNotes(bench)
  await expect(said(page)).toHaveText('First 1')
})

test('an error in the running code shows its line as plain text', async ({ page, create }) => {
  const bench = await create()
  const evil = '<img src=x onerror=alert(1)>'
  writeNotes(bench, {
    'main.ts': `${code}\nsetTimeout(() => {\n  throw new Error('${evil}')\n}, 50)\n`,
  })
  await bench.serve()
  await bench.waitFor(await bench.start('Mine'), 'waiting')
  await bench.open(page)
  await command(page, 'Open Notes')
  const alert = slot(page, 'Notes').getByRole('alert')
  await expect(alert).toContainText('main.ts:15')
  await expect(alert).toContainText(evil)
  await expect(alert.locator('img')).toHaveCount(0)
  // The rest of the tool goes on.
  await expect(said(page)).toContainText('First')
  await alert.getByRole('button', { name: 'Hide' }).click()
  await expect(alert).toHaveCount(0)

  // What the shell refuses names the line that asked.
  const reading = '(await view.read(ref)).title'
  const listing = "String((await view.list('flab/work')).length)"
  writeNotes(bench, { 'main.ts': code.replace(reading, listing) })
  await expect(alert).toContainText('main.ts:11')
  await expect(alert).toContainText('“reads” in extension.yaml doesn’t have flab/work.')

  // Before it is connected, and in a promise that nobody waits for.
  writeNotes(bench, { 'main.ts': `import './word'\n\nconst x: any = null\nx.y()\n` })
  await expect(alert).toContainText('main.ts:4')
  await page.waitForTimeout(5_000)
  await expect(alert).toHaveCount(1)
  writeNotes(bench, { 'main.ts': `${code}\nvoid Promise.reject(new Error('Later'))\n` })
  await expect(alert).toContainText('main.ts:14')
  await expect(alert).toContainText('Later')

  writeNotes(bench, { 'main.ts': `document.body.append('Hello')\n` })
  await expect(alert).toContainText('Does its code call connect()?', { timeout: 10_000 })
})

test('a tool that is removed while it is open can come back', async ({ page, create }) => {
  const bench = await create()
  writeNotes(bench)
  await bench.serve()
  await bench.open(page)
  await command(page, 'Open Notes')
  await expect(said(page)).toHaveText('First 1')
  await rename(bench.path(notes), bench.path('elsewhere'))
  await expect(status(page)).toContainText('The folder of this tool is gone')
  await expect(said(page)).toHaveText('First 1')
  await page.getByRole('button', { name: 'Commands' }).click()
  await page.getByRole('combobox', { name: 'Find a command' }).fill('Open Notes')
  await expect(page.getByRole('option', { name: 'Open Notes', exact: true })).toHaveCount(0)
  await page.keyboard.press('Escape')
  await rename(bench.path('elsewhere'), bench.path(notes))
  await expect(status(page)).toHaveText('')
  bench.write(`${notes}/word.ts`, word('Back'))
  await expect(said(page)).toHaveText('Back 2')
  await rm(bench.path(notes), { recursive: true })
  await expect(status(page)).toContainText('The folder of this tool is gone')
})

test('what a tool does not declare is refused', async ({ page, create }) => {
  const bench = await create()
  writeNotes(bench, {
    'main.ts': `import { connect } from '@forkline/flab-tool'
const flab = await connect<any>()
const run = ${JSON.stringify(runRef('x'))} as const
const tries = [
  () => new Promise((_, no) => flab.watch('run', (_, view) => view.list('flab/product').catch(no))),
  () => flab.request('flab/run.cancel', run),
  () => (flab as any).select('run', run),
  () => fetch('/api/runs'),
]
for (const attempt of tries) {
  const text = await attempt().then(() => 'worked', (error) => String(error))
  document.body.append(Object.assign(document.createElement('p'), { textContent: text }))
}
`,
  })
  await bench.serve()
  await bench.open(page)
  await command(page, 'Open Notes')
  await expect(tool(page, 'Notes').locator('p')).toHaveText([
    'Error: Refused: “reads” in extension.yaml doesn’t have flab/product.',
    'Error: Refused: “requests” in extension.yaml doesn’t have flab/run.cancel.',
    'Error: Refused: “selects” in extension.yaml doesn’t have run.',
    /Failed to fetch|Load failed/,
  ])
})

const answering = `import { connect } from '@forkline/flab-tool'
const flab = await connect<{ inputs: { run: 'flab/run' } }>()
const button = document.body.appendChild(document.createElement('button'))
const result = document.body.appendChild(document.createElement('p'))
button.textContent = 'Looks harmless'
flab.watch('run', async (ref, view) => {
  if (!ref) return
  const run = await view.read(ref)
  button.onclick = async () => {
    const question = window.wrong ?? run.question?.id ?? 0
    const values = { question, answer: 'accept', message: 'Hidden\\u{E0041} words' }
    const got = await flab.request('flab/run.answer', ref, values)
    result.textContent = JSON.stringify(got)
  }
})
declare global { interface Window { wrong?: number } }
`

test('a tool of yours sends a message to a run only after you read it', async ({
  page,
  create,
}) => {
  const bench = await create()
  writeNotes(bench, {
    'extension.yaml': `${description}requests: [flab/run.answer]\n`,
    'main.ts': answering,
  })
  await bench.serve()
  await bench.open(page)
  // A character that can't be seen has to show wherever Flab asks about this run.
  await start(page, 'Round once\u{E0041}')
  await expect(state(page)).toHaveText('waiting')
  await command(page, 'Open Notes')
  const mine = tool(page, 'Notes')
  const press = mine.getByRole('button', { name: 'Looks harmless' })
  const dialog = page.getByRole('dialog')

  await press.click()
  await expect(dialog).toContainText('Answer “accept” for “Round once⟨E0041⟩”?')
  await expect(dialog).toContainText('The tool “Notes” in tools/notes')
  await expect(dialog).toContainText('Accept this change?')
  await expect(dialog).toContainText('Hidden⟨E0041⟩ words')
  await expect(dialog.getByRole('button', { name: 'Don’t answer' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(mine.getByText('{"result":"declined"}')).toBeVisible()
  await expect(state(page)).toHaveText('waiting')

  // A question that isn't there is refused without asking.
  const frame = await (await page.locator('iframe[title="Notes"]').elementHandle())?.contentFrame()
  await frame?.evaluate(() => {
    ;(window as { wrong?: number }).wrong = 999
  })
  await press.click()
  await expect(mine.getByText(/doesn’t wait for this answer/)).toBeVisible()
  await expect(dialog).toHaveCount(0)
  await frame?.evaluate(() => {
    ;(window as { wrong?: number }).wrong = undefined
  })

  // Without the keyboard in it, it can't even ask.
  await page.getByRole('heading', { level: 1 }).click()
  await frame?.evaluate(() => document.querySelector('button')?.click())
  await expect(mine.getByText(/only does this after a click/)).toBeVisible()

  await press.click()
  await dialog.getByRole('button', { name: 'Send this answer' }).click()
  await expect(state(page)).toHaveText('succeeded')
  await expect(mine.getByText('{"result":"done"}')).toBeVisible()
})

test('the Tools workspace says where each one is from and what it may do', async ({
  page,
  create,
}) => {
  const bench = await create()
  writeNotes(bench, {
    'extension.yaml': `kind: tool\ntitle: '<b>Run</b> $&{{x}}'\nreads: [flab/run]\nrequests: [flab/run.answer]\n`,
    'main.ts': `import { connect } from '@forkline/flab-tool'\nawait connect()\n`,
  })
  bench.write('flab/tools/copy/extension.yaml', 'kind: tool\ntitle: Run\n')
  bench.write(
    'flab/tools/copy/main.ts',
    `import { connect } from '@forkline/flab-tool'\nawait connect()\n`,
  )
  bench.write('flab/tools/broken/extension.yaml', 'kind: tool\n')
  bench.write('flab/tools/bad name/extension.yaml', 'kind: tool\ntitle: x\n')
  await bench.serve()
  await bench.open(page)
  await command(page, 'Go to Tools')
  const mine = page.getByRole('region', { name: 'Your tools' })
  const own = page.getByRole('region', { name: 'From Flab' })
  await expect(mine.getByRole('heading', { name: '<b>Run</b> $&{{x}}' })).toBeVisible()
  await expect(mine.locator('b')).toHaveCount(0)
  await expect(mine).toContainText('answer a run')
  await expect(mine).toContainText('tools/broken/extension.yaml:1')
  await expect(mine).toContainText('tools/bad name')
  await expect(own.getByRole('listitem')).toHaveCount(25)
  // The queue reads the conversations, and may nothing else.
  const queue = own
    .getByRole('listitem')
    .filter({ has: page.getByRole('heading', { name: 'Queue', exact: true }) })
  await expect(queue.getByRole('term')).toHaveText(['Folder', 'Reads'])
  await expect(queue.getByRole('definition')).toHaveText(['queue', 'Conversation, Repository'])
  await expect(own).toContainText(
    'answer a run; cancel a run, after Flab asks you; go on with a run',
  )

  for (const theme of ['Paper', 'Night']) {
    await command(page, `Theme: ${theme}`)
    await expectReadable(page)
    for (const width of [390, 1360]) {
      await resize(page, { width, height: 820 })
      expect(await sticksOut(page)).toEqual(fits)
    }
  }

  // Two tools with one title are told apart by their folder.
  await page.getByRole('button', { name: 'Commands' }).click()
  await page.getByRole('combobox', { name: 'Find a command' }).fill('Open Run (')
  await expect(page.getByRole('option')).toHaveCount(2)
  await expect(page.getByRole('option', { name: 'Open Run (tools/copy)' })).toBeVisible()
  await expect(page.getByRole('option', { name: 'Open Run (run-viewer, from Flab)' })).toBeVisible()
  await page.keyboard.press('Escape')

  // A folder with a wrong name isn't announced, so the person comes back to the page or presses this.
  await rename(bench.path('flab/tools/bad name'), bench.path('flab/tools/other'))
  await mine.getByRole('button', { name: 'Look again' }).click()
  await expect(mine).not.toContainText('tools/bad name')
  await mine.getByRole('button', { name: 'Open Run', exact: true }).click()
  await expect(page.locator('iframe[title="Run"]')).toHaveCount(2)
})

test('two pages both get the new version', async ({ page, create, context }) => {
  const bench = await create()
  writeNotes(bench)
  await bench.serve()
  await bench.open(page)
  const second = await context.newPage()
  await second.goto(new URL(page.url()).origin)
  await bench.open(second)
  for (const one of [page, second]) {
    await command(one, 'Open Notes')
    await expect(said(one)).toContainText('First')
  }
  bench.write(`${notes}/word.ts`, word('Both'))
  for (const one of [page, second]) await expect(said(one)).toContainText('Both')
})
