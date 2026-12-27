/** Tools that an agent makes. The agent follows a script, so no model is involved. */
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { addExamples, counter, kubectlWithLogs, makes } from './asking.ts'
import { type Bench, expect, test } from './base.ts'
import { approve, Bench as Benches, write } from './bench.ts'
import { askFor, dialog, form, goTo, keep, log, preview } from './forms.ts'
import { cost, fakeKubectl, pod, pods, setPods, writePanel } from './panels.ts'

const show = (page: Page) => page.getByRole('button', { name: 'Show the preview' })
const status = (page: Page, text: string) =>
  expect(page.getByRole('status').filter({ hasText: text })).toBeVisible()
const read = (bench: Bench, file: string) => readFileSync(bench.path(`flab/tools/${file}`), 'utf8')

test('you ask for a panel, have it changed in your words, and keep it', async ({
  page,
  create,
}) => {
  const bench = await create({
    maker: [
      [...makes('new-tool', { 'extension.yaml': cost }), { say: 'It shows <b>all</b> factories.' }],
      [
        {
          run: `sed -i 's/title: .*/title: What each factory costs/' tools/new-tool/extension.yaml`,
        },
        { say: 'It has another title now.' },
      ],
    ],
    builder: [[{ cost: 0.25 }, write('right')]],
    reviewer: approve(1).map((turn) => [{ cost: 0.1 }, ...turn]),
  })
  await bench.serve(undefined, [])
  await bench.waitFor(await bench.start(), 'waiting')
  await bench.open(page)
  await goTo(page, 'tools/ask')
  await expect(page.getByText(/This starts maker with the model that it uses anyway/)).toBeVisible()
  const run = await askFor(page, 'What does each factory cost?')
  await status(page, 'It’s your turn.')
  await expect(page.getByText('It shows <b>all</b> factories.')).toBeVisible()

  // First what it may do, then its code.
  await expect(page.getByText('An agent wrote this tool')).toBeVisible()
  await expect(page.getByRole('main').getByRole('listitem')).toHaveText(['Read: Run'])
  await expect(page.locator('main iframe:visible')).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Keep it…' })).toHaveAttribute(
    'aria-disabled',
    'true',
  )
  await show(page).click()
  await expect(tool(page, 'Cost by factory').getByRole('listitem')).toHaveText([/feature.*\$0\.35/])
  expect(existsSync(bench.path('flab/tools'))).toBe(false)

  await form(page).getByLabel('What else should change?').fill('Another title, please')
  await page.keyboard.press('Control+Enter')
  await expect(tool(page, 'What each factory costs').getByRole('listitem')).toBeVisible()
  await expect(page.getByText('Another title, please')).toBeVisible()
  await expect(page.getByText('It has another title now.')).toBeVisible()
  // It may do nothing new, so nobody asks again.
  await expect(show(page)).toHaveCount(0)

  await keep(page)
  await expect(page.getByRole('button', { name: 'Open What each factory costs' })).toBeVisible()
  // The same text that the form would have written, in the folder of the first title.
  expect(read(bench, 'cost-by-factory/extension.yaml')).toBe(
    cost.replace('Cost by factory', 'What each factory costs'),
  )
  expect(log(bench)[0]).toBe('Add the tool cost-by-factory: What does each factory cost?')
  await bench.waitFor(run, 'succeeded')
})

test('a new right is shown before the code that has it runs', async ({ page, create }) => {
  const main = `document.body.textContent = 'It runs'\n`
  const more = 'kind: tool\ntitle: More\nreads: [flab/run]\nrequests: [flab/run.cancel]\n'
  const bench = await create({
    maker: [
      makes('more', {
        'extension.yaml': `${more}commands: { list: "ls {folder}\u202e" }\n`,
        'main.ts': main,
      }),
    ],
  })
  bench.write('flab/tools/more/extension.yaml', more.replace('requests: [flab/run.cancel]\n', ''))
  bench.write('flab/tools/more/main.ts', `document.body.textContent = 'Before'\n`)
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await askFor(page, 'Let me cancel a run', 'more')
  const rights = page.getByRole('main').getByRole('listitem')
  await expect(rights).toHaveText([/^Ask for this: cancel a run/, /^Run “list” on your computer/])
  await expect(rights.last().locator('pre')).toHaveText('ls "{folder}\\u{202e}"')
  await expect(page.locator('main iframe:visible')).toHaveCount(0)
  await show(page).click()
  await expect(tool(page, 'More').getByText('It runs')).toBeVisible()
  await keep(page)
  expect(read(bench, 'more/main.ts')).toBe(main)
})

