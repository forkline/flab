/**
 * Commands of a tool in the page: the question, and what the tool gets back. Every command is
 * harmless and ends by itself. What the core does with them is in
 * `crates/flab/tests/runs/named_commands.rs`.
 */
import { existsSync, readFileSync } from 'node:fs'
import type { CommandResult, Flab } from '@forkline/flab-tool'
import type { Page } from '@playwright/test'
import { command, selectRun, slot, tool } from '../flab.ts'
import { expectReadable, fits, frameOf, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { commandTool } from './docs.ts'

declare global {
  interface Window {
    flab: Flab<{ inputs: { run: 'flab/run' } }>
    answers: CommandResult[]
  }
}

/** Says each word it gets in brackets. */
const say = `for word in "$@"; do printf '[%s]' "$word"; done\n`
/** Writes a line every 20 ms for at most 12 seconds. */
const ticks = 'for i in $(seq 600); do echo tick >> "$HOME/ticks"; sleep 0.02; done\n'

const description = `kind: tool
title: Tasks
inputs: { run: flab/run }
commands:
  say: bash say.sh {text}
  other: echo other
  ticks: bash ticks.sh
  slow: { run: sleep 15, seconds: 1 }
`

/** Does nothing by itself. The tests use its `flab`. */
const code = `import { connect } from '@forkline/flab-tool'
window.flab = await connect()
window.answers = []
document.body.textContent = 'Ready'
`

function writeTasks(bench: Bench, files: Record<string, string> = {}) {
  const all = { 'extension.yaml': description, 'main.ts': code, 'say.sh': say, 'ticks.sh': ticks }
  for (const [name, text] of Object.entries({ ...all, ...files })) {
    bench.write(`flab/tools/tasks/${name}`, text)
  }
}

const ready = (page: Page) => expect(tool(page, 'Tasks').getByText('Ready')).toBeVisible()

async function openTasks(page: Page) {
  await command(page, 'Open Tasks')
  await ready(page)
}

/**
 * Writes other files for the open tool and waits until the page has loaded it anew. Flab answers for
 * the new version before the page hears of it, so the page from before can get a question about it,
 * which goes away with that page.
 */
async function rewriteTasks(page: Page, bench: Bench, files: Record<string, string>) {
  const before = await frameOf(page, 'Tasks')
  writeTasks(bench, files)
  await expect.poll(() => before.isDetached()).toBe(true)
  await ready(page)
}

/** Asks for a command and doesn't wait. The answers come in the order in which they are there. */
const ask = async (page: Page, name: string, values: Record<string, string | number> = {}) =>
  (await frameOf(page, 'Tasks')).evaluate(
    ([name, values]) => void window.flab.run(name, values).then((one) => window.answers.push(one)),
    [name, values] as const,
  )
const answers = async (page: Page) => (await frameOf(page, 'Tasks')).evaluate(() => window.answers)

const status = (page: Page) => slot(page, 'Tasks').getByRole('status')
const dialog = (page: Page) => page.getByRole('dialog')
const look = (page: Page) => status(page).getByRole('button', { name: 'Look at it' }).click()

async function allow(page: Page) {
  await look(page)
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
}

const count = (bench: Bench) => {
  const file = bench.path('home/ticks')
  return existsSync(file) ? readFileSync(file, 'utf8').split('\n').length : 0
}

async function expectTicksToEnd(bench: Bench) {
  let before = -1
  await expect
    .poll(
      () => {
        const same = count(bench) === before
        before = count(bench)
        return same
      },
      { intervals: [400], timeout: 5_000 },
    )
    .toBe(true)
  // It would have ended by itself at 600.
  expect(before).toBeLessThan(500)
}

async function open(page: Page, bench: Bench, files?: Record<string, string>) {
  writeTasks(bench, files)
  await bench.serve(undefined, [])
  await bench.open(page)
  await openTasks(page)
}

test('a tool waits until the person allowed its command, and then runs it', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench)
  await ask(page, 'say', { text: 'two words; $(id) "x"' })
  await expect(status(page)).toContainText('This tool wants to run the command say')
  await expect(dialog(page)).toHaveCount(0)

  await look(page)
  await expect(dialog(page)).toHaveAccessibleName('Allow “say”?')
  await expect(dialog(page)).toContainText('do whatever you can')
  await expect(dialog(page)).toContainText('bash say.sh {text}')
  await expect(dialog(page)).toContainText('two words; $(id) "x"')
  await expect(dialog(page)).toContainText(bench.path('flab/tools/tasks'))
  await expect(dialog(page).getByText(say)).toBeVisible()
  await expect(dialog(page)).toContainText('30 seconds, or 5 MB')

  // Going away is no answer.
  await page.keyboard.press('Escape')
  await expect(dialog(page)).toHaveCount(0)
  await expect(status(page).getByRole('button', { name: 'Look at it' })).toBeFocused()
  expect(await answers(page)).toEqual([])

  await allow(page)
  await expect(status(page)).not.toContainText('wants to run')
  await expect.poll(() => answers(page)).toHaveLength(1)
  const done = { result: 'done', output: '[two words; $(id) "x"]', errors: '' }
  expect(await answers(page)).toEqual([done])
  await expect(page.locator('iframe[title="Tasks"]')).toBeFocused()

  // Not again, also for another value and in another page.
  await page.reload()
  await openTasks(page)
  await ask(page, 'say', { text: 7 })
  await expect.poll(() => answers(page)).toEqual([{ ...done, output: '[7]' }])

  // The Tools workspace takes it back.
  await command(page, 'Go to Tools')
  const withdraw = page.getByRole('button', { name: 'Don’t allow it any more: say' })
  await withdraw.click()
  await expect(withdraw).toHaveCount(0)
  await command(page, 'Go to Runs')
  await ask(page, 'say', { text: 'x' })
  await expect(status(page)).toContainText('wants to run')
})

