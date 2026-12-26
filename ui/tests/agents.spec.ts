import type { Agent, AgentRow } from '@forkline/flab-tool'
import { expect, type Frame, type Page } from '@playwright/test'
import { test } from './pressing.ts'
import { openTry } from './try.ts'

const four: AgentRow[] = [
  { id: 'f', title: 'Foreman', state: 'waiting' },
  { id: 'a', parent: 'f', title: 'Find callers', state: 'done' },
  { id: 'b', parent: 'f', title: 'Change shop', state: 'working', doing: 'Edit checkout.ts' },
  { id: 'c', parent: 'b', title: 'Run tests', state: 'working' },
  { id: 'd', parent: 'f', title: 'Change billing', state: 'asking', asks: 'May I?' },
]

async function show(page: Page, data: AgentRow[]): Promise<Frame> {
  const frame = await openTry(page)
  await frame.evaluate((data) => {
    window.block = window.blocks.agents(document.body, {
      label: 'Agents',
      onSelect: (agent) => window.said.push(agent.id),
    })
    window.block.show(data)
  }, data)
  return frame
}

const item = (frame: Frame, title: string) =>
  frame.getByRole('treeitem', { name: new RegExp(`^(Elsewhere: )?${title}`) })
const items = (frame: Frame) => frame.getByRole('treeitem')
const counts = (frame: Frame) => frame.getByRole('group', { name: 'Counts' })

test('says who works, who asks and who started whom, also to a screen reader', async ({ page }) => {
  const frame = await show(page, four)
  await expect(counts(frame)).toHaveText('4 agents2 work1 asks you')
  await expect(items(frame)).toHaveCount(5)
  await expect(item(frame, 'Foreman')).toHaveAttribute('aria-level', '1')
  await expect(item(frame, 'Foreman')).toHaveAttribute('aria-expanded', 'true')
  await expect(item(frame, 'Run tests')).toHaveAttribute('aria-level', '3')
  await expect(item(frame, 'Run tests')).toContainText('started by Change shop')
  await expect(item(frame, 'Change billing')).toContainText('“May I?”')
  await expect(item(frame, 'Change billing')).toContainText('Asks you')
  await expect(item(frame, 'Find callers')).toContainText('Done')
})

test('has a shape and a word for every state', async ({ page }) => {
  const states = ['queued', 'starting', 'working', 'waiting', 'asking', 'done', 'failed'] as const
  const all = [...states, 'stopped' as const, 'unknown' as const]
  const frame = await show(
    page,
    all.map((state) => ({ id: state, title: `One`, state })),
  )
  const words = await frame.locator('.flab-state').allTextContents()
  expect(words).toEqual([
    ...['Queued', 'Starting', 'Working', 'Waiting', 'Asks you', 'Done', 'Failed', 'Stopped'],
    'Unknown',
  ])
  const shapes = await frame
    .locator('.flab-agent > .flab-mark')
    .evaluateAll((marks) => marks.map((mark) => mark.innerHTML))
  expect(new Set(shapes).size).toBe(9)
  // How it ended can be unknown although somebody saw it, so no more than that is claimed.
  await expect(frame.getByText('Flab didn’t note how it ended')).toBeVisible()
})

test('works as a tree with the keyboard', async ({ page }) => {
  const frame = await show(page, four)
  await item(frame, 'Foreman').focus()
  await page.keyboard.press('ArrowDown')
  await expect(item(frame, 'Find callers')).toBeFocused()
  await page.keyboard.press('End')
  await expect(item(frame, 'Change billing')).toBeFocused()
  await page.keyboard.press('Home')
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowDown')
  await expect(item(frame, 'Change shop')).toBeFocused()
  await page.keyboard.press('ArrowRight')
  await expect(item(frame, 'Run tests')).toBeFocused()
  await page.keyboard.press('ArrowLeft')
  await expect(item(frame, 'Change shop')).toBeFocused()
  await page.keyboard.press('ArrowLeft')
  await expect(item(frame, 'Change shop')).toHaveAttribute('aria-expanded', 'false')
  await expect(item(frame, 'Change shop')).toContainText('1 folded · 1 works')
  await expect(items(frame)).toHaveCount(4)
  await page.keyboard.press('ArrowRight')
  await expect(items(frame)).toHaveCount(5)
  expect(await frame.evaluate(() => window.said)).toEqual([])
  await page.keyboard.press('Enter')
  await expect(item(frame, 'Change shop')).toHaveAttribute('aria-selected', 'true')
  expect(await frame.evaluate(() => window.said)).toEqual(['b'])
  // Only one line is reached with Tab.
  await expect(frame.locator('[role=treeitem][tabindex="0"]')).toHaveCount(1)
})

