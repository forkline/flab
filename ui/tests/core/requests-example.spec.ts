/**
 * The example `examples/workspaces/requests.yaml` with its connection, copied as a person would, on
 * Flab's own connector for GitHub. A `gh` that isn't real gives one ticket for each column.
 */
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Locator, Page } from '@playwright/test'
import { command, resize, slot, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench } from './bench.ts'
import { saysWhatItMayDo } from './forms.ts'
import { asks, click, letItAsk, strip, write } from './talking.ts'
import { allow, asking, connect, Forkline } from './there.ts'
import { filters } from './tickets.ts'

const examples = join(import.meta.dirname, '../../../examples')
/** How the address of a session of Claude begins. Every id here is made up. */
const ADDRESS = 'https://claude.ai/code/session_'
const daysAgo = (days: number) => new Date(Date.now() - days * 86_400_000).toISOString()

type Who = 'ana' | 'kim' | 'robin' | 'bot'
const writer = (who: Who) => ({
  author: { login: who, __typename: who === 'bot' ? 'Bot' : 'User' },
  authorAssociation: who === 'kim' ? 'MEMBER' : who === 'ana' ? 'OWNER' : 'NONE',
})
const comments = (said: [Who, number][]) => ({
  totalCount: said.length,
  nodes: said.map(([who, days]) => ({ ...writer(who), createdAt: daysAgo(days) })),
})

interface Given {
  by?: Who
  opened: number
  said?: [Who, number][]
  labels?: string[]
}

const written = (number: number, title: string, given: Given) => ({
  number,
  title,
  ...writer(given.by ?? 'robin'),
  createdAt: daysAgo(given.opened),
  updatedAt: daysAgo(1),
  body: 'It is one cent off.',
  repository: { nameWithOwner: 'ana/shop' },
  labels: { nodes: (given.labels ?? []).map((name) => ({ name })) },
  assignees: { nodes: [] },
  milestone: null,
  comments: comments(given.said ?? []),
})

const issue = (number: number, title: string, given: Given) => ({
  ...written(number, title, given),
  url: `https://github.com/ana/shop/issues/${number}`,
  state: 'OPEN',
  stateReason: null,
  closedByPullRequestsReferences: { nodes: [] },
})

const pull = (
  number: number,
  title: string,
  given: Given & { draft?: boolean; asked?: boolean; approved?: boolean; checks?: string },
) => ({
  ...written(number, title, given),
  url: `https://github.com/ana/shop/pull/${number}`,
  pullState: 'OPEN',
  isDraft: given.draft ?? false,
  reviewDecision: given.approved ? 'APPROVED' : null,
  viewerDidAuthor: false,
  headRefName: `fix/case-${number}`,
  headRepository: { nameWithOwner: 'robin/shop' },
  reviews: comments([]),
  closingIssuesReferences: { nodes: [] },
  reviewRequests: { nodes: given.asked ? [{ requestedReviewer: { login: 'ana' } }] : [] },
  commits: {
    nodes: [{ commit: { statusCheckRollup: { state: given.checks ?? 'SUCCESS' } } }],
  },
})

const issues = [
  issue(41, 'Orders are sent twice', { opened: 2 }),
  issue(44, 'The search finds nothing with an accent', { opened: 6 }),
  issue(38, 'Which plan has invoices?', {
    opened: 12,
    said: [
      ['ana', 3],
      ['robin', 1],
    ],
  }),
  issue(35, 'The export stops at 500 rows', { opened: 20, said: [['kim', 3]] }),
  issue(31, 'A dark theme', { opened: 90, said: [['ana', 45]], labels: ['accepted'] }),
  issue(29, 'Let me sign in with a key', { opened: 60, said: [['ana', 40]] }),
  issue(27, 'It crashes on an empty cart', {
    opened: 33,
    said: [
      ['ana', 9],
      ['robin', 4],
    ],
  }),
  issue(22, 'A library that we use is old', { by: 'bot', opened: 5 }),
  // Only a bot wrote last, and there is more than Flab asks for: who had the last word isn't known.
  {
    ...issue(17, 'Prices with three decimals', { opened: 70 }),
    comments: { totalCount: 14, nodes: comments([['bot', 2]]).nodes },
  },
]
const pulls = [
  pull(61, 'Round to the nearest cent', { opened: 2, asked: true }),
  pull(58, 'Cache the exchange rates', { opened: 9, said: [['ana', 5]], checks: 'FAILURE' }),
  pull(55, 'A dark theme for receipts', { opened: 4, said: [['ana', 2]], draft: true }),
  pull(52, 'Say which address a parcel goes to', {
    opened: 6,
    said: [['ana', 1]],
    approved: true,
  }),
  pull(70, 'Bump the date library', { by: 'bot', opened: 3 }),
  pull(71, 'Bump the web server', { by: 'bot', opened: 8, checks: 'FAILURE' }),
]