test('after a no, the tool gets no until it is opened again', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench)
  await ask(page, 'say', { text: 'a' })
  await ask(page, 'say', { text: 'b' })
  await look(page)
  // The way back has the keyboard.
  await expect(dialog(page).getByRole('button', { name: 'Don’t allow' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect.poll(() => answers(page)).toHaveLength(2)
  await ask(page, 'say', { text: 'c' })
  await expect.poll(() => answers(page)).toHaveLength(3)
  for (const answer of await answers(page)) {
    expect(answer).toEqual({
      result: 'declined',
      reason: 'You didn’t allow “say”. Close this tool and open it again to be asked again.',
    })
  }
  await expect(status(page)).not.toContainText('wants to run')

  await page.getByRole('button', { name: 'Close Tasks' }).click()
  await openTasks(page)
  await ask(page, 'say', { text: 'd' })
  await expect(status(page)).toContainText('wants to run')
})

test('a changed script asks again and shows the difference', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench)
  await ask(page, 'say', { text: 'a' })
  await allow(page)
  await expect.poll(() => answers(page)).toHaveLength(1)

  // The second line looks as if it did something else.
  await rewriteTasks(page, bench, { 'say.sh': `${say}echo more\necho \u202etxt.live\n` })
  await ask(page, 'say', { text: 'b' })
  await expect(status(page)).toContainText('has changed since you allowed it')
  await status(page).getByRole('button', { name: 'See the change' }).click()
  await expect(dialog(page)).toHaveAccessibleName('“say” has changed. Allow it again?')
  const changes = dialog(page).getByRole('region', { name: 'What changed' })
  await expect(changes.locator('.row.added')).toHaveCount(2)
  await expect(changes.locator('.row.added').first()).toContainText('echo more')
  await expect(changes).not.toContainText('\u202e')
  await dialog(page).getByText('All of say.sh').click()
  await expect(dialog(page).locator('details')).toContainText('echo ⟨202E⟩txt.live')
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  await expect
    .poll(async () => (await answers(page)).at(-1))
    .toMatchObject({ output: expect.stringContaining('[b]more') })
})