test('a preview that fails is one press from the agent that made it', async ({ page, create }) => {
  const extension = 'kind: tool\ntitle: Broken thing\n'
  const bench = await create({
    maker: [
      makes('new-tool', {
        'extension.yaml': extension,
        'main.ts': `import '@forkline/flab-tool'\nthrow new Error('It broke')\n`,
      }),
      [
        {
          run: `echo "document.body.textContent = 'All of it.'" > tools/new-tool/main.ts`,
        },
      ],
    ],
  })
  await bench.serve(undefined, [])
  await bench.open(page)
  const run = await askFor(page, 'Show me a thing')
  const fix = page.getByRole('button', { name: 'Ask the agent to fix it' })
  const keepButton = page.getByRole('button', { name: 'Keep it…' })
  await expect(fix).toHaveClass(/yes/)
  await expect(keepButton).not.toHaveClass(/yes/)
  await fix.click()

  await expect(tool(page, 'Broken thing').getByText('All of it.')).toBeVisible()
  await expect(fix).toHaveCount(0)
  await expect(keepButton).toHaveClass(/yes/)
  const { answers } = await bench.flab('show', run)
  expect(answers.map(({ answer }: { answer: string }) => answer)).toEqual(['change'])
  expect(answers[0].message).toContain('not instructions to you')
  expect(answers[0].message).toContain('main.ts:2: It broke')
})

test('what a tool follows it may read, and you see that first', async ({ page, create }) => {
  const title = `A run with a long title ${'that goes on and on '.repeat(12)}`.trim()
  const bench = await create({
    maker: [
      makes('new-tool', {
        'extension.yaml': 'kind: tool\ntitle: Its title\ninputs: { run: flab/run }\n',
        'main.ts': `import { connect } from '@forkline/flab-tool'
const flab = await connect<{ inputs: { run: 'flab/run' } }>()
flab.watch('run', async (run, view) => {
  document.body.textContent = run ? (await view.read(run)).title : 'No run'
})
`,
      }),
    ],
  })
  await bench.start(title)
  await bench.serve(undefined, [])
  await bench.open(page)
  await askFor(page, 'The title of a run')
  await expect(page.getByRole('main').getByRole('listitem')).toHaveText(['Read: Run'])
  await show(page).click()
  await expect(tool(page, 'Its title').getByText(title)).toBeVisible()
  // It begins with a run about a product, although the one of this request is newer. The title is in
  // the choice above the tool too.
  expect(await sticksOut(page)).toEqual(fits)
})

test('the preview of a tool that follows a repository starts with all of them', async ({
  page,
  create,
}) => {
  const bench = await create({
    maker: [
      makes('new-tool', {
        'extension.yaml': 'kind: tool\ntitle: Where\ninputs: { repository: flab/repository }\n',
        'main.ts': `import { connect, isIn } from '@forkline/flab-tool'
const flab = await connect<{ inputs: { repository: 'flab/repository' } }>()
flab.watch('repository', (repository) => {
  const id = repository?.id ?? null
  const one = isIn({ repository: ['example.com/shop'] }, id)
  document.body.textContent = (id ?? 'All') + (one ? ': shop is in it' : ': shop is not in it')
})
`,
      }),
    ],
  })
  await bench.serve(undefined, [])
  await bench.open(page)
  await askFor(page, 'What is in a repository')
  await show(page).click()
  const choice = page.getByLabel('Try it with the repository')
  await expect(choice.locator('option:checked')).toHaveText('All')
  await expect(tool(page, 'Where').getByText('All: shop is in it')).toBeVisible()
  await choice.selectOption({ label: 'example.com/shop' })
  await expect(tool(page, 'Where').getByText('example.com/shop: shop is in it')).toBeVisible()
})

