/** Runs as branches of the map of agents, and the same map as lanes over time. */

import type { AgentRow } from '@forkline/flab-tool'
import { expect, type Frame, type Page } from '@playwright/test'
import { test } from './pressing.ts'
import { openTry } from './try.ts'

const start = new Date('2026-12-24T09:00:00').getTime()
/** So many minutes after nine. */
const at = (minutes: number) => start + minutes * 60_000

const main: AgentRow = { id: 'f', title: 'Main agent', state: 'waiting', started: at(-30) }

const withRuns: AgentRow[] = [
  main,
  { id: 'a', parent: 'f', title: 'Find callers', state: 'working', started: at(-20) },
  { id: 'r', parent: 'f', kind: 'run', title: 'Move billing', state: 'working' },
  { id: 'r1', parent: 'r', kind: 'stage', title: 'build', state: 'working' },
  { id: 'r2', parent: 'r1', title: 'Fix tests', state: 'done' },
  { id: 'q', parent: 'f', kind: 'run', title: 'Price rules', state: 'asking', asks: 'Release?' },
  { id: 'q1', parent: 'q', kind: 'step', title: 'deploy', state: 'done' },
]

async function show(page: Page, data: AgentRow[], options: object = {}): Promise<Frame> {
  await page.clock.setFixedTime(at(0))
  const frame = await openTry(page)
  await frame.evaluate(
    ([data, options]) => {
      window.block = window.blocks.agents(document.body, {
        label: 'Agents',
        onSelect: (agent) => window.said.push(agent.id),
        onLook: (look: string) => window.said.push(look),
        ...(options as object),
      })
      window.block.show(data)
    },
    [data, options] as const,
  )
  return frame
}

const item = (frame: Frame, title: string) =>
  frame.getByRole('treeitem', { name: new RegExp(`^${title}`) })
const counts = (frame: Frame) => frame.getByRole('group', { name: 'Counts' })
const look = (frame: Frame, name: string) => frame.getByRole('button', { name, exact: true })

test('counts what works and asks in runs, and says how many agents are in them', async ({
  page,
}) => {
  const frame = await show(page, withRuns)
  // Neither a run nor a step is an agent, and a run isn't at work beside its stage.
  await expect(counts(frame)).toHaveText('3 agents, 2 in 2 runs2 work1 asks you')
  for (const [agents, words] of [
    [[main, withRuns[5]], '1 run'],
    [[main, ...withRuns.slice(2, 5)], '2 agents in a run'],
    [[main, withRuns[1], withRuns[5]], '1 agent, 1 run'],
    [[main], ''],
  ] as const) {
    await frame.evaluate((agents) => window.block.show(agents), agents)
    await expect(frame.locator('.flab-total')).toHaveText(words)
  }
  // One conversation with nothing else has no line above the tree at all.
  await expect(look(frame, 'Time')).toBeHidden()
})

test('counts a run that failed with its stage once', async ({ page }) => {
  const frame = await show(page, [
    main,
    { id: 'r', parent: 'f', kind: 'run', title: 'Move', state: 'failed' },
    { id: 'r1', parent: 'r', kind: 'stage', title: 'build', state: 'failed' },
  ])
  await expect(counts(frame)).toHaveText('1 agent in a run1 failed')
})

test('tells a run and its stages from agents by a shape and a word', async ({ page }) => {
  const frame = await show(page, withRuns)
  const shape = (title: string) => item(frame, title).locator(':scope > .flab-mark')
  await expect(shape('Find callers')).toHaveAttribute('data-shape', 'round')
  await expect(shape('Fix tests')).toHaveAttribute('data-shape', 'round')
  for (const title of ['Move billing', 'build', 'deploy']) {
    await expect(shape(title)).toHaveAttribute('data-shape', 'diamond')
  }
  // Heard after the name, and apart from it. Nobody is said to have started a run or a stage.
  const head = (title: string) => item(frame, title).locator('.flab-head')
  await expect(head('Move billing')).toContainText(
    'Move billing, a run, made from this conversation',
  )
  await expect(item(frame, 'Move billing').locator('.flab-kind')).toBeVisible()
  await expect(head('build')).toContainText('build, stage of Move billing')
  await expect(head('deploy')).toContainText('deploy, stage of Price rules')
  await expect(head('Fix tests')).toContainText('Fix tests, started by build')
})

