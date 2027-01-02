/**
 * One conversation for a tool and for the workspace that it is in: a draft on the page, one “Undo”
 * and one “Keep”. The agent follows a script, and the rest is the real core.
 */
import { existsSync, readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { untilItCounts } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { counter } from './asking.ts'
import { type Bench, expect, test } from './base.ts'
import type { Step } from './bench.ts'
import { dialog } from './forms.ts'
import { endedTurns, idOfMaking, openMaking, send, shows, side, stage } from './making.ts'

const workspace = (title: string, ...columns: string[][]) =>
  [
    `title: ${title}`,
    'layout:',
    '  columns:',
    ...columns.flatMap(([width, ...panels]) => [
      `    - width: ${width}`,
      '      panels:',
      ...panels.map((panel) => `        - { ${panel} }`),
    ]),
    '',
  ].join('\n')
const runs = 'id: runs, tool: flab/run-list'
const count = 'id: count, tool: local/counter, height: 2'
const waits = 'id: waits, tool: flab/needs-you'
const beside = (title = 'Costs') => workspace(title, ['3', runs], ['7', count])
const three = (title = 'Costs') => workspace(title, ['3', runs], ['7', count, waits])
/** The agent hands over the whole workspace, after the version of it that it read. */
const arranges = (content: string, turn: number, name?: string): Step => ({
  flab_quietly: ['show_workspace', { content, turn, ...(name && { name }) }],
})

/** A tool of the person's own, which runs a command and has a value to choose. */
const says = `kind: tool
title: Says
commands: { say: echo one }
settings:
  word: { title: Word, choices: [one, two, three] }
query: { from: say, where: { name: "{word}" } }
show: { list: { title: name } }
`
const withWord = (word: string) => `id: says, tool: local/says, settings: { word: ${word} }`

/** No panel is on its way to its place any more. */
const atRest = (page: Page) =>
  expect
    .poll(() =>
      page.evaluate(
        () => document.getAnimations().filter(({ playState }) => playState === 'running').length,
      ),
    )
    .toBe(0)

const isPhone = (page: Page) => (page.viewportSize()?.width ?? 0) < 760

/** The counter is there alone, and was pressed once. The next messages follow the script. */
async function begin(page: Page, create: (engines: object) => Promise<Bench>, ...next: Step[][]) {
  const bench = await create({
    maker: [[shows('counter', counter), { say: 'It counts.' }], ...next],
  })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'Count something for me')
  if (isPhone(page)) await side(page, 'Look').click()
  const pressed = stage(page)
    .frameLocator('iframe[title="Counter"]')
    .getByText(/^Pressed/)
  await pressed.click()
  await expect(pressed).toHaveText('Pressed 1 times')
  const id = await idOfMaking(page)
  await endedTurns(bench, id, 1)
  return { bench, pressed, id }
}
/** A preview in it has the same name. */
const panel = (page: Page, name: string) =>
  stage(page).getByRole('region', { name, exact: true }).first()
const tab = (page: Page, name: string) => stage(page).getByRole('button', { name, exact: true })
const bar = (page: Page) => stage(page).getByRole('group', { name: 'What to do with it' })
const inBar = (page: Page, name: string) => bar(page).getByRole('button', { name, exact: true })
async function press(page: Page, name: string) {
  await untilItCounts(inBar(page, name))
  await inBar(page, name).click()
}
const title = (page: Page) => stage(page).getByRole('textbox', { name: 'Title of the workspace' })

/** What the core has of the draft. */
const draftOf = (page: Page, id: string) =>
  page.evaluate(async (path) => {
    const headers = { Authorization: `Bearer ${localStorage.getItem('key')}` }
    return (await fetch(path, { headers })).json()
  }, `/api/conversations/${id}/workspace`)

