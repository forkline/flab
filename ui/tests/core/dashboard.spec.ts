/**
 * The case of `docs/decisions/0089-dashboards-are-configured.md`, as a file of a workspace: what
 * others ask, in columns by lines of your own. The tickets are made up, and have the facts that a
 * connector says.
 */
import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { command, resize, slot, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { choose, file, fill, form, goTo, save } from './forms.ts'
import { asks, click, strip, write } from './talking.ts'
import { addTracker, printing } from './tickets.ts'

const daysAgo = (days: number) => new Date(Date.now() - days * 86_400_000).toISOString()
const address = (number: number) => `https://forge.example/acme/shop/issues/${number}`

/** One who isn't you or of the team opened it, `waited` days ago. */
const ticket = (number: number, title: string, waited: number, facts: object = {}) => ({
  id: `acme/shop#${number}`,
  title,
  url: address(number),
  state: 'open',
  container: 'acme/shop',
  author: 'robin',
  from: 'outside',
  opened: daysAgo(waited),
  unanswered_since: daysAgo(waited),
  ...facts,
})
const lastFrom = (who: 'outside' | 'you', days: number) => ({
  answered: 'yes',
  last_from: who,
  last_at: daysAgo(days),
})

const tickets = [
  ticket(41, 'Orders are sent twice', 2, { answered: 'no' }),
  ticket(38, 'Which plan has invoices?', 12, lastFrom('outside', 1)),
  ticket(35, 'The export stops at 500 rows', 20, lastFrom('you', 3)),
  ticket(31, 'A dark theme', 90, { ...lastFrom('you', 45), labels: ['accepted'] }),
  ticket(29, 'Let me sign in with a key', 60, lastFrom('you', 40)),
  ticket(27, 'It crashes on an empty cart', 33, lastFrom('outside', 4)),
  ticket(22, 'A bot found an old library', 5, { from: 'bot' }),
  // What you opened yourself isn't a request.
  ticket(19, 'Tidy up the build', 7, { from: 'you', answered: 'no' }),
]

/** What you noted about two of them. */
function note(bench: Bench, name: string, number: number, fields: object) {
  const change = {
    at: '2026-12-01T00:00:00Z',
    type: 'work.created',
    by: { who: 'account', through: 'page' },
    text: `Do #${number}`,
    source: { kind: 'flab/ticket', id: `acme/shop#${number}`, url: address(number) },
    ...fields,
  }
  bench.write(`home/data/flab/work/${name}.jsonl`, `${JSON.stringify(change)}\n`)
}

const yaml = (bench: Bench, name: string) =>
  readFileSync(bench.path(`flab/tools/${name}/extension.yaml`), 'utf8')

const lines = [
  '{ title: An agent asks, where: { agents: asking } }',
  '{ title: Agents at work, where: { agents: working } }',
  '{ title: To close, where: { waiting_for: close } }',
  '{ title: New, where: { answered: no } }',
  '{ title: Answer them, where: { last_from: outside } }',
  '{ title: Accepted, where: { labels: accepted } }',
  '{ title: Accepted, where: { work: open } }',
  '{ title: Waits for them, where: { last_from: [you, team] } }',
  '{ title: Not known }',
]

/** As the decision has it. */
const requests = (columns: string[]) => `title: Requests
layout:
  columns:
    - width: 2
      panels:
        - id: requests
          title: External requests
          reads: [flab/work]
          selects: { ticket: flab/ticket }
          query:
            from: flab/ticket
            where: { state: open, from: [outside, bot] }
            sort: unanswered_since
          show:
            board:
              columns:
${columns.map((line) => `                - ${line}\n`).join('')}\
              note: [container, author, { field: unanswered_since, format: age }]
    - width: 1
      panels:
        - { id: map, tool: flab/agents, inputs: { thing: { follow: requests.ticket } } }
`

async function openRequests(page: Page, bench: Bench, asked: object[] = tickets) {
  addTracker(bench, 'mine', 'My repositories', printing(asked))
  note(bench, 'closing', 27, { waiting_for: { type: 'text', text: 'close' } })
  note(bench, 'taken', 29, {})
  const { url } = await bench.serve(undefined, [])
  await bench.open(page)
  await page.goto(new URL('/#requests', url).href)
  const panel = slot(page, 'External requests')
  await panel.getByRole('button', { name: 'Look at the command of My repositories' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  return tool(page, 'External requests')
}

const column = (board: ReturnType<typeof tool>, name: string) =>
  board
    .locator('.flab-column')
    .filter({ has: board.locator('h3 .flab-name', { hasText: new RegExp(`^${name}$`) }) })
const titlesIn = (board: ReturnType<typeof tool>, name: string) =>
  column(board, name).locator('.flab-title')

test('the requests of others, in the columns of the decision', async ({ page, create }) => {
  const bench = await create()
  bench.write('flab/workspaces/requests.yaml', requests(lines))
  expect((await bench.flab('check', bench.path('flab'))).problems).toEqual([])
  await page.setViewportSize({ width: 2400, height: 800 })
  const board = await openRequests(page, bench)
  await expect(board.locator('h3 .flab-name')).toHaveText([
    'An agent asks',
    'Agents at work',
    'To close',
    'New',
    'Answer them',
    'Accepted',
    'Waits for them',
    'Not known',
  ])
  await expect(titlesIn(board, 'To close')).toHaveText(['It crashes on an empty cart'])
  await expect(titlesIn(board, 'New')).toHaveText(['Orders are sent twice'])
  await expect(titlesIn(board, 'Answer them')).toHaveText(['Which plan has invoices?'])
  // The longest unanswered first, by label and by work item.
  await expect(titlesIn(board, 'Accepted')).toHaveText([
    'A dark theme',
    'Let me sign in with a key',
  ])
  await expect(titlesIn(board, 'Waits for them')).toHaveText(['The export stops at 500 rows'])
  await expect(titlesIn(board, 'Not known')).toHaveText(['A bot found an old library'])
  await expect(column(board, 'New').locator('.flab-note')).toHaveText('acme/shop · robin · 2 days')
  // All of them are open, as the query asks for nothing else, so no card says it.
  await expect(board.locator('.flab-column .flab-pill:visible').getByText('open')).toHaveCount(0)
  await page.screenshot({ path: `${process.env.PICTURES ?? 'test-results'}/desktop.png` })

  // Each card that no work item is known for can become one, and Flab asks first.
  const made = column(board, 'New').getByRole('button', { name: /^Make a work item/ })
  await expect(column(board, 'Accepted').getByRole('button', { name: /^Make a/ })).toHaveCount(1)
  await made.click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('Make this a work item?')
  await expect(dialog).toContainText('workspaces/requests.yaml')
  await expect(dialog).toContainText('Orders are sent twice')
  await expect(dialog).toContainText(address(41))
  await dialog.getByRole('button', { name: 'Make the work item' }).click()
  await expect(made).toHaveCount(0)
  await command(page, 'Go to Work')
  await expect(page.getByText('Orders are sent twice').first()).toBeVisible()
})

test('what has waited for them for more than 30 days has a column of its own', async ({
  page,
  create,
}) => {
  const bench = await create()
  const old = '{ title: Close?, where: { last_from: [you, team], last_at: { older_than: 30d } } }'
  bench.write('flab/workspaces/requests.yaml', requests([old, ...lines]))
  const board = await openRequests(page, bench)
  await expect(titlesIn(board, 'Close\\?')).toHaveText([
    'A dark theme',
    'Let me sign in with a key',
  ])
  await expect(titlesIn(board, 'Waits for them')).toHaveText(['The export stops at 500 rows'])
})

test('the requests on a phone', async ({ page, create }) => {
  const bench = await create()
  bench.write('flab/workspaces/requests.yaml', requests(lines))
  await page.setViewportSize({ width: 390, height: 844 })
  const board = await openRequests(page, bench)
  const columns = board.getByRole('group', { name: 'Columns' })
  await expect(columns.getByRole('button')).toHaveCount(8)
  await columns.getByRole('button', { name: 'New 1' }).click()
  await expect(titlesIn(board, 'New')).toBeVisible()
  expect(await sticksOut(page.mainFrame())).toEqual(fits)
  await page.screenshot({ path: `${process.env.PICTURES ?? 'test-results'}/phone.png` })
  const frame = await (
    await page.locator('iframe[title="External requests"]').elementHandle()
  )?.contentFrame()
  if (!frame) throw new Error('the board has no frame')
  await expectReadable(frame)
  expect(await lowControls(frame)).toEqual([])
  expect(await sticksOut(frame)).toEqual(fits)
})

test('the form writes the lines of a board and a second line of several fields', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve(undefined, [])
  await bench.open(page)
  await goTo(page, 'tools/new')
  await fill(page, 'Title', 'Asked of us')
  await fill(page, 'Folder', 'asked')
  await choose(page, 'Show', 'flab/ticket')
  await choose(page, 'Show it as', 'board')
  await form(page).getByRole('button', { name: 'Write lines for the columns yourself' }).click()
  // It starts from a few lines that fit tickets.
  await expect(file(page)).toContainText('title: Not known')
  await fill(page, 'Title of column 1', 'Close?')
  await choose(page, 'Add a condition to column 1', 'last_at')
  await fill(page, 'Where last_at is older than', '2w')
  await form(page).getByRole('button', { name: 'Remove answered from column 1' }).click()
  const forward = form(page).getByRole('button', { name: 'Move column 2 forward' })
  await forward.focus()
  await page.keyboard.press('Enter')
  await choose(page, 'Second line', 'author')
  await choose(page, 'Add to the second line', 'opened')
  await choose(page, 'Part 2 looks like', 'age')
  await expect(file(page)).toContainText('older_than: 2w')
  await resize(page, { width: 390, height: 844 })
  for (const mode of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: mode })
    await expectReadable(page.mainFrame())
    // The page takes a moment to lay itself out again.
    await expect.poll(() => lowControls(page.mainFrame())).toEqual([])
    await expect.poll(() => sticksOut(page.mainFrame())).toEqual(fits)
  }
  await page.setViewportSize({ width: 1280, height: 800 })
  await save(page)
  const saved = yaml(bench, 'asked')
  expect(saved).toContain('{ title: Close?, where: { last_at: { older_than: 2w } } }')
  expect(saved).toContain('format: age')
  expect(saved.indexOf('title: Answer them')).toBeLessThan(saved.indexOf('title: Close?'))
  expect((await bench.flab('check', bench.path('flab'))).problems).toEqual([])

  // Without any line, the place to write them stays.
  await goTo(page, 'tools/edit/asked')
  const remove = form(page).getByRole('button', { name: /^Remove column/ })
  await expect(remove.first()).toBeVisible()
  while ((await remove.count()) > 0) await remove.last().click()
  await form(page).getByRole('button', { name: 'Add a line' }).click()
  await expect(form(page).getByLabel('Title of column 1', { exact: true })).toHaveValue('')
  await expect(form(page)).toContainText('Write a value for it.')

  // What a table has as columns says something else, so it isn't kept, and neither way round.
  await goTo(page, 'tools/edit/asked')
  await choose(page, 'Show it as', 'table')
  await expect(file(page)).not.toContainText('older_than')
})