const search = (nodes: object[]) =>
  JSON.stringify({
    data: {
      viewer: { login: 'ana' },
      search: { issueCount: nodes.length, pageInfo: { hasNextPage: false }, nodes },
    },
  })

/** The files as they are, and what `gh` finds. */
function copy(bench: Bench, asked = issues, open = pulls) {
  for (const file of ['connections/requests.yaml', 'workspaces/requests.yaml']) {
    bench.write(`flab/${file}`, readFileSync(join(examples, file), 'utf8'))
  }
  bench.commit('flab')
  answers(bench, asked, open)
}

/** What `gh` finds. */
function answers(bench: Bench, asked = issues, open = pulls) {
  bench.program(
    'gh',
    `for word in "$@"; do
  case "$word" in
    query=@*) query="\${word#query=@}"; query="\${query##*/}" ;;
    filter=*) printf '%s\\n' "\${word#filter=}" >> "$HOME/filters" ;;
  esac
done
cat "$HOME/gh/$query.json"
`,
  )
  bench.write('home/gh/tickets.graphql.json', search(asked))
  bench.write('home/gh/pulls.graphql.json', search(open))
}

/** A work item that was made from an issue. */
function note(bench: Bench, name: string, number: number, fields: object) {
  const change = {
    at: '2026-12-01T00:00:00Z',
    type: 'work.created',
    by: { who: 'account', through: 'page' },
    text: `Do #${number}`,
    source: {
      kind: 'flab/ticket',
      id: `ana/shop#${number}`,
      url: `https://github.com/ana/shop/issues/${number}`,
    },
    ...fields,
  }
  bench.write(`home/data/flab/work/${name}.jsonl`, `${JSON.stringify(change)}\n`)
}

const filter = 'is:open archived:false user:ana -author:@me'
const people = 'Requests of people'

/** "Set it up", the filter, the yes, and back. Nothing else is asked. */
async function setUp(page: Page, bench: Bench) {
  const { url } = await bench.serve(undefined, [])
  await bench.open(page)
  const workspace = new URL('/#requests', url).href
  await page.goto(workspace)
  const below = slot(page, people)
  await expect(below).toContainText('It needs your own: Search, as on GitHub.')
  await below.getByRole('link', { name: 'Set up Requests' }).click()
  const form = page.getByRole('main')
  await expect(form.getByRole('textbox')).toHaveCount(1)
  await expect(form).toContainText('user:NAME -author:@me')
  await form.getByRole('textbox').fill(filter)
  await saysWhatItMayDo(page)
  await form.getByRole('textbox').press('Enter')
  // Leaving the page takes this line away, so it isn't in the way later.
  await expect(page.getByText('Saved the connection “Requests”.')).toBeVisible()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await page.goto(workspace)
  return tool(page, people)
}

const column = (board: ReturnType<typeof tool>, name: string) =>
  board
    .locator('.flab-column')
    .filter({ has: board.locator('h3 .flab-name', { hasText: new RegExp(`^${name}$`) }) })
const titlesIn = (board: ReturnType<typeof tool>, name: string) =>
  column(board, name).locator('.flab-title')
const picture = (page: Page, name: string) =>
  page.screenshot({
    path: `${process.env.PICTURES ?? 'test-results'}/example-${name}.png`,
    animations: 'disabled',
  })

const columns = [
  'An agent asks',
  'Agents at work',
  'Merge or close',
  'To review',
  'Never answered',
  'To answer',
  'Not ready',
  'Accepted',
  'Silent for 30 days',
  'Waits for them',
  // Flab adds it for what fits no line.
  'Other',
]