for (const [width, height] of [
  [1360, 820],
  [390, 844],
] as const)
  test(`one tool becomes a workspace, and nothing loads again, at ${width}`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height })
    const { bench, pressed, id } = await begin(
      page,
      create,
      [arranges(beside(), 0), { say: 'Your runs are at its left.' }],
      [arranges(three(), 1), { say: 'And below it what waits for you.' }],
    )
    // The bar is there for one tool already, and it stays where it is.
    const keep = inBar(page, 'Keep')
    await expect(bar(page)).toContainText('Not kept yet')
    // The field below it can be higher while the agent works.
    const place = async () => {
      const [all, button] = await Promise.all([stage(page).boundingBox(), keep.boundingBox()])
      const end = (box: typeof all) => [
        (box?.x ?? 0) + (box?.width ?? 0),
        (box?.y ?? 0) + (box?.height ?? 0),
      ]
      return end(button).map((at, axis) => Math.round((end(all)[axis] as number) - at))
    }
    const before = await place()

    await send(page, 'Put my runs at its left')
    await expect(title(page)).toHaveValue('Costs')
    await expect(inBar(page, 'Undo')).toBeVisible()
    await expect(bar(page)).toContainText('Not kept yet')
    expect(await place()).toEqual(before)
    // The very same page of the tool: what was done in it is still there.
    await expect(pressed).toHaveText('Pressed 1 times')
    if (isPhone(page)) {
      // A phone goes on showing the one that the person looks at.
      await expect(tab(page, 'Runs has something new')).toBeVisible()
      await expect(tab(page, 'Counter')).toHaveAttribute('aria-pressed', 'true')
    } else {
      // They glide to their places.
      const gap = async () => {
        const left = await panel(page, 'Runs').boundingBox()
        const right = await panel(page, 'Counter').boundingBox()
        return (right?.x ?? 0) - (left?.x ?? 0) - (left?.width ?? 0)
      }
      await expect.poll(gap).toBeGreaterThanOrEqual(0)
    }
    await endedTurns(bench, id, 2)

    await send(page, 'And below it, what waits for me')
    const last = isPhone(page) ? tab(page, 'Needs you has something new') : panel(page, 'Needs you')
    await expect(last).toBeVisible()
    if (!isPhone(page)) {
      // Marked for a moment. All of it is new, so no panel says that.
      const marked = stage(page).locator('.slot.marked')
      await expect(marked.first()).toBeVisible()
      await expect(marked).toHaveCount(0)
      await expect(stage(page).getByText('New', { exact: true })).toHaveCount(0)
    }
    await expect(pressed).toHaveText('Pressed 1 times')
    // The line above the field goes then, and the bar moves with it.
    await endedTurns(bench, id, 3)
    await press(page, 'Undo')
    await expect(last).toHaveCount(0)
    await expect(pressed).toHaveText('Pressed 1 times')

    // One press for all of it, and no question.
    await press(page, 'Keep')
    await expect(bar(page)).toContainText('Kept.')
    await expect(dialog(page)).toHaveCount(0)
    // The button is gone, so the keyboard is at the name of what was kept.
    await expect(stage(page).locator('h2.title')).toBeFocused()
    await expect(pressed).toHaveText('Pressed 1 times')
    // The link looks like the button beside it.
    const link = bar(page).getByRole('link', { name: 'Open it' })
    for (const what of ['border-radius', 'padding-left', 'font-weight', 'height'])
      await expect(link).toHaveCSS(
        what,
        await inBar(page, 'Take it back').evaluate(
          (button, what) => getComputedStyle(button).getPropertyValue(what),
          what,
        ),
      )
    await press(page, 'Take it back')
    await expect(bar(page)).toContainText('Not kept yet')
    await press(page, 'Keep')
    await bar(page).getByRole('link', { name: 'Open it' }).click()
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Costs')
    const here = page.locator('.workspace:visible')
    if (isPhone(page)) await here.getByRole('button', { name: 'Counter', exact: true }).click()
    await expect(here.frameLocator('iframe[title="Counter"]').getByText('Pressed 0')).toBeVisible()
  })

test('“Open it” is there only once the page has the workspace that it leads to', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  await begin(page, create, [arranges(beside(), 0), { say: 'Done.' }])
  await send(page, 'Put my runs at its left')
  await expect(title(page)).toHaveValue('Costs')
  // The list of workspaces comes after the word that it is kept, as on a busy computer.
  const listed = Promise.withResolvers<void>()
  await page.route(/\/api\/workspaces$/, async (route) => {
    await listed.promise
    await route.continue()
  })
  await press(page, 'Keep')
  await expect(bar(page)).toContainText('Kept.')
  const open = bar(page).getByRole('link', { name: 'Open it' })
  await expect(open).toHaveCount(0)
  listed.resolve()
  await open.click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Costs')
})