test('the difference shows characters that draw nothing', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench)
  await ask(page, 'say', { text: 'a' })
  await allow(page)
  await expect.poll(() => answers(page)).toHaveLength(1)

  // A space without width, a tag, a variation selector, and the line end of another system.
  const hidden = ['200B', 'E0041', 'E0100', '000D']
  const lines = hidden.map((code) => `# x${String.fromCodePoint(Number.parseInt(code, 16))}`)
  await rewriteTasks(page, bench, { 'say.sh': `${say}${lines.join('\n')}\n` })
  await ask(page, 'say', { text: 'b' })
  await expect(status(page)).toContainText('has changed')
  await status(page).getByRole('button', { name: 'See the change' }).click()
  const changes = dialog(page).getByRole('region', { name: 'What changed' })
  await expect(changes.locator('.row.file')).toHaveText('say.sh')
  await expect(changes.locator('.row.added .text')).toHaveText(hidden.map((code) => `# x⟨${code}⟩`))
  await expect(changes.locator('.row.removed')).toHaveCount(0)
})

test('a tool gets only what it names, and hears what went wrong', async ({ page, create }) => {
  const bench = await create()
  bench.write(
    'flab/tools/second/extension.yaml',
    'kind: tool\ntitle: Second\ncommands: { secret: echo secret }\n',
  )
  bench.write('flab/tools/second/main.ts', '1\n')
  await open(page, bench)
  const frame = await frameOf(page, 'Tasks')
  const refused = await frame.evaluate(() =>
    window.flab.run('secret').catch((error: Error) => error.message),
  )
  expect(refused).toContain('“commands” in extension.yaml doesn’t have secret')

  const wrong: [Record<string, string>, string][] = [
    [{ text: '--all' }, 'begins with a dash'],
    [{}, 'needs a value for `text`'],
    [{ text: 'a', more: 'b' }, 'no value called `more`'],
  ]
  for (const [values, reason] of wrong) {
    const answer = await frame.evaluate((values) => window.flab.run('say', values), values)
    expect(answer).toMatchObject({ result: 'refused', reason: expect.stringContaining(reason) })
  }

  await ask(page, 'slow')
  await allow(page)
  await expect.poll(() => answers(page)).toHaveLength(1)
  expect(await answers(page)).toMatchObject([{ result: 'stopped', by: 'time' }])

  // Ten wait for an answer, and one more is too many.
  for (let more = 0; more < 11; more++) await ask(page, 'other')
  await expect.poll(() => answers(page)).toHaveLength(2)
  expect((await answers(page))[1]).toMatchObject({ result: 'refused' })
  await allow(page)
  await expect.poll(() => answers(page)).toHaveLength(12)
  expect((await answers(page)).filter(({ result }) => result === 'done')).toHaveLength(10)
})

test('a question that the tool takes back makes no room for another one', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench)
  const frame = await frameOf(page, 'Tasks')
  await frame.evaluate(() => {
    const end = new AbortController()
    Object.assign(window, { end })
    void window.flab
      .run('other', {}, { signal: end.signal })
      .then((one) => window.answers.push(one))
  })
  await expect(status(page)).toContainText('the command other')
  await ask(page, 'say', { text: 'a' })
  await look(page)
  await expect(dialog(page)).toHaveAccessibleName('Allow “other”?')
  await frame.evaluate(() => (window as unknown as { end: AbortController }).end.abort())
  await expect(dialog(page)).toHaveCount(0)
  await expect(status(page)).toContainText('the command say')
  expect(await answers(page)).toMatchObject([{ result: 'stopped', by: 'tool' }])
})