test('the example, copied, set up and filled', async ({ page, create }) => {
  const bench = await create({ talk: [['until_cancelled'], [asks('echo sent')]] })
  copy(bench)
  note(bench, 'closing', 27, { waiting_for: { type: 'text', text: 'close' } })
  expect((await bench.flab('check', bench.path('flab'))).problems).toEqual([])
  await page.setViewportSize({ width: 1360, height: 900 })
  const board = await setUp(page, bench)

  await expect(board.locator('h3 .flab-name')).toHaveText(columns)
  await expect(titlesIn(board, 'Merge or close')).toHaveText([
    'It crashes on an empty cart',
    'Say which address a parcel goes to',
  ])
  await expect(titlesIn(board, 'To review')).toHaveText(['Round to the nearest cent'])
  // The longest unanswered first.
  await expect(titlesIn(board, 'Never answered')).toHaveText([
    'The search finds nothing with an accent',
    'Orders are sent twice',
  ])
  await expect(titlesIn(board, 'To answer')).toHaveText(['Which plan has invoices?'])
  await expect(titlesIn(board, 'Not ready')).toHaveText([
    'Cache the exchange rates',
    'A dark theme for receipts',
  ])
  await expect(titlesIn(board, 'Accepted')).toHaveText(['A dark theme'])
  await expect(titlesIn(board, 'Silent for 30 days')).toHaveText(['Let me sign in with a key'])
  await expect(titlesIn(board, 'Waits for them')).toHaveText(['The export stops at 500 rows'])
  await expect(titlesIn(board, 'Other')).toHaveText(['Prices with three decimals'])
  const bots = tool(page, 'From bots')
  await expect(titlesIn(bots, 'Failed on GitHub')).toHaveText(['Bump the web server'])
  await expect(titlesIn(bots, 'Passed on GitHub')).toHaveText(['Bump the date library'])
  await expect(titlesIn(bots, 'Others')).toHaveText(['A library that we use is old'])
  expect(filters(bench)).toContain(`is:pr ${filter}`)
  // What you said is yours, and the shared files are as they were.
  expect(bench.git('flab', 'status', '--porcelain')).toBe('')

  // Two go to agents from the conversation next to it. One works on, and one asks.
  const send = async (title: string) => {
    await board.getByRole('button', { name: new RegExp(`^${title}`) }).click()
    await command(page, 'New conversation')
    await letItAsk(page)
    await click(page, /^Add (?!a (?:picture|file)\b)/)
    await write(page, 'Look at this.')
    await page.evaluate(() => {
      location.hash = 'requests'
    })
  }
  await send('The search finds nothing')
  await expect(titlesIn(board, 'Agents at work')).toHaveText([
    'The search finds nothing with an accent',
  ])
  await send('Orders are sent twice')
  await expect(titlesIn(board, 'An agent asks')).toHaveText(['Orders are sent twice'])
  await board.getByRole('button', { name: /^Orders are sent twice/ }).click()
  // The whole question, and what answers it, without scrolling.
  for (const [width, height] of [
    [1920, 1080],
    [1360, 820],
  ] as const) {
    await page.setViewportSize({ width, height })
    const allow = strip(page).getByRole('button', { name: /Allow/ }).first()
    await expect(allow).toBeInViewport()
    await picture(page, `${width}`)
  }

  await resize(page, { width: 390, height: 844 })
  // One panel at a time.
  const panels = page.getByRole('button', { name: people, exact: true })
  await panels.click()
  const names = board.getByRole('group', { name: 'Columns' })
  await expect(names.getByRole('button')).toHaveCount(columns.length)
  await names.getByRole('button', { name: /^To review/ }).click()
  await expect(titlesIn(board, 'To review')).toBeVisible()
  expect(await sticksOut(page.mainFrame())).toEqual(fits)
  await picture(page, '390')
  const element = await page.locator(`iframe[title="${people}"]`).elementHandle()
  const frame = await element?.contentFrame()
  if (!frame) throw new Error('the board has no frame')
  await expectReadable(frame)
  expect(await lowControls(frame)).toEqual([])
  expect(await sticksOut(frame)).toEqual(fits)
  await page.getByRole('button', { name: 'From bots', exact: true }).click()
  await expect(bots.getByRole('button', { name: 'Failed on GitHub 1' })).toBeVisible()
  await page.waitForTimeout(1500)
  await picture(page, '390-bots')
})