test('a title that the person gives counts, and the draft is there after a reload', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  const { bench, id } = await begin(page, create, [arranges(beside(), 0), { say: 'Done.' }])
  await send(page, 'Put my runs at its left')
  await expect(title(page)).toHaveValue('Costs')
  await endedTurns(bench, id, 2)
  await page.reload()
  await expect(title(page)).toHaveValue('Costs')
  await expect(panel(page, 'Runs')).toBeVisible()
  await expect(panel(page, 'Counter')).toBeVisible()
  await title(page).fill('My money')
  await title(page).press('Enter')
  await press(page, 'Keep')
  await expect(bar(page).getByRole('link', { name: 'Open it' })).toHaveAttribute(
    'href',
    '#my-money',
  )
})

test('the first step can be undone too, and the tool is alone again', async ({ page, create }) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  const { bench, pressed, id } = await begin(page, create, [arranges(beside(), 0)])
  await send(page, 'Put my runs at its left')
  await expect(panel(page, 'Runs')).toBeVisible()
  await endedTurns(bench, id, 2)
  await press(page, 'Undo')
  await expect(panel(page, 'Runs')).toHaveCount(0)
  await expect(inBar(page, 'Put it away')).toBeVisible()
  await expect(pressed).toHaveText('Pressed 1 times')
})

for (const [width, height] of [
  [1360, 820],
  [320, 640],
] as const)
  test(`“Undo” takes back a version of a tool alone, and “Redo” all of it, at ${width}`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height })
    const second = { ...counter, 'main.ts': counter['main.ts'].replaceAll('Pressed', 'Second') }
    const { bench, id } = await begin(
      page,
      create,
      [arranges(beside(), 0)],
      [shows('counter', second)],
      [shows('counter', counter)],
    )
    const inside = panel(page, 'Counter').frameLocator('iframe[title="Counter"]')
    const hasRuns = (is: boolean) =>
      expect(
        isPhone(page) ? stage(page).getByRole('button', { name: /^Runs/ }) : panel(page, 'Runs'),
      ).toHaveCount(is ? 1 : 0)
    await send(page, 'Put my runs at its left')
    await endedTurns(bench, id, 2)
    await send(page, 'Another word')
    await expect(inside.getByText('Second 0 times')).toBeVisible()
    await endedTurns(bench, id, 3)
    await expect(inBar(page, 'Redo')).toHaveCount(0)

    await press(page, 'Undo')
    await expect(inside.getByText('Pressed 0 times')).toBeVisible()
    await hasRuns(true)
    // Then the workspace, and from the tool alone all of it again.
    await press(page, 'Undo')
    await hasRuns(false)
    await expect(inBar(page, 'Put it away')).toBeVisible()
    await atRest(page)
    expect(await sticksOut(page)).toEqual(fits)
    await press(page, 'Redo')
    await hasRuns(true)
    await press(page, 'Redo')
    await expect(inside.getByText('Second 0 times')).toBeVisible()
    await expect(inBar(page, 'Redo')).toHaveCount(0)

    // After “Keep”, one step back is what was kept.
    await press(page, 'Keep')
    await expect(bar(page)).toContainText('Kept.')
    expect(readFileSync(bench.path('flab/tools/counter/main.ts'), 'utf8')).toContain('Second')
    await send(page, 'As it was')
    await expect(inside.getByText('Pressed 0 times')).toBeVisible()
    await endedTurns(bench, id, 4)
    await press(page, 'Undo')
    await expect(bar(page)).toContainText('Kept.')
    await expect(inside.getByText('Second 0 times')).toBeVisible()
    expect(await sticksOut(page)).toEqual(fits)
    for (const name of ['Redo', 'Take it back']) await expect(inBar(page, name)).toBeInViewport()
    await expect(bar(page).getByRole('link', { name: 'Open it' })).toBeInViewport({ ratio: 1 })
    await expect(bar(page).getByText('Kept.')).toBeInViewport({ ratio: 1 })
    await press(page, 'Redo')
    await expect(bar(page)).toContainText('Not kept yet')
    await expect(inside.getByText('Pressed 0 times')).toBeVisible()
  })