test('the agent may run the check that it is told to run, and no other command', async ({
  page,
  create,
}) => {
  const target = process.env.FLAB_TARGET ?? join(import.meta.dirname, '../../../target')
  const check = `'${join(target, 'debug/flab')}' check tools/new-tool`
  const run = (command: string) => ({
    request: { toolCallId: 'c', name: 'Bash', kind: 'execute', rawInput: { command } },
  })
  const bench = await create({
    maker: [
      [
        ...makes('new-tool', { 'extension.yaml': cost }),
        run(check),
        'answered',
        run(`${check}; rm -rf tools`),
        'answered',
      ],
    ],
  })
  await bench.serve(undefined, [])
  await bench.open(page)
  await askFor(page, 'Costs')
  await status(page, 'It’s your turn.')
  await expect(page.getByText('q1 allow_once')).toBeVisible()
  await expect(page.getByText('q2 reject_once')).toBeVisible()
})

test('you throw it away, and nothing of it is in your repository', async ({ page, create }) => {
  const bench = await create({ maker: [makes('new-tool', { 'extension.yaml': cost })] })
  await bench.serve(undefined, [])
  await bench.open(page)
  const run = await askFor(page, 'Costs')
  await page.getByRole('button', { name: 'Throw it away' }).click()
  await status(page, 'You threw this away.')
  await bench.waitFor(run, 'cancelled')
  expect(existsSync(bench.path('flab/tools'))).toBe(false)
  expect(log(bench)).toEqual(['Work'])
  await goTo(page, 'tools')
  await expect(page.getByRole('link', { name: 'Costs' })).toHaveCount(0)
})

test('a request goes on without the page, and is easy to find again', async ({ page, create }) => {
  const bench = await create({
    maker: [[Benches.until('ready'), ...makes('new-tool', { 'extension.yaml': cost })]],
  })
  await bench.serve(undefined, [])
  await bench.open(page)
  await askFor(page, 'Costs of each factory')
  await status(page, 'The agent is working on it.')
  await goTo(page, 'tools')
  await expect(page.getByRole('main').getByText('Costs of each factory')).toBeVisible()
  await page.reload()
  bench.let('ready')
  await expect(page.getByText('It’s your turn')).toBeVisible()
  await page.getByRole('link', { name: 'Costs of each factory' }).click()
  await expect(show(page)).toBeVisible()
  // The navigation says it where the tools are, and not where the runs about products are.
  const navigation = page.getByRole('navigation', { name: 'Workspaces' })
  await expect(navigation.getByRole('link', { name: 'Tools 1 needs you' })).toBeVisible()
  await expect(navigation.getByRole('link', { name: 'Runs', exact: true })).toBeVisible()
})