test('from "New workspace" to the board of the example, with the page alone', async ({
  page,
  create,
}) => {
  const bench = await create()
  answers(bench)
  await bench.serve(undefined, [])
  await bench.open(page)
  await page.setViewportSize({ width: 1360, height: 900 })
  let count = 0
  const press = async (target: Locator) => {
    count++
    await target.click()
  }
  const button = (within: Page | Locator, name: string) =>
    within.getByRole('button', { name, exact: true })
  const dialog = page.getByRole('dialog')
  const main = page.getByRole('main')

  await press(button(page.getByRole('navigation', { name: 'Workspaces' }), 'Workspaces'))
  await press(button(dialog, 'New workspace'))
  count++
  await dialog.getByLabel('Start from').selectOption({ label: 'What others ask of you' })
  // It brings its name, and says which connection it asks.
  await expect(dialog.getByLabel('Name', { exact: true })).toHaveValue('Requests')
  await expect(dialog).toContainText('through the connection “requests”')
  await picture(page, 'new-workspace')
  await press(button(dialog, 'Make it'))
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Requests')
  await expect(main).toContainText('Only on this computer')
  const below = slot(page, people)
  await expect(below).toContainText('It needs your own: Search, as on GitHub.')
  const connection = bench.path('home/data/flab/connections/requests.yaml')
  expect(readFileSync(connection, 'utf8')).toBe(
    readFileSync(join(examples, 'connections/requests.yaml'), 'utf8'),
  )
  expect(existsSync(bench.path('flab/workspaces'))).toBe(false)

  await press(below.getByRole('link', { name: 'Set up Requests' }))
  // One thing is asked, and only then is it filled.
  await expect(main.getByRole('textbox')).toHaveCount(1)
  await expect(main).toContainText('user:NAME -author:@me')
  count++
  await main.getByRole('textbox').fill(filter)
  count++
  await saysWhatItMayDo(page)
  await main.getByRole('textbox').press('Enter')
  await expect(page.getByText('Saved the connection “Requests”.')).toBeVisible()
  await expect(dialog).toHaveCount(0)
  await press(
    page.getByRole('navigation', { name: 'Workspaces' }).getByRole('link', { name: 'Requests' }),
  )
  await expect(titlesIn(tool(page, people), 'Never answered')).toHaveCount(2)
  await expect(tool(page, 'From bots').getByRole('button').first()).toBeVisible()
  await press(button(main, 'Save to the file'))
  await press(button(dialog, 'Save to the file'))
  await expect(dialog).toHaveCount(0)
  console.log(`From “New workspace” with the example to the saved dashboard: ${count} presses`)
  expect((await bench.flab('check', bench.path('flab'))).problems).toEqual([])
})

test('without any request the example says so', async ({ page, create }) => {
  const bench = await create()
  copy(bench, [], [])
  await page.setViewportSize({ width: 1360, height: 900 })
  const board = await setUp(page, bench)
  await expect(slot(page, people)).toContainText('0 tickets')
  await expect(board.getByText('No open request from anybody.')).toBeVisible()
  await expect(tool(page, 'From bots').getByText('Nothing from a bot.')).toBeVisible()
  await picture(page, 'empty')
})

/** A pull request whose branch is in the repository it is for, or in a fork of it. */
const from = (
  number: number,
  title: string,
  branch: string,
  repository: string,
  words: { body?: string; message?: string; commit?: string } = {},
) => {
  const one = pull(number, title, { opened: number })
  return {
    ...one,
    body: words.body ?? one.body,
    headRefName: branch,
    headRepository: { nameWithOwner: repository },
    isCrossRepository: repository !== 'ana/shop',
    commits: {
      nodes: [
        {
          commit: {
            oid: words.commit ?? '0a1b2c3d'.repeat(5),
            message: words.message ?? 'Work',
            statusCheckRollup: { state: 'SUCCESS' },
          },
        },
      ],
    },
  }
}