test('what the person arranges is a step like any other, and one that they close too', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  const { bench, pressed, id } = await begin(page, create, [arranges(beside(), 0)])
  await send(page, 'Put my runs at its left')
  await expect(panel(page, 'Runs')).toBeVisible()
  await endedTurns(bench, id, 2)
  const steps = async () => {
    const { steps } = await draftOf(page, id)
    return steps.map(({ by, did }: { by: string; did: string }) => `${by} ${did}`)
  }
  await tab(page, 'Arrange').click()
  await page.keyboard.press('Shift+ArrowRight')
  await expect.poll(steps).toEqual(['agent change', 'person arrange'])
  await tab(page, 'Done').click()
  await expect(bar(page)).toBeVisible()
  await expect(pressed).toHaveText('Pressed 1 times')
  await tab(page, 'Close Runs').click()
  await expect(panel(page, 'Runs')).toHaveCount(0)
  await expect.poll(steps).toEqual(['agent change', 'person arrange', 'person arrange'])
  expect((await draftOf(page, id)).columns).toHaveLength(1)
  await expect(pressed).toHaveText('Pressed 1 times')
})

test('“Files” and “It may” are in the menu of a panel', async ({ page, create }) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  await begin(page, create, [arranges(beside(), 0)])
  await send(page, 'Put my runs at its left')
  await expect(panel(page, 'Runs')).toBeVisible()
  const made = panel(page, 'Counter')
  await made.getByRole('button', { name: 'Files, and what it may do' }).click()
  await made.getByRole('button', { name: 'It may', exact: true }).click()
  await expect(made.getByRole('listitem').filter({ hasText: /^Read: Run/ })).toBeVisible()
  await made.getByRole('button', { name: 'Back' }).click()
  await expect(made.getByText(/^Read: Run/)).toHaveCount(0)
})

test('in a workspace that you had, what is new and what changed says so', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  const mine = (...panels: string[]) => workspace('Mine', ['1', ...panels])
  const changed = 'id: runs, tool: flab/run-list, title: All runs'
  const { bench, id } = await begin(page, create, [
    { flab_quietly: ['read_workspace', { name: 'mine' }] },
    arranges(mine(changed, count), 0, 'mine'),
  ])
  bench.write('flab/workspaces/mine.yaml', mine(runs))
  await expect(page.getByRole('link', { name: 'Mine' })).toBeVisible()
  await send(page, 'Put it into Mine')
  await expect(panel(page, 'All runs').getByText('Changed', { exact: true })).toBeVisible()
  await expect(panel(page, 'Counter').getByText('New', { exact: true })).toBeVisible()
  await expect(stage(page).getByRole('heading', { name: 'Mine' })).toBeVisible()
  // It has a title already.
  await expect(title(page)).toHaveCount(0)
  await endedTurns(bench, id, 2)
  await press(page, 'Keep')
  await expect(bar(page)).toContainText('Kept.')
  await expect(stage(page).getByText('New', { exact: true })).toHaveCount(0)
})

test('a tool of yours that runs commands waits again when the agent gives it another value', async ({
  page,
  create,
}) => {
  const costs = (word: string) => workspace('Costs', ['3', withWord(word)], ['7', count])
  const { bench, id } = await begin(
    page,
    create,
    [arranges(costs('one'), 0), { say: 'It is at its left.' }],
    [arranges(costs('two'), 1), { say: 'It says something else.' }],
  )
  bench.write('flab/tools/says/extension.yaml', says)
  await send(page, 'Put what it says beside it')
  const open = panel(page, 'Says').getByRole('button', { name: 'Open it' })
  await expect(open).toBeVisible()
  await expect(panel(page, 'Says')).toContainText('echo one')
  await open.click()
  await expect(open).toHaveCount(0)
  // The command still asks before it first runs.
  await expect(panel(page, 'Says')).toContainText('This tool wants to run the command')
  await endedTurns(bench, id, 2)
  await send(page, 'Let it say something else')
  await expect(open).toBeVisible()
  await expect(panel(page, 'Says').locator('iframe')).toHaveCount(0)
  await endedTurns(bench, id, 3)
})