test('a command ends with the button, with its input and with its tool', async ({
  page,
  create,
}) => {
  const bench = await create({ builder: [[{ say: 'x' }], [{ say: 'x' }]] })
  writeTasks(bench)
  await bench.serve(undefined, [])
  for (const text of ['Mine', 'Other']) await bench.waitFor(await bench.start(text), 'waiting')
  await bench.open(page)
  await selectRun(page, /Mine/)
  await openTasks(page)
  await ask(page, 'ticks')
  await allow(page)
  await expect.poll(() => count(bench)).toBeGreaterThan(5)
  await slot(page, 'Tasks').getByRole('button', { name: 'Stop ticks' }).click()
  await expect.poll(() => answers(page)).toHaveLength(1)
  expect(await answers(page)).toMatchObject([{ result: 'stopped', by: 'person' }])
  await expect(slot(page, 'Tasks').getByRole('button', { name: 'Stop ticks' })).toHaveCount(0)
  await expectTicksToEnd(bench)

  const goesOn = async () => {
    const before = count(bench)
    await expect.poll(() => count(bench)).toBeGreaterThan(before + 5)
  }
  await (await frameOf(page, 'Tasks')).evaluate(() =>
    window.flab.watch('run', (_, view) => {
      if (window.answers.length === 1)
        void view.run('ticks').then((one) => window.answers.push(one))
      window.answers.push({ result: 'refused', reason: 'watched' })
    }),
  )
  await goesOn()
  await selectRun(page, /Other/)
  await expectTicksToEnd(bench)
  // Its answer is dropped.
  const reasons = (await answers(page))
    .slice(1)
    .map((answer) => 'reason' in answer && answer.reason)
  expect(reasons).toEqual(['watched', 'watched'])

  await ask(page, 'ticks')
  await goesOn()
  await page.getByRole('button', { name: 'Close Tasks' }).click()
  await expectTicksToEnd(bench)

  await openTasks(page)
  await ask(page, 'ticks')
  await goesOn()
  await page.close()
  await expectTicksToEnd(bench)
})

test('the tool with a command in the docs works as it is written there', async ({
  page,
  create,
}) => {
  const bench = await create()
  // No test touches a real cluster, so another program answers.
  const items = [{ metadata: { name: 'web-1' }, status: { phase: 'Running' } }]
  bench.write('flab/tools/pods/pods.sh', `echo "$3" >&2\necho '${JSON.stringify({ items })}'\n`)
  for (const [path, text] of Object.entries(commandTool())) {
    const harmless = text.replace(': kubectl ', ': bash pods.sh ')
    expect(harmless).not.toContain('kubectl')
    bench.write(`flab/${path}`, harmless)
  }
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Pods')
  const bar = slot(page, 'Pods').getByRole('status')
  await bar.getByRole('button', { name: 'Look at it' }).click()
  await expect(dialog(page)).toContainText('{namespace}, this time shop')
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(tool(page, 'Pods').getByText('web-1')).toBeVisible()
  await expect(tool(page, 'Pods').getByText('Running')).toBeVisible()
})

for (const theme of ['paper', 'night']) {
  for (const width of [1440, 390]) {
    test(`the question is readable and fits in ${theme} at ${width}`, async ({ page, create }) => {
      await page.setViewportSize({ width, height: 844 })
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      const bench = await create()
      const long = `echo ${'long'.repeat(80)}\n`.repeat(60)
      await open(page, bench, { 'say.sh': long })
      const check = async () => {
        await expectReadable(page)
        expect(await sticksOut(page)).toEqual(fits)
        expect((await lowControls(page)).filter((html) => !html.includes('title="'))).toEqual([])
        await expect(
          dialog(page).getByRole('button', { name: 'Allow', exact: true }),
        ).toBeInViewport({
          ratio: 1,
        })
      }
      await ask(page, 'say', { text: 'x' })
      await expect(status(page)).toContainText('wants to run')
      await expectReadable(page)
      await look(page)
      await check()
      // The keyboard reaches the part that scrolls, and stays in the dialog.
      const all = dialog(page).getByRole('region', { name: 'The command' })
      await page.keyboard.press('Shift+Tab')
      await expect(all).toBeFocused()
      await page.keyboard.press('End')
      await expect.poll(() => all.evaluate((element) => element.scrollTop)).toBeGreaterThan(100)
      await page.keyboard.press('Control+k')
      await expect(page.getByRole('combobox', { name: 'Find a command' })).toHaveCount(0)
      await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
      await expect.poll(() => answers(page)).toHaveLength(1)

      await rewriteTasks(page, bench, { 'say.sh': `${long}echo more\n` })
      await ask(page, 'say', { text: 'x' })
      await expect(status(page)).toContainText('has changed')
      await status(page).getByRole('button', { name: 'See the change' }).click()
      await expect(dialog(page).locator('.row.added')).toHaveCount(1)
      await check()
    })
  }
}