test('a card says who made a pull request, and whether that is only a claim', async ({
  page,
  create,
}) => {
  const bench = await create({
    factory: `name: feature
start: build
stages:
  build: { worker: builder, checks: [test], next: { passed: done, failed: stopped } }
`,
  })
  const product = bench.path('flab/products/shop/product.yaml')
  const at = readFileSync(product, 'utf8').replace('example.com/shop', 'github.com/ana/shop')
  bench.write('flab/products/shop/product.yaml', at)
  bench.changeSettings({ repositories: { 'github.com/ana/shop': bench.path('shop') } })
  const fake = new Forkline()
  const stop = await fake.start()
  try {
    asking(fake)
    const named = fake.workers.r1?.[1] as unknown as { pull_request: { url: string } }
    named.pull_request.url = 'https://github.com/ana/shop/pull/88'
    connect(bench, fake)
    copy(bench, [], [])
    const run = await bench.start()
    await bench.waitFor(run, 'succeeded')
    const { name: left, commit } = (await bench.flab('show', run)).branch
    const session = (id: string) => ADDRESS + id
    const pulls = [
      // A run left this branch here, and the text also links a session.
      from(81, 'Left by a run', left, 'ana/shop', { body: session('MADEUP81'), commit }),
      from(89, 'Somebody added a commit', left, 'ana/shop'),
      from(82, 'Same name in a fork', left, 'robin/shop'),
      from(83, 'A branch of a stranger', 'claude/x', 'robin/shop'),
      from(84, 'A link in the text', 'fix', 'robin/shop', {
        body: `It is one cent off.\n\n${session('MADEUP84')}`,
      }),
      from(85, 'A link in the commit', 'fix', 'robin/shop', {
        message: `Round once\n\n${session('MADEUP85')}`,
      }),
      from(86, 'Hosts that only look alike', 'fix', 'robin/shop', {
        body: [
          session('MADEUP86').replace('claude.ai', 'claude.ai.example.com'),
          session('MADEUP86').replace('https://', 'https://example.com/?to=https://'),
          session('MADEUP86').replace('claude.ai', 'claude.ai@example.com'),
        ].join('\n'),
      }),
      from(87, 'A link that it only quotes', 'fix', 'robin/shop', {
        body: [
          `> They wrote ${session('MADEUP87')}`,
          'and went on.',
          '',
          '```',
          session('MADEUP87'),
          '```',
          `Such as \`${session('MADEUP87')}\` <!-- ${session('MADEUP87')} -->`,
        ].join('\n'),
      }),
      from(88, 'Named by Forkline', 'claude/y', 'ana/shop'),
    ]
    bench.write('home/gh/pulls.graphql.json', search(pulls))

    await page.setViewportSize({ width: 1920, height: 1080 })
    const board = await setUp(page, bench)
    const note = (title: string) =>
      board.locator('li').filter({ hasText: title }).locator('.flab-note')
    await expect(note('Left by a run')).toContainText('Made by Flab')
    await expect(note('Somebody added a commit')).toContainText('Flab made a branch of this name')
    await expect(note('Somebody added a commit')).not.toContainText('Made by')
    await expect(note('Same name in a fork')).not.toContainText(/Claude|Flab|Forkline/)
    await expect(note('A branch of a stranger')).toContainText('The branch says Claude')
    await expect(note('A link in the text')).toContainText('A link says Claude')
    await expect(note('A link in the commit')).toContainText('A link says Claude')
    await expect(note('Hosts that only look alike')).not.toContainText('Claude')
    await expect(note('A link that it only quotes')).not.toContainText('Claude')
    // Nobody has asked Forkline yet.
    await expect(note('Named by Forkline')).toContainText('The branch says Claude')

    // Somebody looks at the agents elsewhere, and the board that stays open hears of the report.
    const other = await page.context().newPage()
    await bench.open(other)
    await allow(other)
    await other.reload()
    await command(other, 'Agents on Forkline')
    await expect(tool(other, 'Agents').getByRole('treeitem').first()).toBeVisible()
    await page.bringToFront()
    // It asks every 20 seconds.
    await expect(note('Named by Forkline')).toContainText('Made by Forkline', { timeout: 45_000 })
    await other.close()
    await picture(page, 'made-by')
  } finally {
    await stop()
  }
})