test('“Keep” keeps the version of a tool that is on the page', async ({ page, create }) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  const version = (word: string) => ({
    ...counter,
    'main.ts': counter['main.ts'].replaceAll('Pressed', word),
  })
  const { bench, pressed, id } = await begin(
    page,
    create,
    [arranges(beside(), 0), { say: 'Your runs are at its left.' }],
    [shows('counter', version('Second')), { say: 'It has another word.' }],
    [shows('counter', version('Third')), { say: 'And one more.' }],
  )
  const inside = panel(page, 'Counter').frameLocator('iframe[title="Counter"]')
  const kept = () => readFileSync(bench.path('flab/tools/counter/main.ts'), 'utf8')
  await send(page, 'Put my runs at its left')
  await expect(panel(page, 'Runs')).toBeVisible()
  await expect(stage(page)).toContainText('“Keep” adds “Counter” to your tools.')
  await endedTurns(bench, id, 2)
  // Only the tool is another one.
  let build = () => {}
  const mayBuild = new Promise<void>((done) => {
    build = done
  })
  await page.route('**/api/tools/counter/preview', async (route) => {
    await mayBuild
    await route.continue()
  })
  await send(page, 'Another word')
  await expect(stage(page)).toContainText('“Keep” waits until the newest version')
  await expect(inBar(page, 'Keep')).toHaveAttribute('aria-disabled', 'true')
  await expect(pressed).toHaveText('Pressed 1 times')
  build()
  await expect(inside.getByText('Second 0 times')).toBeVisible()
  await endedTurns(bench, id, 3)

  // As a page that hasn't heard of the newest one.
  await page.route('**/workspace/keep', async (route) => {
    const wish = route.request().postDataJSON()
    expect(wish.tools).toEqual({ counter: 2 })
    await route.continue({ postData: { ...wish, tools: { counter: 1 } } })
  })
  await press(page, 'Keep')
  await expect(stage(page).getByRole('alert')).toContainText('so nothing was kept')
  await expect(bar(page)).toContainText('Not kept yet')
  expect(existsSync(bench.path('flab/tools/counter'))).toBe(false)
  await page.unroute('**/workspace/keep')
  await press(page, 'Keep')
  await expect(bar(page)).toContainText('Kept.')
  await expect(stage(page).getByRole('alert')).toHaveCount(0)
  expect(kept()).toContain('Second')

  // One that comes after it can be kept too.
  await send(page, 'One more')
  await expect(inside.getByText('Third 0 times')).toBeVisible()
  await expect(bar(page)).toContainText('Not kept yet')
  await endedTurns(bench, id, 4)
  await expect(stage(page)).toContainText('“Keep” changes your tool “Counter”.')
  await press(page, 'Keep')
  await expect(bar(page)).toContainText('Kept.')
  expect(kept()).toContain('Third')
})

test('before “Keep” it says which tools change, and what it takes the place of', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  const mine = (...panels: string[]) => workspace('Mine', ['1', ...panels])
  const { bench, id } = await begin(page, create, [
    { flab_quietly: ['read_workspace', { name: 'mine' }] },
    shows('says', {
      'extension.yaml': says.replace('echo one', 'echo two').replace('Says', 'Tells'),
    }),
    arranges(mine(withWord('one'), count), 0, 'mine'),
  ])
  bench.write('flab/tools/says/extension.yaml', says)
  bench.write('flab/workspaces/mine.yaml', mine(withWord('one')))
  await expect(page.getByRole('link', { name: 'Mine' })).toBeVisible()
  await send(page, 'Put it into Mine')
  await expect(panel(page, 'Tells').getByText('Changed', { exact: true })).toBeVisible()
  await expect(panel(page, 'Counter').getByText('New', { exact: true })).toBeVisible()
  await expect(stage(page)).toContainText(
    '“Keep” adds “Counter” to your tools, and changes your tool “Says”. “Says” runs commands, and asks you at its first one.',
  )
  await endedTurns(bench, id, 2)
  const elsewhere = stage(page).getByText('This workspace was changed outside of this draft.')
  await expect(elsewhere).toHaveCount(0)
  bench.write('flab/workspaces/mine.yaml', mine(withWord('one'), waits))
  await expect(elsewhere).toBeVisible()
  await press(page, 'Keep')
  await expect(bar(page)).toContainText('Kept.')
  await expect(elsewhere).toHaveCount(0)
})