/** For looking at it: 40 tickets, a few of them with long words. */
const many = Array.from({ length: 40 }, (_, at) => {
  const facts = [
    { answered: 'no' },
    lastFrom('outside', 2),
    lastFrom('you', 9),
    { ...lastFrom('you', 50), labels: ['accepted'] },
    {},
  ][at % 5] as object
  const title =
    at % 7 === 0
      ? 'The export of all invoices of last year stops after five hundred rows without a word'
      : `The total is off by a cent, case ${at + 1}`
  return ticket(100 + at, title, 1 + at * 3, facts)
})

test('40 tickets on a desktop and a phone', async ({ page, create }) => {
  const bench = await create()
  const panel = '        - { id: talk, tool: flab/conversation }\n'
  bench.write('flab/workspaces/requests.yaml', requests(lines) + panel)
  await page.setViewportSize({ width: 2400, height: 1000 })
  const board = await openRequests(page, bench, many)
  await expect(board.locator('.flab-column li')).toHaveCount(40)
  await page.screenshot({ path: `${process.env.PICTURES ?? 'test-results'}/desktop-40.png` })
  await resize(page, { width: 390, height: 844 })
  const names = board.getByRole('group', { name: 'Columns' })
  // One row, which scrolls sideways and fades where there is more.
  const rows = await names
    .getByRole('button')
    .evaluateAll((all) => new Set(all.map((one) => (one as HTMLElement).offsetTop)).size)
  expect(rows).toBe(1)
  await expect(names).toHaveAttribute('data-more', '')
  // The keyboard reaches the last one, and it comes into sight, as the chosen one does.
  const last = names.getByRole('button', { name: /^Not known/ })
  await last.focus()
  await page.keyboard.press('Enter')
  await expect(last).toHaveAttribute('aria-pressed', 'true')
  await expect(last).toBeInViewport({ ratio: 1 })
  await expect(names).toHaveAttribute('data-before', '')
  await page.screenshot({ path: `${process.env.PICTURES ?? 'test-results'}/phone-40-end.png` })
  const first = names.getByRole('button', { name: /^New/ })
  await first.click()
  await expect(first).toHaveAttribute('aria-pressed', 'true')
  await expect(first).toBeInViewport({ ratio: 1 })
  await page.screenshot({ path: `${process.env.PICTURES ?? 'test-results'}/phone-40.png` })
  const frame = await (
    await page.locator('iframe[title="External requests"]').elementHandle()
  )?.contentFrame()
  if (!frame) throw new Error('the board has no frame')
  for (const mode of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: mode })
    await expectReadable(frame)
    expect(await lowControls(frame)).toEqual([])
    expect(await sticksOut(frame)).toEqual(fits)
  }
})