const timed: AgentRow[] = [
  {
    ...main,
    spans: [
      { state: 'working', from: at(-30), to: at(-25) },
      { state: 'waiting', from: at(-25) },
    ],
  },
  {
    id: 'a',
    parent: 'f',
    title: 'Change invoices',
    state: 'done',
    started: at(-24),
    ended: at(-4),
    spans: [
      { state: 'working', from: at(-24), to: at(-18) },
      { state: 'asking', from: at(-18), to: at(-10) },
    ],
  },
  { id: 'b', parent: 'f', title: 'Lost', state: 'unknown', started: at(-22) },
  { id: 'c', parent: 'f', title: 'No times', state: 'done' },
  { id: 'd', parent: 'f', title: 'Queued', state: 'queued', started: at(-5), spans: [] },
]

test('shows the same agents as lanes, with the same selection and keys', async ({ page }) => {
  const frame = await show(page, timed)
  await item(frame, 'Change invoices').click()
  await expect(look(frame, 'Tree')).toHaveAttribute('aria-pressed', 'true')
  await look(frame, 'Time').click()
  await expect(look(frame, 'Time')).toHaveAttribute('aria-pressed', 'true')
  await expect(frame.getByRole('treeitem')).toHaveCount(5)
  await expect(item(frame, 'Change invoices')).toHaveAttribute('aria-selected', 'true')
  await item(frame, 'Change invoices').focus()
  await page.keyboard.press('ArrowDown')
  await expect(item(frame, 'Lost')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(item(frame, 'Lost')).toHaveAttribute('aria-selected', 'true')
  expect(await frame.evaluate(() => window.said)).toEqual(['a', 'time', 'b'])
})

test('says in words what a lane shows, and draws only what was recorded', async ({ page }) => {
  const frame = await show(page, timed, { look: 'time' })
  await expect(item(frame, 'Change invoices')).toContainText(
    'Started 08:36. Asked you 08:42 to 08:50, 8 min. Ended 08:56, after 20 min.',
  )
  await expect(item(frame, 'Main agent')).toContainText('Waits for agents since 08:35, 25 min.')
  await expect(item(frame, 'Lost')).toContainText('Its end wasn’t seen.')
  await expect(item(frame, 'No times')).toContainText('Flab doesn’t know when it started.')
  const bars = (title: string) =>
    item(frame, title)
      .locator('.flab-track > .flab-bar')
      .evaluateAll((all) => all.map((one) => one.className.replace('flab-bar flab-', '')))
  expect(await bars('Change invoices')).toEqual(['life', 'working', 'asking', 'start', 'stop'])
  // It was there, and nothing says that it did anything.
  expect(await bars('Queued')).toEqual(['life', 'start'])
  expect(await bars('No times')).toEqual([])
  await expect(item(frame, 'No times')).toContainText('Time unknown')
})

test('cuts a night out of the axis, so that the rest has room', async ({ page }) => {
  const night = 14 * 60
  const frame = await show(
    page,
    [
      { ...main, started: at(-night - 20), spans: [] },
      {
        id: 'a',
        parent: 'f',
        title: 'Short',
        state: 'done',
        started: at(-night - 20),
        ended: at(-night - 15),
      },
      {
        id: 'b',
        parent: 'f',
        title: 'Asked at night',
        state: 'done',
        started: at(-night - 15),
        ended: at(-2),
        spans: [
          { state: 'working', from: at(-night - 15), to: at(-night - 5) },
          { state: 'asking', from: at(-night - 5), to: at(-12) },
          { state: 'working', from: at(-12), to: at(-2) },
        ],
      },
    ],
    { look: 'time' },
  )
  const lane = item(frame, 'Short').locator('.flab-track')
  const whole = (await lane.boundingBox())?.width as number
  const short = (await lane.locator('.flab-working').boundingBox())?.width as number
  // Five minutes of about half an hour that are to scale, and not of fourteen hours.
  expect(short / whole).toBeGreaterThan(0.1)
  await expect(lane.locator('.flab-cut')).toHaveCount(1)
  await expect(frame.locator('.flab-cut-words')).toHaveText('14 h')
  // Yesterday has its day.
  await expect(item(frame, 'Asked at night')).toContainText('Asked you Wed 18:55 to 08:48')
})

const elsewhere: AgentRow[] = [
  { ...main, spans: [] },
  { id: 'a', parent: 'f', title: 'Here', state: 'working', started: at(-30) },
  { id: 'r', parent: 'f', kind: 'run', title: 'Move', state: 'working', started: at(-30) },
  {
    id: 'w',
    parent: 'a',
    title: 'Far',
    state: 'asking',
    place: 'Forkline',
    asks: 'May I?',
    started: at(-30),
    seen: at(-10),
    spans: [
      { state: 'working', from: at(-30), to: at(-20) },
      { state: 'asking', from: at(-20) },
    ],
  },
]

test('tells agents, runs and work elsewhere apart, in one tree', async ({ page }) => {
  const frame = await show(page, elsewhere)
  const shape = (title: string | RegExp) =>
    frame.getByRole('treeitem', { name: title }).locator(':scope > .flab-mark')
  for (const [title, name] of [
    ['Here', 'round'],
    [/Move.*, a run/, 'diamond'],
    ['Elsewhere: Far', 'cloud'],
  ] as const) {
    await expect(shape(title).first()).toHaveAttribute('data-shape', name)
  }
  const far = frame.getByRole('treeitem', { name: /^Elsewhere: Far/ })
  await expect(far).toHaveAttribute('aria-level', '3')
  await expect(far.locator('.flab-place')).toHaveText('Forkline')
  await expect(counts(frame)).toHaveText(
    '2 agents, 1 run, 1 elsewhere1 works1 asks you on Forkline',
  )
})

test('draws work elsewhere only until it was last heard of', async ({ page }) => {
  const frame = await show(page, elsewhere, { look: 'time' })
  const far = frame.getByRole('treeitem', { name: /^Elsewhere: Far/ })
  // It asked for ten minutes when it was last heard of, and not for twenty.
  await expect(far).toContainText('On Forkline. Started 08:30. Asks you since 08:40, 10 min.')
  await expect(far).toContainText('20 min so far. Last heard 08:50.')
  await expect(far).toContainText('seen 10 min ago')
  const box = async (name: string) => {
    const found = await far.locator(`.flab-track > .flab-${name}`).boundingBox()
    return found as { x: number; width: number }
  }
  const lane = (await far.locator('.flab-track').boundingBox()) as { x: number; width: number }
  const asked = await box('asking')
  // A third of the half hour is after the last news, and nothing is drawn there but that.
  expect((asked.x + asked.width - lane.x) / lane.width).toBeCloseTo(2 / 3, 1)
  await expect(far.locator('.flab-unheard')).toHaveCount(1)
  await expect(far.locator('.flab-working')).toHaveAttribute('data-away', 'true')
})

test('claims nothing about what nobody told of work elsewhere', async ({ page }) => {
  const frame = await show(
    page,
    [
      main,
      { id: 'u', title: 'Unknown', state: 'asking', place: 'Forkline', started: at(-20) },
      { id: 'w', parent: 'f', title: 'Since when', state: 'asking', place: 'Forkline' },
    ],
    { look: 'time' },
  )
  // Without a word about who started it, it isn't taken for the one that you talk to.
  await expect(frame.getByRole('group', { name: 'Counts' })).toContainText(
    '2 agents elsewhere2 ask you on Forkline',
  )
  await expect(frame.getByRole('treeitem', { name: /Elsewhere: Unknown/ })).toContainText(
    'Who started it isn’t known',
  )
  await expect(frame.getByRole('treeitem', { name: /Elsewhere: Since when/ })).not.toContainText(
    'Who started it',
  )
  await expect(frame.getByRole('treeitem', { name: /Elsewhere: Unknown/ })).toContainText(
    'Asks you, since when isn’t known',
  )
  await expect(
    frame
      .getByRole('treeitem', { name: /Elsewhere: Unknown/ })
      .locator('.flab-track > .flab-asking'),
  ).toHaveCount(0)
})

test('on a phone, a title keeps its room, and what stands next to it goes below', async ({
  page,
}) => {
  await page.setViewportSize({ width: 330, height: 800 })
  const frame = await show(page, [
    main,
    {
      id: 'r',
      parent: 'f',
      kind: 'run',
      title: 'Move the billing rules to one place',
      state: 'working',
    },
  ])
  const row = item(frame, 'Move the billing')
  const [name, chip] = await Promise.all(
    ['.flab-name', '.flab-kind'].map((part) => row.locator(part).first().boundingBox()),
  )
  expect(name?.width).toBeGreaterThan(90)
  expect(chip?.y).toBeGreaterThanOrEqual((name?.y ?? 0) + (name?.height ?? 0) - 1)
})

test('a time of waiting is not taken for a time of work', async ({ page }) => {
  // It was there all night, and waited for you all that time.
  const night = 14 * 60
  const frame = await show(
    page,
    [
      {
        id: 'f',
        title: 'Main agent',
        state: 'done',
        started: at(-night - 30),
        ended: at(0),
        spans: [
          { state: 'there', from: at(-night - 30), to: at(0) },
          { state: 'asking', from: at(-night), to: at(-10) },
        ],
      },
      { id: 'a', parent: 'f', title: 'Short', state: 'done', started: at(-8), ended: at(-1) },
    ],
    { look: 'time' },
  )
  await expect(frame.locator('.flab-axis')).toContainText('h')
  await expect(frame.locator('.flab-track > .flab-cut').first()).toBeAttached()
})

test('the legend names what is drawn, and a short line says when it began', async ({ page }) => {
  const legend = (frame: Frame) => frame.locator('.flab-legend .flab-key')
  const frame = await show(
    page,
    [
      {
        id: 'f',
        title: 'Main agent',
        state: 'working',
        started: at(-0.1),
        spans: [{ state: 'working', from: at(-0.1) }],
      },
      {
        id: 'a',
        parent: 'f',
        title: 'Short',
        state: 'done',
        started: at(-0.1),
        ended: at(-0.05),
      },
    ],
    { look: 'time' },
  )
  await expect(legend(frame)).toHaveText(['Works now', 'From start to end'])
  await expect(frame.locator('.flab-axis .flab-tick')).toHaveText('08:59')
})

test('over time, a screen reader still hears each state, and what a folded branch hides', async ({
  page,
}) => {
  const frame = await show(
    page,
    [
      main,
      { id: 'a', parent: 'f', title: 'Branch', state: 'done', started: at(-20), ended: at(-1) },
      { id: 'b', parent: 'a', title: 'Below', state: 'asking', started: at(-10) },
    ],
    { look: 'time' },
  )
  // Hidden from the eye, which has the lane, and not taken away.
  await expect(item(frame, 'Branch').locator('.flab-state')).toHaveCSS('display', 'block')
  await expect(item(frame, 'Branch')).toContainText('Done')
  await item(frame, 'Branch').focus()
  await page.keyboard.press('ArrowLeft')
  await expect(item(frame, 'Branch').locator('.flab-inside')).toBeVisible()
  await expect(item(frame, 'Branch').locator('.flab-inside')).toContainText('1 asks you')
})