test('keeps the order, the focus and what was folded when states change', async ({ page }) => {
  const frame = await show(page, four)
  await item(frame, 'Change shop').focus()
  await page.keyboard.press('ArrowLeft')
  await frame.evaluate((data) => {
    window.block.show(data.map((one) => (one.id === 'd' ? { ...one, state: 'done' } : one)))
  }, four)
  await expect(item(frame, 'Change shop')).toBeFocused()
  await expect(item(frame, 'Change shop')).toHaveAttribute('aria-expanded', 'false')
  await expect(items(frame).locator('.flab-name')).toHaveText([
    ...['Foreman', 'Find callers', 'Change shop', 'Change billing'],
  ])
  await expect(counts(frame)).toHaveText('4 agents2 work')
})

/** Thirty-two agents: a branch that is over, many that are done, and one that asks. */
const many: AgentRow[] = [
  { id: 'f', title: 'Foreman', state: 'waiting' },
  { id: 'old', parent: 'f', title: 'Survey', state: 'done' },
  { id: 'old1', parent: 'old', title: 'Look', state: 'done' },
  { id: 'web', parent: 'f', title: 'Pages', state: 'working' },
  ...Array.from({ length: 26 }, (_, n) => ({
    id: `w${n}`,
    parent: 'web',
    title: `Page ${n}`,
    state: 'done' as const,
  })),
  { id: 'api', parent: 'f', title: 'Services', state: 'waiting' },
  { id: 'ask', parent: 'api', title: 'Stock', state: 'asking' },
  { id: 'mail', parent: 'f', title: 'Mail', state: 'done' },
  { id: 'broke', parent: 'mail', title: 'Sender', state: 'failed' },
]

test('folds what is over among many, and never what needs you', async ({ page }) => {
  const frame = await show(page, many)
  await expect(items(frame)).toHaveCount(8)
  // A branch with a failure inside stays open, though the rest of it is over.
  await expect(item(frame, 'Mail')).toHaveAttribute('aria-expanded', 'true')
  await expect(item(frame, 'Survey')).toHaveAttribute('aria-expanded', 'false')
  await expect(item(frame, '26 finished agents')).toHaveAttribute('aria-expanded', 'false')
  await expect(item(frame, 'Stock')).toBeVisible()
  await item(frame, '26 finished agents').click()
  await expect(items(frame)).toHaveCount(34)
  await item(frame, '26 finished agents').click()
  // A branch that you folded says what is in it, and the count leads there.
  await item(frame, 'Services').focus()
  await page.keyboard.press('ArrowLeft')
  await expect(item(frame, 'Services')).toContainText('1 folded · 1 asks you')
  await counts(frame).getByRole('button', { name: '1 asks you' }).click()
  await expect(item(frame, 'Stock')).toBeFocused()
  expect(await frame.evaluate(() => window.said)).toEqual(['ask'])
})

test('goes with a count from one to the next, also to where nobody looks', async ({ page }) => {
  const asking = (n: number): AgentRow => ({
    id: `a${n}`,
    parent: 'f',
    title: `Ask ${n}`,
    state: 'asking',
  })
  const working = Array.from(
    { length: 40 },
    (_, n): AgentRow => ({ id: `w${n}`, parent: 'f', title: `Busy ${n}`, state: 'working' }),
  )
  const frame = await show(page, [
    { id: 'f', title: 'Foreman', state: 'waiting', waits_for: 42 },
    asking(1),
    ...working,
    asking(2),
  ])
  await expect(item(frame, 'Foreman')).toContainText('Waits for 42 agents')
  const chip = counts(frame).getByRole('button', { name: '2 ask you' })
  await chip.click()
  await expect(item(frame, 'Ask 1')).toBeFocused()
  await chip.click()
  await expect(item(frame, 'Ask 2')).toBeFocused()
  await expect(item(frame, 'Ask 2')).toBeInViewport()
  await chip.click()
  await expect(item(frame, 'Ask 1')).toBeFocused()
})