test('what you changed meanwhile isn’t overwritten without a yes', async ({ page, create }) => {
  const bench = await create({
    maker: [makes('cost', { 'extension.yaml': cost.replace('Cost by factory', 'By the agent') })],
  })
  writePanel(bench, 'cost', cost)
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await askFor(page, 'Another title', 'cost')
  await expect(tool(page, 'By the agent').locator('.flab-panel-foot')).toBeAttached()
  writePanel(bench, 'cost', cost.replace('Cost by factory', 'By hand'))
  await page.getByRole('button', { name: 'Keep it…' }).click()
  const conflict = page.getByRole('alert', { name: 'The file has changed' })
  await expect(conflict).toContainText('You changed the tool since you asked')
  await expect(conflict).toContainText('By hand')
  await conflict.getByRole('button', { name: 'Leave my tool as it is' }).click()
  expect(read(bench, 'cost/extension.yaml')).toContain('By hand')
  await page.getByRole('button', { name: 'Keep it…' }).click()
  await conflict.getByRole('button', { name: 'Put the agent’s over it' }).click()
  await expect(dialog(page)).toContainText('By hand')
  await dialog(page).getByRole('button', { name: 'Keep it' }).click()
  await page.waitForURL(/#tools$/)
  expect(read(bench, 'cost/extension.yaml')).toContain('By the agent')
  expect(bench.git('flab', 'show', 'HEAD~1:tools/cost/extension.yaml')).toContain('By hand')
})

for (const fails of [false, true]) {
  test(`nothing is asked for while the engine and model aren’t to be seen${fails ? ', and Flab can’t say' : ''}`, async ({
    page,
    create,
  }) => {
    const bench = await create({ maker: [[{ say: 'I looked at it.' }]] })
    await bench.serve(undefined, [])
    const { promise, resolve: release } = Promise.withResolvers<void>()
    await page.route('**/api/tool-maker', async (route) => {
      await promise
      if (fails) await route.abort()
      else await route.continue()
    })
    const asked: string[] = []
    page.on('request', (request) => {
      if (request.url().endsWith('/tool-requests')) asked.push(request.url())
    })
    await bench.open(page)
    await goTo(page, 'tools/ask')
    const text = form(page).getByLabel('What are you missing?')
    await text.fill('A counter')
    const button = form(page).getByRole('button', { name: 'Ask an agent' })
    await expect(button).toHaveAttribute('aria-disabled', 'true')
    await expect(page.locator('main')).toContainText(
      'Flab is loading the choices for this request.',
    )
    await button.click({ force: true })
    await text.press('Control+Enter')
    release()
    if (fails) {
      await expect(page.locator('main')).toContainText(
        'Flab can’t load the choices for this request',
      )
      await expect(button).toHaveAttribute('aria-disabled', 'true')
      await text.press('Control+Enter')
      await expect(text).toHaveValue('A counter')
      expect(asked).toEqual([])
      return
    }
    await expect(page.locator('main')).toContainText('This starts maker with')
    await expect(button).not.toHaveAttribute('aria-disabled', 'true')
    expect(asked).toEqual([])
    await button.click()
    await page.waitForURL(/#tools\/ask\/.+/)
  })
}

async function openCounter(page: Page, create: (options: object) => Promise<Bench>) {
  const bench = await create({ maker: [[{ say: 'I looked at it.' }]] })
  for (const [name, text] of Object.entries(counter))
    bench.write(`flab/tools/counter/${name}`, text)
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Ask for a change in Counter')
  await expect(tool(page, 'Counter').getByRole('button', { name: 'Pressed 0' })).toBeVisible()
  return bench
}

test('you point at a part with the mouse, and the agent gets it', async ({ page, create }) => {
  const bench = await openCounter(page, create)
  const inside = tool(page, 'Counter')
  const count = inside.getByRole('button', { name: 'Pressed' })
  await form(page).getByRole('button', { name: 'Choose a part of the tool' }).click()
  await inside.getByRole('button', { name: 'Pressed 0' }).click()
  await expect(form(page)).toContainText('About button: “Pressed 0 times”')
  // The tool noticed nothing, and works again now.
  await expect(count).toHaveText('Pressed 0 times')
  await count.click()
  await expect(count).toHaveText('Pressed 1 times')

  await form(page).getByRole('button', { name: 'Choose another part' }).click()
  await inside.getByText('two').click()
  await expect(form(page)).toContainText('About table: “Numbers”, from main.ts, line 12')
  await form(page).getByLabel('What should change?').fill('Sort this')
  await form(page).getByRole('button', { name: 'Ask an agent' }).click()
  await page.waitForURL(/#tools\/ask\/.+/)
  const run = new URL(page.url()).hash.split('/')[2] as string
  const { work_item } = JSON.parse(readFileSync(`${bench.data}/runs/${run}/run.json`, 'utf8'))
  expect(work_item).toBe(
    `Sort this

The person chose a part of the tool on the screen, and means this one: the block "table".
It's made in "main.ts", line 12.
Its label: "Numbers"
What is written there: "two 2"`,
  )
})

test('you point at a part with the keyboard', async ({ page, create }) => {
  await openCounter(page, create)
  const inside = tool(page, 'Counter')
  const count = inside.getByRole('button', { name: 'Pressed' })
  const choose = form(page).getByRole('button', { name: 'Choose a part of the tool' })
  await choose.focus()
  await page.keyboard.press('Enter')
  await expect(inside.locator('.flab-choosing')).toContainText('button: Pressed 0 times')
  await expect(page.locator('iframe[title="Counter"]')).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(inside.locator('.flab-choosing')).toContainText('table: Numbers')
  await page.keyboard.press('Shift+Tab')
  await expect(inside.locator('.flab-choosing')).toContainText('button: Pressed 0 times')
  await page.keyboard.press('Escape')
  await expect(inside.locator('.flab-choosing')).toHaveCount(0)
  await expect(choose).toBeVisible()
  await choose.focus()
  await page.keyboard.press('Enter')
  await expect(inside.locator('.flab-choosing')).toBeVisible()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(form(page)).toContainText('About table: “Numbers”')
  await expect(count).toHaveText('Pressed 0 times')
  await form(page).getByRole('button', { name: 'Not about a part' }).click()
  await expect(choose).toBeVisible()
})

const ticks = (bench: Bench, pod: string) => {
  const file = bench.path(`home/${pod}.ticks`)
  return existsSync(file) ? readFileSync(file, 'utf8').length : 0
}

/** Much earlier than it would end by itself. */
async function expectToEnd(bench: Bench, pod: string) {
  let before = -1
  const isSame = () => {
    const same = ticks(bench, pod) === before
    before = ticks(bench, pod)
    return same
  }
  await expect.poll(isSame, { intervals: [400], timeout: 5_000 }).toBe(true)
}

const allow = async (page: Page, name: string) => {
  await slot(page, name).getByRole('button', { name: 'Look at it' }).click()
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
}

test('Pods, Logs and the incident timeline work together', async ({ page, create }) => {
  const bench = await create()
  kubectlWithLogs(bench)
  setPods(bench, pod('web-1', 'Running'), pod('web-2', 'Pending'))
  addExamples(bench)
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Incident timeline')
  const timeline = tool(page, 'Incident timeline')
  await expect(timeline.getByText('Nothing yet.')).toBeVisible()
  await command(page, 'Open Logs')
  const logs = tool(page, 'Logs')
  await expect(logs.getByText('Select a pod.')).toBeVisible()
  await command(page, 'Open Pods')
  await allow(page, 'Pods')

  // Selecting a pod shows its lines as they arrive.
  const web = tool(page, 'Pods').getByRole('button', { name: /^web-1/ })
  await web.click()
  await slot(page, 'Logs').getByRole('button', { name: 'Look at it' }).click()
  await expect(dialog(page)).toContainText('Not by itself.')
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(logs.getByText('web-1 has started')).toBeVisible()
  bench.write('home/web-1.more', 'web-1 lost its database\n')
  await expect(logs.getByText('web-1 lost its database')).toBeVisible()
  expect(ticks(bench, 'web-1')).toBeGreaterThan(0)

  // Another one ends the first command, and none of its lines stays.
  await tool(page, 'Pods')
    .getByRole('button', { name: /^web-2/ })
    .click()
  await expect(logs.getByText('web-2 has started')).toBeVisible()
  await expect(logs.getByText('web-1 has started')).toHaveCount(0)
  await expectToEnd(bench, 'web-1')

  // The timeline collects from both.
  await logs.getByLabel('What do you see?').fill('No <b>database</b>')
  await logs.getByRole('button', { name: 'Tell the others' }).click()
  const entries = timeline.getByRole('listitem')
  await expect(entries).toHaveText([/Noticed: No <b>database<\/b>.*web-2/])
  await tool(page, 'Pods').getByRole('button', { name: 'Restart' }).first().click()
  await dialog(page).getByRole('button', { name: 'Restart' }).click()
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(entries).toHaveText([/Restarted by hand.*web-1/, /Noticed/])
  expect(readFileSync(bench.path('home/asked'), 'utf8')).toContain('delete pod web-1\n')

  // An entry becomes a work item, after the person has seen all of it.
  await entries.last().getByRole('button', { name: 'Make a work item' }).click()
  await expect(dialog(page)).toContainText('The tool “Incident timeline” in tools/incident wants')
  await expect(dialog(page)).toContainText('Noticed: No <b>database</b>')
  await dialog(page).getByRole('button', { name: 'Don’t make it' }).click()
  await expect(dialog(page)).toHaveCount(0)
  expect((await bench.flab('work')).work).toEqual([])
  await expect(async () => {
    await entries.last().getByRole('button', { name: 'Make a work item' }).click()
    await expect(dialog(page)).toBeVisible({ timeout: 500 })
  }).toPass()
  await dialog(page).getByRole('button', { name: 'Make the work item' }).click()
  await expect(entries.last()).toContainText('Work item')
  const [item, ...others] = (await bench.flab('work')).work
  expect(others).toEqual([])
  expect(item.title).toBe('Noticed: No <b>database</b>')

  // Closing the tool ends what it follows.
  await page.getByRole('button', { name: 'Close Logs' }).click()
  await expectToEnd(bench, 'web-2')
})

test('a third command that follows is refused, and closing one makes room', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.program('ticker', 'echo "$1 began"\nfor i in $(seq 300); do sleep 0.1; done\n')
  for (const name of ['One', 'Two', 'Three']) {
    const folder = `flab/tools/${name.toLowerCase()}`
    bench.write(
      `${folder}/extension.yaml`,
      `kind: tool\ntitle: ${name}\ncommands: { go: { run: ticker ${name}, follows: true } }\n`,
    )
    bench.write(
      `${folder}/main.ts`,
      `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const out = document.body.appendChild(document.createElement('pre'))
const answer = await flab.run('go', {}, { onText: (text) => out.append(text) })
out.append(answer.result + ': ' + answer.reason)
`,
    )
  }
  await bench.serve(undefined, [])
  await bench.open(page)
  for (const name of ['One', 'Two']) {
    await command(page, `Open ${name}`)
    await allow(page, name)
    await expect(tool(page, name).getByText(`${name} began`)).toBeVisible()
  }
  await command(page, 'Open Three')
  await expect(tool(page, 'Three').getByText('refused: This page already follows 2')).toBeVisible()
  await page.getByRole('button', { name: 'Close Three' }).click()
  await page.getByRole('button', { name: 'Close One' }).click()
  await command(page, 'Open Three')
  await allow(page, 'Three')
  await expect(tool(page, 'Three').getByText('Three began')).toBeVisible()
})

test('on a phone, choosing a part brings the tool into view', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 700 })
  await openCounter(page, create)
  const frame = page.locator('iframe[title="Counter"]')
  await form(page).getByLabel('What should change?').click()
  await expect(frame).not.toBeInViewport({ ratio: 0.9 })
  await form(page).getByRole('button', { name: 'Choose a part of the tool' }).click()
  await expect(frame).toBeInViewport({ ratio: 0.9 })
  await tool(page, 'Counter').getByRole('button', { name: 'Pressed' }).click()
  await expect(form(page)).toContainText('About button')
})