/** A pull request as a connector gives it: it is its own only change. */
const pull = (number: number, title: string, waited: number, change: object, facts: object = {}) =>
  ticket(number, title, waited, {
    type: 'change',
    branch: `fix/case-${number}`,
    branch_repository: 'robin/shop',
    changes: [{ id: `acme/shop#${number}`, url: address(number), state: 'open', ...change }],
    ...facts,
  })

test('pull requests in columns by what they wait for', async ({ page, create }) => {
  const bench = await create()
  const pulls = [
    pull(61, 'Round to the nearest cent', 2, { asks_me: true, checks: 'passed' }),
    pull(58, 'Cache the exchange rates', 9, { checks: 'failed' }, { closes: ['acme/shop#12'] }),
    pull(55, 'A dark theme for receipts', 4, { draft: true }),
    pull(52, 'Say which address a parcel goes to', 6, { review: 'approved', checks: 'passed' }),
    pull(49, 'Update the terms', 1, {}),
  ]
  const columns = [
    '{ title: Review them, where: { asks_me: true } }',
    '{ title: Drafts, where: { draft: true } }',
    '{ title: Checks failed, where: { checks: failed } }',
    '{ title: Ready, where: { review: approved, checks: passed } }',
    '{ title: Not known }',
  ]
  const file = requests(columns)
    .replace('state: open, from: [outside, bot]', 'state: open, type: change')
    .replace('[container, author,', '[id, author, branch,')
  bench.write('flab/workspaces/requests.yaml', file)
  expect((await bench.flab('check', bench.path('flab'))).problems).toEqual([])
  await page.setViewportSize({ width: 2400, height: 700 })
  const board = await openRequests(page, bench, pulls)
  await expect(titlesIn(board, 'Review them')).toHaveText(['Round to the nearest cent'])
  await expect(titlesIn(board, 'Drafts')).toHaveText(['A dark theme for receipts'])
  await expect(titlesIn(board, 'Checks failed')).toHaveText(['Cache the exchange rates'])
  await expect(titlesIn(board, 'Ready')).toHaveText(['Say which address a parcel goes to'])
  await expect(titlesIn(board, 'Not known')).toHaveText(['Update the terms'])
  await page.screenshot({ path: `${process.env.PICTURES ?? 'test-results'}/pulls.png` })
})