test('folds with the arrow, whose place is as large as a finger', async ({ browser }) => {
  const page = await browser.newPage({
    hasTouch: true,
    isMobile: true,
    viewport: { width: 390, height: 800 },
  })
  const frame = await show(page, four)
  const fold = item(frame, 'Change shop').locator('.flab-fold')
  const size = await fold.evaluate((element) => {
    const { width, height, top, left, right, bottom } = getComputedStyle(element, '::after')
    return { width, height, top, left, right, bottom }
  })
  expect([Number.parseFloat(size.width), Number.parseFloat(size.height)]).toEqual([44, 44])
  await fold.tap()
  await expect(item(frame, 'Change shop')).toHaveAttribute('aria-expanded', 'false')
  expect(await frame.evaluate(() => window.said)).toEqual([])
  await page.close()
})

test('marks who is elsewhere, and keeps a line for several apart from agents', async ({ page }) => {
  const frame = await show(page, [
    ...many,
    { id: 'far', parent: 'f', title: 'Far', state: 'working', place: 'ci' },
  ])
  await expect(item(frame, 'Far')).toContainText('Elsewhere: Far')
  await expect(item(frame, 'Far').locator(':scope > .flab-mark')).toHaveAttribute(
    'data-shape',
    'cloud',
  )
  await expect(frame.locator('.flab-agent > .flab-mark[data-shape=cloud]')).toHaveCount(1)
  const several = item(frame, '26 finished agents')
  await expect(several).toHaveAccessibleName('26 finished agents')
  await expect(several.locator('.flab-mark')).toHaveAttribute('data-state', 'several')
  await expect(several).not.toHaveAttribute('aria-selected', /./)
})

test('shows nothing about counts for one agent, and survives a circle of parents', async ({
  page,
}) => {
  const frame = await show(page, [{ id: 'a', title: 'Only one', state: 'working' }])
  await expect(items(frame)).toHaveCount(1)
  await expect(counts(frame)).toBeHidden()
  await frame.evaluate(() => {
    window.block.show([
      { id: 'a', parent: 'b', title: 'A', state: 'working' },
      { id: 'b', parent: 'a', title: 'B', state: 'working' },
    ])
  })
  await expect(items(frame)).toHaveCount(2)
})

test('says where one is that is elsewhere, and how old the news are', async ({ page }) => {
  const seen = Date.now() - 200_000
  const frame = await show(page, [
    { id: 'f', title: 'Foreman', state: 'working' },
    { id: 'c', parent: 'f', title: 'Far', state: 'working', place: 'ci', seen },
  ])
  await expect(item(frame, 'Far').locator('.flab-place')).toHaveText('ci')
  await expect(item(frame, 'Far')).toContainText('Last seen 3 min ago')
  await expect(item(frame, 'Far')).toHaveAttribute('data-stale', 'true')
  await expect(item(frame, 'Foreman')).not.toContainText('seen')
})

test('moves only where something works, and not with reduced motion', async ({ page }) => {
  const frame = await show(page, four)
  const moving = () =>
    frame.evaluate(() => document.getAnimations().map((one) => (one as CSSAnimation).animationName))
  expect(await moving()).toEqual(['flab-breathe', 'flab-breathe'])
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await expect.poll(moving).toEqual([])
})

/**
 * A run of a Forkline foreman with its workers, in the shape of a `flab/agent`, after the table of
 * states in decision 0081, made by hand.
 */
function forkline(): Agent[] {
  const seen = new Date(Date.now() - 3 * 60_000).toISOString()
  const agent = (
    connection: string,
    id: string,
    parent: [string, string] | null,
    title: string,
    state: Agent['state'],
    word?: string,
  ): Agent => ({
    ref: { kind: 'flab/agent', connection, id },
    ...(parent && { parent: { kind: 'flab/agent', connection: parent[0], id: parent[1] } }),
    id,
    title,
    state,
    ...(word && { word }),
    ...(connection !== 'local' && { place: 'Forkline', seen }),
    can: [],
    cannot: { message: 'Flab can only look at Forkline so far' },
  })
  const elsewhere = 'forkline'
  const worker = (id: string, state: Agent['state'], word: string) =>
    agent(elsewhere, id, [elsewhere, 'run'], `Worker ${word}`, state, word)
  const foreman = (id: string, state: Agent['state'], word: string) =>
    agent(elsewhere, id, [elsewhere, 'run'], `Foreman ${word}`, state, word)
  return [
    agent(elsewhere, 'run', null, 'Foreman', 'working', 'working'),
    worker('1', 'queued', 'pending'),
    worker('2', 'starting', 'claimed'),
    worker('3', 'working', 'running'),
    worker('4', 'waiting', 'suspended'),
    worker('5', 'done', 'completed'),
    worker('6', 'failed', 'failed'),
    worker('7', 'stopped', 'cancelled'),
    foreman('8', 'asking', 'needs_you'),
    foreman('9', 'done', 'finished'),
    foreman('10', 'failed', 'stopped'),
    // The same names as agents here, which the connection keeps apart.
    agent('local', '3', [elsewhere, '3'], 'Agent on this computer', 'working'),
  ]
}