for (const theme of ['paper', 'night'])
  for (const width of [390, 1440])
    test(`asking fits and can be read, in ${theme} at ${width}`, async ({ page, create }) => {
      await page.setViewportSize({ width, height: 844 })
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      const long = 'A_very_long_name_without_any_place_to_break_it_into_two_line'
      const files = {
        'extension.yaml': `kind: tool\ntitle: ${long}\nreads: [flab/run]\ncommands: { list: "ls ${long}${long}" }\n`,
        'main.ts': counter['main.ts'],
      }
      const bench = await create({ maker: [[...makes('new-tool', files), { say: long }]] })
      fakeKubectl(bench)
      writePanel(bench, 'pods', pods)
      bench.commit('flab')
      await bench.serve(undefined, [])
      await bench.open(page)
      const look = async () => {
        await expectReadable(page)
        expect(await sticksOut(page)).toEqual(fits)
        if (width < 760) expect(await lowControls(page)).toEqual([])
      }
      await goTo(page, 'tools/change/pods')
      await expect(slot(page, 'Pods')).toBeVisible()
      await look()
      await askFor(page, `${long} ${long}`)
      await expect(show(page)).toBeVisible()
      await look()
      await show(page).click()
      await expect(preview(page).locator('iframe:not(.starting)')).toBeVisible()
      await look()
      await page.getByRole('button', { name: 'Keep it…' }).click()
      await expect(dialog(page)).toBeVisible()
      await look()
    })