test('a ticket that a person sends to a conversation has its agents, also on the map', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[asks('echo sent')], [{ say: 'Done.' }]] })
  const panel = '        - { id: talk, tool: flab/conversation }\n'
  bench.write('flab/workspaces/requests.yaml', requests(lines) + panel)
  await page.setViewportSize({ width: 2400, height: 900 })
  const board = await openRequests(page, bench)
  await board.getByRole('button', { name: /^Orders are sent twice/ }).click()
  const map = tool(page, 'Agents')
  await expect(map.getByText('Nothing works on this ticket.')).toBeVisible()
  await command(page, 'New conversation')
  await click(page, /^Add /)
  await write(page, 'Look at this.')
  await expect(strip(page).getByRole('button', { name: /Allow/ }).first()).toBeVisible()

  await page.evaluate(() => {
    location.hash = 'requests'
  })
  await expect(titlesIn(board, 'An agent asks')).toHaveText(['Orders are sent twice'])
  await expect(titlesIn(board, 'New')).toHaveCount(0)
  await board.getByRole('button', { name: /^Orders are sent twice/ }).click()
  await expect(map.getByRole('treeitem')).toHaveCount(1)
  await page.screenshot({ path: `${process.env.PICTURES ?? 'test-results'}/works-on.png` })
  // Another ticket has none.
  await board.getByRole('button', { name: /^Which plan has invoices/ }).click()
  await expect(map.getByText('Nothing works on this ticket.')).toBeVisible()
  // Back to it, the map has the tree, and reads what an agent there said.
  await board.getByRole('button', { name: /^Orders are sent twice/ }).click()
  await map.getByRole('treeitem', { name: /^Main agent/ }).click()
  await expect(map.getByRole('group', { name: 'Its words and tool calls' })).toContainText(
    'Look at this.',
  )
})