test('draws a Forkline run as it draws agents here, also with one of this computer below it', async ({
  page,
}) => {
  const frame = await show(page, forkline())
  // Nobody here talks to the run at the top, so it counts like all others.
  await expect(counts(frame)).toContainText('12 agents, 11 elsewhere')
  await expect(counts(frame)).toContainText('1 asks you on Forkline')
  await expect(counts(frame)).toContainText('2 failed')
  const foreman = frame.locator('[data-key="forkline/run"]')
  await expect(foreman).toHaveAttribute('aria-level', '1')
  for (const [title, state] of [
    ['Worker pending', 'Queued'],
    ['Worker claimed', 'Starting'],
    ['Worker running', 'Working'],
    ['Worker suspended', 'Waiting'],
    ['Worker completed', 'Done'],
    ['Worker failed', 'Failed'],
    ['Worker cancelled', 'Stopped'],
    ['Foreman needs_you', 'Asks you'],
    ['Foreman finished', 'Done'],
    ['Foreman stopped', 'Failed'],
  ] as const) {
    await expect(item(frame, title).locator('.flab-state')).toHaveText(state)
  }
  // The other side's own word is there too, with where it is and how old the news is.
  // Flab has a word for it, so the other side's is only there for the line that is looked at.
  const raw = item(frame, 'Worker suspended').getByText('“suspended” there')
  await expect(raw).toBeHidden()
  await item(frame, 'Worker suspended').focus()
  await expect(raw).toBeVisible()
  await expect(foreman.locator('.flab-place')).toHaveText('Forkline')
  await expect(foreman).toContainText('Last seen 3 min ago')
  // Below it, the place isn't said again, but the mark is there.
  await expect(item(frame, 'Worker running')).toContainText('Last seen 3 min ago')
  await expect(item(frame, 'Worker running').getByText('Elsewhere')).toBeVisible()
  const here = item(frame, 'Agent on this computer')
  await expect(here).toHaveAttribute('aria-level', '3')
  await expect(here).not.toContainText('last seen')
  await expect(here.getByText('Elsewhere')).toBeHidden()
})

test('shows what would draw nothing, in the map and in what code and logs show', async ({
  page,
}) => {
  const frame = await show(page, [
    { id: 'f', title: 'Fore\u200bman', state: 'waiting' },
    { id: 'a', parent: 'f', title: 'ta\u{e0041}g', state: 'asking', asks: 'rm\u2028-rf\u2060 x' },
  ])
  await expect(item(frame, 'Fore⟨200B⟩man')).toBeVisible()
  const asking = item(frame, 'ta⟨E0041⟩g')
  await expect(asking).toContainText('“rm⟨2028⟩-rf⟨2060⟩ x”')
  await expect(asking).toContainText('started by Fore⟨200B⟩man')
  await frame.evaluate(() => {
    const place = () => document.body.appendChild(document.createElement('div'))
    window.blocks.diff(place()).show('diff --git a/f b/f\n@@ -1 +1 @@\n+one\u00adtwo\n')
    window.blocks.log(place()).show(['three\u200cfour'])
    window.blocks.text(place()).show('`five\u200dsix`')
  })
  for (const shown of ['one⟨00AD⟩two', 'three⟨200C⟩four', 'five⟨200D⟩six']) {
    await expect(frame.getByText(shown)).toBeVisible()
  }
})

test('has one agent at the top without a parent, and counts one whose parent is gone', async ({
  page,
}) => {
  const frame = await show(page, [
    { id: 'main', title: 'Main', state: 'working' },
    { id: 'a', parent: 'gone', title: 'Orphan', state: 'done' },
  ])
  await expect(counts(frame)).toHaveText('1 agent')
})

test('a count goes to the agents that its number is about', async ({ page }) => {
  const frame = await show(page, [
    { id: 'main', title: 'Main', state: 'working' },
    { id: 'a', parent: 'main', title: 'Helper', state: 'working' },
  ])
  const work = counts(frame).getByRole('button', { name: '1 work' })
  for (let press = 0; press < 3; press++) {
    await work.click()
    await expect(item(frame, 'Helper')).toBeFocused()
  }
})
