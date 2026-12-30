/** The example `examples/tools/tickets`, on Flab's own connector for GitHub. */
import type { Page } from '@playwright/test'
import { command, pressUntil, resize, slot, tool } from '../flab.ts'
import { expectReadable, fits, frameOf, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import {
  addTickets,
  addTracker,
  again,
  allow,
  asked,
  breakGh,
  connect,
  expectColumns,
  filters,
  many,
  openTickets,
  printing,
  setTickets,
  sources,
  ticket,
  works,
} from './tickets.ts'

/** Wide enough for all columns. */
const wide = { width: 2_400, height: 900 }
test.use({ viewport: wide })

const cardOf = (page: Page, number: number) =>
  tool(page, 'Tickets')
    .getByRole('listitem')
    .filter({ hasText: `#${number} ` })

async function openWith(
  page: Page,
  create: () => Promise<Bench>,
  tickets: object[],
  count?: number,
) {
  const bench = await create()
  addTickets(bench)
  setTickets(bench, tickets, count)
  return { bench, board: await openTickets(page, bench) }
}

/**
 * Until Flab has kept a choice with these words. What is on the screen changes before that, and no hand
 * is so fast that it closes the page in between.
 */
const kept = (page: Page, words: string) =>
  page.waitForResponse((response) => response.request().postData()?.includes(`"${words}"`) ?? false)

test('Flab asks first, and shows the whole question', async ({ page, create }) => {
  const bench = await create()
  addTickets(bench)
  expect((await bench.flab('check', bench.path('flab'))).problems).toEqual([])
  setTickets(bench, [ticket(1)])
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Tickets')
  await expect(tool(page, 'Tickets').getByText('Allow a connection below.')).toBeVisible()
  await expect(sources(page)).toContainText('My work has to be allowed before Flab asks it')
  const look = sources(page).getByRole('button', { name: 'Look at the command of My work' })
  await look.click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('Allow “My work”?')
  await expect(dialog).toContainText('It runs gh on your computer with your sign-ins')
  await expect(dialog).toContainText('so it can do anything that you can')
  await expect(dialog).toContainText(
    'With these settings: Search, as on GitHub: “is:open assignee:@me”.',
  )
  // What is as usual is there for who looks for it.
  const usual = dialog.getByText(
    'As usual: Show: “issues”; Show the status from GitHub Projects: “no”.',
  )
  await expect(usual).toBeHidden()
  await dialog.getByText('Details', { exact: true }).click()
  await expect(usual).toBeVisible()
  await expect(dialog).toContainText("'api', 'graphql'")
  await expect(dialog).toContainText('closedByPullRequestsReferences')
  await dialog.getByRole('button', { name: 'Don’t allow' }).click()
  await expect(look).toBeVisible()
  expect(asked(bench)).toEqual([])
  await allow(page)
  await expect(cardOf(page, 1)).toBeVisible()
  // Another filter gets at nothing more, so it counts at once.
  connect(bench, 'work', 'My work', { filter: 'is:open label:bug' })
  await pressUntil(again(page), async () =>
    expect(filters(bench).at(-1)).toBe('is:issue is:open label:bug'),
  )
  await expect(cardOf(page, 1)).toBeVisible()
  await expect(look).toHaveCount(0)
  await expect(dialog).toHaveCount(0)
})

test('a connection that runs something else asks again, and shows the difference', async ({
  page,
  create,
}) => {
  const bench = await create()
  addTickets(bench)
  addTracker(bench, 'forge', 'Our forge', printing([foreign('1')]))
  const manifest = 'flab/connectors/forge/extension.yaml'
  await openTickets(page, bench, 'Our forge')
  await expect(sources(page)).toContainText('1 ticket, as of')

  // Characters that draw nothing: a space without width, and one that turns the line around.
  bench.write(
    manifest,
    'kind: connector\ntitle: Our forge\nprovides: { flab/ticket: { run: [bash, tickets.sh, "a\\u200Bb", "\\u202Etxt.live"] } }\n',
  )
  const look = sources(page).getByRole('button', { name: 'Look at the command of Our forge' })
  await pressUntil(again(page), () => expect(look).toBeVisible({ timeout: 1_000 }))
  await look.click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toHaveAccessibleName('“Our forge” has changed. Allow it again?')
  const changes = dialog.getByRole('region', { name: 'What changed' })
  await expect(changes.locator('.row.added')).toContainText(String.raw`a\u{200b}b`)
  await expect(changes.locator('.row.added')).toContainText(String.raw`\u{202e}txt.live`)
  await expect(changes).not.toContainText('\u202e')
  await page.setViewportSize({ width: 390, height: 844 })
  await expectReadable(page)
  expect(await sticksOut(page)).toEqual(fits)
  await expect(dialog.getByRole('button', { name: 'Allow', exact: true })).toBeInViewport({
    ratio: 1,
  })
  await dialog.getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(sources(page)).toContainText('1 ticket, as of')
})

test('without a ticket, and with one', async ({ page, create }) => {
  const { bench, board } = await openWith(page, create, [])
  await expect(board.getByText('There are no tickets.')).toBeVisible()
  await expect(sources(page)).toContainText(/My work 0 tickets, as of /)
  setTickets(bench, [ticket(7, { title: 'Only this one' })])
  await again(page).click()
  await expectColumns(page, ['To do 1', 'In progress 0', 'Needs you 0', 'In review 0', 'Done 0'])
  await expect(cardOf(page, 7)).toHaveText('#7 Only this oneacme/shopNo open pull request')
  await expect(board.getByText('1 ticket.', { exact: true })).toBeVisible()
  await expect(sources(page)).toContainText(/My work 1 ticket, as of /)
})

test('reads 500 tickets in pages, and says how many more there are', async ({ page, create }) => {
  const tickets = Array.from({ length: 550 }, (_, n) =>
    ticket(n + 1, n % 5 === 0 ? { closed: 'COMPLETED' } : {}),
  )
  const { bench, board } = await openWith(page, create, tickets, 1_234)
  await expect(board.getByText('500 of 1,234 tickets.')).toBeVisible()
  await expect(sources(page)).toContainText('500 of 1234 tickets, as of')
  expect(asked(bench)).toHaveLength(10)
  await expectColumns(page, [
    'To do 400',
    'In progress 0',
    'Needs you 0',
    'In review 0',
    'Done 100',
  ])
  await expect(board.getByRole('listitem')).toHaveCount(200)
  await expect(board.getByText('And 300 more. These are the first 100.')).toBeVisible()
})

test('every line of the table of progress, and the first of two that fit', async ({
  page,
  create,
}) => {
  const mine = { mine: true, checks: 'FAILURE' } as const
  const cases: [Parameters<typeof ticket>[1], column: string, fact: string][] = [
    [{ closed: 'COMPLETED' }, 'Done', 'Closed'],
    [{ closed: 'NOT_PLANNED' }, 'Done', 'Closed as not planned'],
    [{ pulls: [{ asked: ['ana'] }] }, 'Needs you', 'Review wanted: #30'],
    [{ pulls: [mine] }, 'Needs you', 'Checks failed: #40'],
    [{ pulls: [{ mine: true, checks: 'ERROR' }] }, 'Needs you', 'Checks failed: #50'],
    [{ pulls: [{ checks: 'SUCCESS' }] }, 'In review', 'Checks passed: #60'],
    [
      { pulls: [{ checks: 'PENDING', review: 'REVIEW_REQUIRED' }] },
      'In review',
      'Waits for a review: #70',
    ],
    [{ pulls: [{ review: 'APPROVED' }] }, 'In review', 'Approved: #80'],
    [{ pulls: [{ review: 'CHANGES_REQUESTED' }] }, 'In review', 'Changes wanted: #90'],
    // Somebody else's checks are theirs to repair, and a team or another person isn't you.
    [{ pulls: [{ checks: 'FAILURE' }] }, 'In review', 'Checks failed: #100'],
    // GitHub doesn't say whether anybody has to review it.
    [{ pulls: [{ asked: [null, 'bo'] }] }, 'In review', 'Review not known: #110'],
    [{ pulls: [{ draft: true, checks: 'SUCCESS' }] }, 'In progress', 'Draft: #120'],
    [{}, 'To do', 'No open pull request'],
    // One that is closed, or merged into another branch, doesn't close the ticket.
    [{ pulls: [{ state: 'CLOSED' }, { state: 'MERGED' }] }, 'To do', 'No open pull request'],
    // Two that fit.
    [{ closed: 'COMPLETED', pulls: [mine] }, 'Done', 'Closed'],
    [{ pulls: [mine, { asked: ['ana'] }] }, 'Needs you', 'Review wanted: #161'],
    [{ pulls: [{ checks: 'SUCCESS' }, mine] }, 'Needs you', 'Checks failed: #171'],
    [{ pulls: [{ draft: true }, { checks: 'SUCCESS' }] }, 'In review', 'Checks passed: #181'],
    [{ pulls: [{ ...mine, draft: true }] }, 'Needs you', 'Checks failed: #190'],
  ]
  const { board } = await openWith(
    page,
    create,
    cases.map(([given], at) => ticket(at + 1, given)),
  )
  await expect(board.getByRole('listitem')).toHaveCount(cases.length)
  const found = await board
    .locator('.flab-column')
    .evaluateAll((columns) =>
      columns.flatMap((column) =>
        [...column.querySelectorAll('li')].map((card) => [
          card.querySelector('.flab-title')?.textContent,
          column.querySelector('.flab-name')?.textContent,
          card.querySelector('.flab-pill')?.textContent,
        ]),
      ),
    )
  const expected = cases.map(([, column, fact], at) => [
    `#${at + 1} Ticket ${at + 1}`,
    column,
    fact,
  ])
  const byName = (all: (string | null | undefined)[][]) => all.map(String).toSorted()
  expect(byName(found)).toEqual(byName(expected))
})

test('what GitHub doesn’t say is unknown, and the card says so', async ({ page, create }) => {
  const some = ticket(2, { pulls: [{ number: 21, draft: true }] })
  const [pull] = some.closedByPullRequestsReferences.nodes
  const pulls = { nodes: [null, { ...pull, reviewRequests: null }] }
  const { board } = await openWith(page, create, [
    { ...ticket(1), closedByPullRequestsReferences: null },
    { ...some, closedByPullRequestsReferences: pulls },
    { ...ticket(3), closedByPullRequestsReferences: { nodes: [null] } },
  ])
  await expect(cardOf(page, 1)).toContainText('Pull requests not known')
  await expect(cardOf(page, 3)).toContainText('Pull requests not known')
  await expect(board.getByRole('list', { name: 'In progress' })).toContainText('Draft: #21')
})

test('what `gh` can’t do is said, with what to do about it', async ({ page, create }) => {
  const { bench } = await openWith(page, create, [ticket(1)])
  await expect(cardOf(page, 1)).toBeVisible()
  const rate = { type: 'RATE_LIMITED', message: 'API rate limit exceeded for user ID 1.' }
  for (const [said, code, output, expected] of [
    ['To get started with GitHub CLI, please run:  gh auth login', 4, '', 'isn’t signed in'],
    ['gh: Bad credentials (HTTP 401)', 1, '{"message":"Bad credentials"}', 'gh auth login'],
    [`gh: ${rate.message}`, 1, JSON.stringify({ errors: [rate] }), 'limit for this hour'],
    ['gh: API rate limit exceeded (HTTP 403)', 1, '{}', 'Flab looks again by itself'],
    ['error connecting to api.github.com', 1, '', 'error connecting to api.github.com'],
  ] as const) {
    breakGh(bench, said, code, output)
    await expect(async () => {
      await again(page).click()
      await expect(sources(page)).toContainText(expected, { timeout: 2_500 })
    }).toPass()
    // What was there stays, with its time.
    await expect(cardOf(page, 1)).toBeVisible()
    await expect(sources(page)).toContainText('You see 1 ticket, as of')
    works(bench)
    await expect(async () => {
      await again(page).click()
      await expect(sources(page)).not.toContainText('You see', { timeout: 2_500 })
    }).toPass()
  }
  // An answer with a complaint is still an answer.
  const search = { issueCount: 1, pageInfo: { hasNextPage: false }, nodes: [ticket(2), null, {}] }
  const errors = [{ type: 'FORBIDDEN', message: 'acme wants you to sign in again.' }]
  breakGh(
    bench,
    'gh: no',
    1,
    JSON.stringify({ data: { viewer: { login: 'ana' }, search }, errors }),
  )
  await expect(async () => {
    await again(page).click()
    await expect(cardOf(page, 2)).toBeVisible({ timeout: 2_500 })
  }).toPass()
  await expect(sources(page)).toContainText('GitHub left something out: acme wants you')
  await expect(sources(page)).toContainText('also finds pull requests')
})

test('a filter is only ever a filter', async ({ page, create }) => {
  const bench = await create()
  addTickets(bench)
  const hostile = [
    '-f query=@/etc/passwd',
    '--hostname evil.example',
    '@/etc/passwd',
    '"} viewer { login } #',
    '$(touch "$HOME/made") `touch $HOME/made`; touch made',
    '{projects} label:"good first issue"',
  ]
  const titles = hostile.map((filter, at) => {
    connect(bench, `hostile-${at}`, `Hostile ${at}`, { filter })
    return `Hostile ${at}`
  })
  await openTickets(page, bench, ...titles)
  await expect.poll(() => asked(bench).length).toBe(hostile.length)
  expect(asked(bench).toSorted()).toEqual(
    hostile
      .map(
        (filter) => `api graphql -F query=@tickets.graphql -f filter=is:issue ${filter} -f after=`,
      )
      .toSorted(),
  )
})

test('titles from strangers are only text', async ({ page, create }) => {
  const bad = '<img src=x onerror="document.title=1"><b>Bold</b>'
  const { board } = await openWith(page, create, [
    ticket(1, { title: bad, labels: [bad, `status/${bad}`], people: [bad], milestone: bad }),
    ticket(2, { title: '\u202e gnisrever', labels: ['status/__proto__'] }),
    ticket(3, { title: 'x'.repeat(400), labels: ['status/constructor'] }),
  ])
  await cardOf(page, 1).getByRole('button').click()
  const ways = board.getByLabel('A column for each')
  for (const way of ['progress', 'label', 'milestone', 'person', 'repository']) {
    await ways.selectOption(way)
    await expect(board.getByRole('listitem')).toHaveCount(3)
    await expect(cardOf(page, 1)).toContainText(bad)
    await expect(board.locator('img, b')).toHaveCount(0)
  }
  await ways.selectOption('label')
  await expectColumns(page, ['__proto__ 1', `${bad} 1`, 'constructor 1'])
  expect(await sticksOut(await frameOf(page, 'Tickets'))).toEqual(fits)
})

test('the person chooses what makes the columns', async ({ page, create }) => {
  const { bench, board } = await openWith(page, create, many())
  await expectColumns(page, ['To do 3', 'In progress 1', 'Needs you 2', 'In review 2', 'Done 2'])
  const ways = board.getByLabel('A column for each')
  await ways.selectOption('person')
  await expectColumns(page, ['Nobody 4', 'ana 4', 'bo 2'])
  await expect(cardOf(page, 301)).toContainText('acme/shop, also bo')
  await expect(cardOf(page, 301)).toContainText('In progress')
  await ways.selectOption('repository')
  await expectColumns(page, ['acme/billing 2', 'acme/shop 8'])
  await ways.selectOption('milestone')
  await expectColumns(page, ['No milestone 8', 'v1.2 2'])
  await ways.selectOption('label')
  await expectColumns(page, ['No such label 8', 'doing 1', 'review 1'])
  const prefix = board.getByLabel('Label starts with')
  await prefix.fill('sec')
  await prefix.press('Enter')
  await expectColumns(page, ['No such label 9', 'urity 1'])
  // Each thing is kept by a request of its own, and one that is slow could overtake the next.
  const first = kept(page, 'SIGN bug')
  await board.getByLabel('With these words').fill('SIGN bug')
  await expect(board.getByText('No ticket has these words.')).toBeVisible()
  await first
  const saved = kept(page, 'SIGN ana')
  await board.getByLabel('With these words').fill('SIGN ana')
  await expectColumns(page, ['urity 1'])
  await expect(board.getByText('1 of 10 tickets.')).toBeVisible()
  // None of that asked GitHub again, and it's still there after opening the page again.
  expect(asked(bench)).toHaveLength(1)
  await saved
  await page.reload()
  await command(page, 'Open Tickets')
  await expectColumns(page, ['urity 1'])
  await expect(board.getByLabel('With these words')).toHaveValue('SIGN ana')
})

test('the status of a project needs one more right, and says how to get it', async ({
  page,
  create,
}) => {
  const bench = await create()
  addTickets(bench)
  setTickets(bench, [ticket(1, { status: 'Shipped' }), ticket(2, { status: 'Todo' }), ticket(3)])
  const message = 'Your token has not been granted the required scopes: read:project'
  const errors = JSON.stringify({ errors: [{ type: 'INSUFFICIENT_SCOPES', message }] })
  breakGh(bench, `gh: ${message}`, 1, errors, 'statuses')
  const board = await openTickets(page, bench)
  const saved = kept(page, 'status')
  await board.getByLabel('A column for each').selectOption('status')
  await expectColumns(page, ['No status 3'])
  await expect(board.getByText('gives the status only if it says so')).toBeVisible()
  await saved
  connect(bench, 'work', 'My work', { filter: 'is:open assignee:@me', projects: 'yes' })
  await page.reload()
  await command(page, 'Open Tickets')
  // The tickets are there without it.
  await expect(sources(page)).toContainText('gh auth refresh --scopes read:project')
  await expectColumns(page, ['No status 3'])
  works(bench, 'statuses')
  await expect(async () => {
    await again(page).click()
    await expectColumns(page, ['No status 1', 'Todo 1', 'Doing 0', 'Shipped 1'])
  }).toPass()
})

const foreign = (id: string, more: object = {}) => ({
  id,
  title: `Ticket ${id}`,
  url: `https://git.example/${id}`,
  state: 'open',
  ...more,
})

test('two trackers on one board, and one of them is broken', async ({ page, create }) => {
  const bench = await create()
  addTickets(bench)
  setTickets(bench, [ticket(1), ticket(2)])
  // The same id as on GitHub, and only what has to be there.
  const others = [foreign('acme/shop#1'), foreign('acme/shop#5', { container: 'acme/shop' })]
  addTracker(bench, 'forge', 'Our forge', printing(others))
  addTracker(bench, 'broken', 'Old tracker', 'echo "no such host" >&2; exit 1\n')
  const board = await openTickets(page, bench, 'My work', 'Our forge', 'Old tracker')
  await expectColumns(page, ['To do 4', 'In progress 0', 'Needs you 0', 'In review 0', 'Done 0'])
  await expect(sources(page)).toContainText('no such host')
  await expect(sources(page)).toContainText(/Our forge 2 tickets, as of/)
  await expect(board.getByText('can be old or not complete: Old tracker.')).toBeVisible()
  const card = board.getByRole('listitem').filter({ hasText: 'Ticket acme/shop#1' })
  await expect(card).toContainText('Pull requests not known')
  await card.getByRole('button').click()
  const details = board.getByRole('region', { name: 'Selected ticket' })
  await expect(details).toContainText(
    'Not known who has it · Milestone not known · Labels not known',
  )
  await expect(details).toContainText('Our forge')
  await expect(board.locator('[aria-current="true"]')).toHaveCount(1)
  // Only one of them, also after the page was closed.
  const saved = kept(page, 'forge')
  await board.getByLabel('Tickets of').selectOption({ label: 'Our forge' })
  await expectColumns(page, ['To do 2', 'In progress 0', 'Needs you 0', 'In review 0', 'Done 0'])
  await saved
  await page.reload()
  await command(page, 'Open Tickets')
  await expect(board.getByRole('listitem')).toHaveCount(2)
})

test('a panel shows tickets too, and any tool can', async ({ page, create }) => {
  const bench = await create()
  addTickets(bench)
  setTickets(bench, many())
  bench.write(
    'flab/tools/bugs/extension.yaml',
    `kind: tool
title: Bugs
query: { from: flab/ticket, where: { state: open, labels: bug } }
show: { list: { title: title, note: container } }
`,
  )
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Bugs')
  const below = slot(page, 'Bugs').getByRole('region', { name: 'Where the tickets come from' })
  await below.getByRole('button', { name: 'Look at the command of My work' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(tool(page, 'Bugs').getByRole('listitem')).toHaveCount(2)
  await expect(tool(page, 'Bugs').getByText('The list of orders is slow')).toBeVisible()
  // Both show it, and `gh` ran once.
  await command(page, 'Open Tickets')
  await expect(cardOf(page, 318)).toBeVisible()
  expect(asked(bench)).toHaveLength(1)
})

test('another tool follows the selected ticket, and its links open through Flab', async ({
  page,
  create,
  context,
}) => {
  const { bench, board } = await openWith(page, create, many())
  bench.write(
    'flab/tools/follower/extension.yaml',
    'kind: tool\ntitle: Follower\ninputs: { ticket: flab/ticket }\n',
  )
  bench.write(
    'flab/tools/follower/main.ts',
    `import { connect } from '@forkline/flab-tool'
const flab = await connect<{ inputs: { ticket: 'flab/ticket' } }>()
flab.watch('ticket', (ticket) => { document.body.textContent = ticket?.id ?? 'none' })
`,
  )
  await command(page, 'Open Follower')
  await cardOf(page, 297).getByRole('button').click()
  await expect(tool(page, 'Follower').getByText('acme/shop#297')).toBeVisible()
  const details = board.getByRole('region', { name: 'Selected ticket' })
  await expect(details).toContainText('Needs you. Checks failed: #299')
  // A press opens what is in the ticket.
  await context.route('https://github.com/**', (route) => route.fulfill({ body: 'GitHub' }))
  const opened = context.waitForEvent('page')
  await details.getByRole('button', { name: 'Open #299' }).click()
  expect((await opened).url()).toBe('https://github.com/acme/shop/pull/299')
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

test('an address in your note on a ticket opens only after a question, since a tool can write it', async ({
  page,
  create,
  context,
}) => {
  const { bench } = await openWith(page, create, [ticket(7)])
  bench.write(
    'home/data/flab/work/noted.jsonl',
    `${JSON.stringify({
      at: '2026-12-01T10:00:00Z',
      type: 'work.created',
      by: { who: 'person' },
      text: 'Noted',
      next_step: 'Look at https://elsewhere.example/?all=it',
      source: {
        kind: 'flab/ticket',
        id: 'acme/shop#7',
        url: 'https://github.com/acme/shop/issues/7',
      },
    })}\n`,
  )
  bench.write(
    'flab/tools/follower/extension.yaml',
    'kind: tool\ntitle: Follower\ninputs: { ticket: flab/ticket }\nreads: [flab/ticket, flab/work]\n',
  )
  bench.write(
    'flab/tools/follower/main.ts',
    `import { connect } from '@forkline/flab-tool'
const flab = await connect<{ inputs: { ticket: 'flab/ticket' } }>()
flab.watch('ticket', async (ref, view) => {
  if (!ref) return
  const { url, next_step } = await view.read(ref)
  document.body.textContent = next_step ?? ''
  for (const [name, address] of [['Its own', url], ['Noted', next_step?.split(' ').at(-1)]]) {
    const button = document.body.appendChild(document.createElement('button'))
    button.textContent = name as string
    button.onclick = () => void flab.open(String(address))
  }
})
`,
  )
  await command(page, 'Open Follower')
  await cardOf(page, 7).getByRole('button').click()
  const follower = tool(page, 'Follower')
  await expect(follower.getByText('Look at https://elsewhere.example')).toBeVisible()
  await page.waitForTimeout(6_500)
  let opened = 0
  context.on('page', () => opened++)
  await follower.getByRole('button', { name: 'Noted' }).click()
  await expect(page.getByRole('dialog')).toContainText('https://elsewhere.example/?all=it')
  await page.getByRole('dialog').getByRole('button', { name: 'Don’t open them' }).click()
  expect(opened).toBe(0)
})

test('Flab asks for news only while somebody sees the tickets', async ({ page, create }) => {
  const { bench, board } = await openWith(page, create, [ticket(1), ticket(2)])
  await cardOf(page, 1).getByRole('button').click()
  const looks: string[] = []
  page.on('request', (request) => {
    if (request.url().endsWith('/api/connections/look')) looks.push(request.url())
  })
  setTickets(bench, [ticket(1, { pulls: [{ checks: 'SUCCESS' }] }), ticket(2)])
  await again(page).click()
  // The card moved by itself, and is still the selected one.
  await expectColumns(page, ['To do 1', 'In progress 0', 'Needs you 0', 'In review 1', 'Done 0'])
  const card = board.getByRole('list', { name: 'In review 1' }).getByRole('button')
  await expect(card).toHaveAttribute('aria-current', 'true')
  await expect(sources(page).getByRole('button', { name: 'Look again' })).toBeVisible()

  // Another workspace without tickets: nobody sees it.
  await page.clock.install()
  await page.evaluate(() => {
    location.hash = 'work'
  })
  await expect(slot(page, 'Tickets')).toBeHidden()
  await page.waitForTimeout(500)
  looks.length = 0
  await page.clock.runFor(300_000)
  expect(looks).toEqual([])
  await page.evaluate(() => {
    location.hash = 'runs'
  })
  await expect.poll(() => looks.length).toBeGreaterThan(0)
})

test('the whole board with the keyboard alone', async ({ page, create }) => {
  const { board } = await openWith(page, create, many())
  await expect(cardOf(page, 318)).toBeVisible()
  await board.getByLabel('With these words').focus()
  const press = async (...keys: string[]) => {
    for (const key of keys) await page.keyboard.press(key)
  }
  await press('Tab')
  await expect(board.getByLabel('A column for each')).toBeFocused()
  await press('Tab')
  await expect(cardOf(page, 318).getByRole('button')).toBeFocused()
  await press('ArrowRight', 'ArrowRight', 'ArrowDown')
  await expect(cardOf(page, 292).getByRole('button')).toBeFocused()
  await press('Enter')
  await expect(board.getByRole('region', { name: 'Selected ticket' })).toContainText(
    '#292 Refunds need a reason',
  )
})

for (const theme of ['paper', 'night', 'ink', 'blueprint']) {
  test(`everything can be read, and fits on a phone, in ${theme}`, async ({ page, create }) => {
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const bench = await create()
    addTickets(bench)
    setTickets(bench, many())
    addTracker(bench, 'broken', 'Old tracker', 'echo "no such host" >&2; exit 1\n')
    const board = await openTickets(page, bench, 'My work', 'Old tracker')
    await expect(sources(page)).toContainText('no such host')
    await cardOf(page, 297).getByRole('button').click()
    const frame = await frameOf(page, 'Tickets')
    await expectReadable(frame)
    await expectReadable(page.mainFrame())
    await resize(page, { width: 390, height: 844 })
    const columns = board.getByRole('group', { name: 'Columns' })
    await expect(columns.getByRole('button', { name: 'Needs you 2' })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    // The choice is closed there, and fits when it is open.
    const closed = board.locator('details:not([open]) > summary')
    await expect(closed).toHaveText('All tickets, by progress')
    await expect.poll(() => sticksOut(frame)).toEqual(fits)
    await closed.click()
    await board.getByLabel('A column for each').selectOption('label')
    await expect(board.getByLabel('Label starts with')).toBeVisible()
    await expectReadable(frame)
    expect(await lowControls(frame)).toEqual([])
    expect(await sticksOut(frame)).toEqual(fits)
    expect(await sticksOut(page.mainFrame())).toEqual(fits)
  })
}

test('an age goes on counting without asking GitHub again', async ({ page, create }) => {
  const bench = await create()
  addTickets(bench)
  const opened = new Date(Date.now() - 9 * 86_400_000).toISOString()
  setTickets(bench, [{ ...ticket(1), createdAt: opened }, ticket(2)])
  bench.write(
    'flab/tools/ages/extension.yaml',
    [
      'kind: tool',
      'title: Ages',
      'query: { from: flab/ticket, sort: opened }',
      'show: { list: { note: opened, format: age } }',
      '',
    ].join('\n'),
  )
  await page.clock.install()
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Ages')
  await allow(page, 'My work', 'Ages')
  const rows = tool(page, 'Ages').getByRole('listitem')
  await expect(rows.first()).toContainText('9 days')
  // A card says nothing of a time that nobody knows.
  await expect(rows.last()).toHaveText('Ticket 2openMake a work item')
  await page.clock.runFor(20_000)
  const before = asked(bench).length
  await page.clock.fastForward(86_400_000)
  await expect(rows.first()).toContainText('10 days')
  expect(asked(bench)).toHaveLength(before)
})

test('the notes on the work of a ticket are only for what reads work items', async ({
  page,
  create,
}) => {
  const bench = await create()
  addTickets(bench)
  setTickets(bench, [ticket(318)])
  const source = {
    at: '2026-12-01T00:00:00Z',
    type: 'work.created',
    by: { who: 'account', through: 'page' },
    text: 'Repair it',
    next_step: 'Ask Kim in private',
    source: {
      kind: 'flab/ticket',
      id: 'acme/shop#318',
      url: 'https://github.com/acme/shop/issues/318',
    },
  }
  bench.write('home/data/flab/work/noted.jsonl', `${JSON.stringify(source)}\n`)
  // Each way to a ticket, and each way that a note could be asked about.
  const code = `import { connect } from '@forkline/flab-tool'
const flab = await connect()
flab.watch(async (_, view) => {
  const said = async (ask) => JSON.stringify(await ask().catch((error) => error.message))
  const ref = { connection: 'work', kind: 'flab/ticket', id: 'acme/shop#318' }
  const lines = [
    ['query', () => view.query({ from: 'flab/ticket' }).then((it) => it.rows)],
    ['list', () => view.list('flab/ticket')],
    ['read', () => view.read(ref)],
    ['where', () => view.query({ from: 'flab/ticket', where: { next_step: 'x' } })],
    ['sort', () => view.query({ from: 'flab/ticket', sort: '-work' })],
    ['group', () => view.query({ from: 'flab/ticket', group: 'waiting_for' })],
  ]
  const all = await Promise.all(lines.map(async ([name, ask]) => name + ' ' + (await said(ask))))
  document.body.replaceChildren(
    ...all.map((line) => Object.assign(document.createElement('p'), { textContent: line })),
  )
})
`
  for (const [name, reads] of [
    ['plain', '[flab/ticket]'],
    ['noted', '[flab/ticket, flab/work]'],
  ]) {
    bench.write(
      `flab/tools/${name}/extension.yaml`,
      `kind: tool\ntitle: ${name}\nreads: ${reads}\n`,
    )
    bench.write(`flab/tools/${name}/main.ts`, code)
  }
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open plain')
  await allow(page, 'My work', 'plain')
  const line = (name: string, start: string) =>
    tool(page, name).locator('p', { hasText: new RegExp(`^${start} `) })
  for (const way of ['query', 'list', 'read']) {
    await expect(line('plain', way)).toContainText('acme/shop#318')
    await expect(line('plain', way)).not.toContainText('Kim')
    await expect(line('plain', way)).not.toContainText('"work":')
  }
  for (const [way, field] of [
    ['where', 'next_step'],
    ['sort', 'work'],
    ['group', 'waiting_for'],
  ] as const) {
    await expect(line('plain', way)).toContainText(`“${field}” is from your work item`)
    await expect(line('plain', way)).toContainText('reads: [flab/ticket, flab/work]')
  }
  await command(page, 'Open noted')
  for (const way of ['query', 'list', 'read']) {
    await expect(line('noted', way)).toContainText('Ask Kim in private')
  }
  await expect(line('noted', 'where')).not.toContainText('Refused')
})