for (const [width, height] of [
  [320, 568],
  [1024, 768],
] as const)
  test(`what a tool wants to run is there in full in a small panel, at ${width}`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height })
    const pods = says.replace('Says', 'Pods of the shop').replaceAll('say', 'pods')
    const { bench, id } = await begin(page, create, [
      shows('pods', { 'extension.yaml': pods }),
      arranges(
        workspace(
          'Morning',
          ['3', runs],
          ['4', `${count.replace('2', '7')}`, 'id: pods, tool: local/pods, height: 3'],
        ),
        0,
      ),
    ])
    // So low a window has the field only there.
    if (isPhone(page)) await side(page, 'Talk').click()
    await send(page, 'My pods below')
    await endedTurns(bench, id, 2)
    if (isPhone(page)) {
      await side(page, 'Look').click()
      await tab(page, 'Pods of the shop').click()
      await expect(stage(page)).toContainText('“Pods of the shop” runs commands')
    }
    const slot = panel(page, 'Pods of the shop')
    const asks = slot.getByText('This tool wants to run the command')
    await expect(asks).toBeVisible()
    await atRest(page)
    // Columns that have no room beside each other are scrolled.
    await asks.scrollIntoViewIfNeeded()
    await expect(asks).toBeInViewport({ ratio: 1 })
    await expect(slot.getByRole('button', { name: 'Look at it' })).toBeInViewport({ ratio: 1 })
    expect(
      await asks.evaluate((element) => {
        const box = element.closest('.notes')
        return box && box.scrollHeight - box.clientHeight
      }),
    ).toBeLessThanOrEqual(1)
  })

test('a tool that you opened waits again when its value changes outside of the draft', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  const mine = (word: string, ...more: string[]) =>
    workspace('Mine', ['1', withWord(word), ...more])
  const { bench, id } = await begin(page, create, [
    { flab_quietly: ['read_workspace', { name: 'mine' }] },
    arranges(mine('one', runs), 0, 'mine'),
  ])
  bench.write('flab/tools/says/extension.yaml', says)
  bench.write('flab/workspaces/mine.yaml', mine('one'))
  await expect(page.getByRole('link', { name: 'Mine' })).toBeVisible()
  await send(page, 'Put my runs into Mine')
  const open = panel(page, 'Says').getByRole('button', { name: 'Open it' })
  await expect(open).toBeVisible()
  await endedTurns(bench, id, 2)
  await press(page, 'Undo')
  await expect(panel(page, 'Runs')).toHaveCount(0)
  await untilItCounts(open)
  await open.click()
  await expect(open).toHaveCount(0)
  bench.write('flab/workspaces/mine.yaml', mine('two'))
  await expect(open).toBeVisible()
  await expect(panel(page, 'Says').locator('iframe')).toHaveCount(0)
})

for (const theme of ['paper', 'night'])
  for (const [width, height] of [
    [390, 844],
    [1360, 560],
    [1440, 900],
  ] as const)
    test(`a workspace in the making fits, in ${theme} at ${width} × ${height}`, async ({
      page,
      create,
    }) => {
      await page.setViewportSize({ width, height })
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      const long = 'A_very_long_title_without_any_place_to_break_it_into_two'
      await begin(page, create, [arranges(three(long), 0)])
      await send(page, 'All of it')
      await expect(inBar(page, 'Undo')).toBeVisible()
      await expect(inBar(page, 'Keep')).toBeInViewport({ ratio: 1 })
      // The panels slide to their places, and what moves isn't measured exactly.
      await atRest(page)
      if (process.env.SHOTS) await page.waitForTimeout(1200)
      if (process.env.SHOTS)
        await page.screenshot({ path: `${process.env.SHOTS}/${width}-${height}-${theme}.png` })
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      if (width < 760) expect(await lowControls(page)).toEqual([])
    })
