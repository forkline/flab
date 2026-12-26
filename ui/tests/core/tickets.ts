/**
 * Tickets for the tests and the screenshots. They come from Flab's own connector for GitHub, with a
 * `gh` that answers from files. No test uses a real one or reaches GitHub.
 */
import { existsSync, readdirSync, readFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { expect, type Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import type { Bench } from './bench.ts'

const example = join(import.meta.dirname, '../../../examples/tools/tickets')
const perPage = 50

interface Pull {
  number?: number
  state?: 'OPEN' | 'CLOSED' | 'MERGED'
  draft?: boolean
  mine?: boolean
  /** Who should review it. `null` is a team. */
  asked?: (string | null)[]
  review?: 'APPROVED' | 'CHANGES_REQUESTED' | 'REVIEW_REQUIRED'
  checks?: 'SUCCESS' | 'FAILURE' | 'ERROR' | 'PENDING'
}
interface Given {
  title?: string
  /** What somebody wrote in it. */
  body?: string
  closed?: 'COMPLETED' | 'NOT_PLANNED'
  repository?: string
  labels?: string[]
  people?: string[]
  milestone?: string
  pulls?: Pull[]
  /** The status in a project. */
  status?: string
}

/** A ticket as GitHub answers it. */
export const ticket = (number: number, given: Given = {}) => {
  const repository = given.repository ?? 'acme/shop'
  return {
    number,
    title: given.title ?? `Ticket ${number}`,
    body: given.body ?? 'It is one cent off.',
    url: `https://github.com/${repository}/issues/${number}`,
    state: given.closed ? 'CLOSED' : 'OPEN',
    stateReason: given.closed ?? null,
    updatedAt: '2026-12-23T09:12:00Z',
    repository: { nameWithOwner: repository },
    labels: { nodes: (given.labels ?? []).map((name) => ({ name })) },
    assignees: { nodes: (given.people ?? []).map((login) => ({ login })) },
    milestone: given.milestone ? { title: given.milestone } : null,
    closedByPullRequestsReferences: {
      nodes: (given.pulls ?? []).map((pull, at) => ({
        number: pull.number ?? number * 10 + at,
        url: `https://github.com/${repository}/pull/${pull.number ?? number * 10 + at}`,
        repository: { nameWithOwner: repository },
        state: pull.state ?? 'OPEN',
        isDraft: pull.draft ?? false,
        reviewDecision: pull.review ?? null,
        viewerDidAuthor: pull.mine ?? false,
        reviewRequests: {
          nodes: (pull.asked ?? []).map((login) => ({ requestedReviewer: login && { login } })),
        },
        commits: {
          nodes: [{ commit: { statusCheckRollup: pull.checks ? { state: pull.checks } : null } }],
        },
      })),
    },
    projectItems: {
      nodes: given.status
        ? [
            {
              fieldValueByName: {
                name: given.status,
                field: { options: ['Todo', 'Doing', 'Shipped'].map((name) => ({ name })) },
              },
            },
          ]
        : [],
    },
  }
}

/** Puts the example and a connection to GitHub into the Flab repository, with a `gh` that isn't real. */
export function addTickets(bench: Bench) {
  for (const file of readdirSync(example)) {
    bench.write(`flab/tools/tickets/${file}`, readFileSync(join(example, file), 'utf8'))
  }
  // It writes down each word that it gets, and says what the file for this page says.
  bench.program(
    'gh',
    `printf '%s\\n' "$*" >> "$HOME/asked"
for word in "$@"; do
  case "$word" in
    query=@*) test -s "\${word#query=@}" || { echo "no query" >&2; exit 1; }; query="\${word#query=@}" ;;
    after=*) after="\${word#after=}" ;;
    filter=*) printf '%s\\n' "\${word#filter=}" >> "$HOME/filters" ;;
  esac
done
if test -e "$HOME/gh/$query.error"; then
  cat "$HOME/gh/$query.output" 2> /dev/null
  cat "$HOME/gh/$query.error" >&2
  exit "$(cat "$HOME/gh/$query.code")"
fi
cat "$HOME/gh/page-\${after:-0}.json"
`,
  )
  connect(bench, 'work', 'My work', { filter: 'is:open assignee:@me' })
  setTickets(bench, [])
}

/** Writes the file of a connection to GitHub, as a person would. */
export const connect = (
  bench: Bench,
  name: string,
  title: string,
  settings: Record<string, string>,
  uses = 'github',
) => bench.write(`flab/connections/${name}.yaml`, JSON.stringify({ uses, title, settings }))

/** Another tracker: a script that prints what is in a file, and a connection to it. */
export function addTracker(bench: Bench, name: string, title: string, script: string) {
  bench.write(
    `flab/connectors/${name}/extension.yaml`,
    `kind: connector\ntitle: ${title}\nprovides: { flab/ticket: { run: [bash, tickets.sh] } }\n`,
  )
  bench.write(`flab/connectors/${name}/tickets.sh`, script)
  connect(bench, name, title, {}, name)
}

/** Prints these tickets, which have the fields of Flab. */
export const printing = (tickets: object[]) =>
  `cat << 'END'\n${tickets.map((ticket) => JSON.stringify({ ticket })).join('\n')}\nEND\n`

/** What `gh` finds from now on. `count` is how many there are if it's more than these. */
export function setTickets(bench: Bench, tickets: object[], count = tickets.length) {
  for (let at = 0; at === 0 || at < tickets.length; at += perPage) {
    const next = at + perPage
    const search = {
      issueCount: count,
      pageInfo: { hasNextPage: next < tickets.length, endCursor: String(next) },
      nodes: tickets.slice(at, next),
    }
    bench.write(
      `home/gh/page-${at}.json`,
      JSON.stringify({ data: { viewer: { login: 'ana' }, search } }),
    )
  }
}

/** Makes a query go wrong, as `gh` does, until `works`. */
export function breakGh(bench: Bench, said: string, code = 1, output = '', query = 'tickets') {
  bench.write(`home/gh/${query}.graphql.code`, String(code))
  bench.write(`home/gh/${query}.graphql.output`, output)
  bench.write(`home/gh/${query}.graphql.error`, `${said}\n`)
}
export function works(bench: Bench, query = 'tickets') {
  rmSync(bench.path(`home/gh/${query}.graphql.error`))
}

const linesOf = (bench: Bench, name: string) => {
  const file = bench.path(`home/${name}`)
  return existsSync(file) ? readFileSync(file, 'utf8').trimEnd().split('\n') : []
}
/** Every start of `gh`, with all its words. */
export const asked = (bench: Bench) => linesOf(bench, 'asked')
/** The filters that GitHub would have got. */
export const filters = (bench: Bench) => linesOf(bench, 'filters')

/** Where Flab says below the board where the tickets come from. */
export const sources = (page: Page, tool = 'Tickets') =>
  slot(page, tool).getByRole('region', { name: 'Where the tickets come from' })
export const again = (page: Page) => sources(page).getByRole('button', { name: 'Look again' })

export async function allow(page: Page, title = 'My work', tool = 'Tickets') {
  await sources(page, tool)
    .getByRole('button', { name: `Look at the command of ${title}` })
    .click()
  await page.getByRole('dialog').getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
}

export async function openTickets(page: Page, bench: Bench, ...titles: string[]) {
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Tickets')
  for (const title of titles.length ? titles : ['My work']) await allow(page, title)
  return tool(page, 'Tickets')
}

/** A bit of everything, for looking at it. */
export const many = () => [
  ticket(318, { title: 'The list of orders is slow', people: ['ana'], labels: ['bug'] }),
  ticket(311, { title: 'Export invoices as CSV', repository: 'acme/billing', milestone: 'v1.2' }),
  ticket(309, { title: 'Say which address a parcel goes to', people: ['bo'] }),
  ticket(301, {
    title: 'Receipts are off by a cent',
    people: ['ana', 'bo'],
    labels: ['bug', 'status/doing'],
    pulls: [{ number: 305, draft: true, mine: true, checks: 'PENDING' }],
  }),
  ticket(297, {
    title: 'The old way to sign in still works',
    people: ['ana'],
    labels: ['security', 'status/review'],
    pulls: [{ number: 299, mine: true, checks: 'FAILURE' }],
  }),
  ticket(292, {
    title: 'Refunds need a reason',
    repository: 'acme/billing',
    pulls: [{ number: 294, asked: ['ana'], checks: 'SUCCESS' }],
  }),
  ticket(288, {
    title: 'New icons for the shop',
    people: ['bo'],
    milestone: 'v1.2',
    pulls: [{ number: 290, checks: 'SUCCESS' }],
  }),
  ticket(281, { title: 'Update the terms', pulls: [{ number: 283, review: 'APPROVED' }] }),
  ticket(280, { title: 'Round to the nearest cent', closed: 'COMPLETED', people: ['ana'] }),
  ticket(274, { title: 'A dark theme for receipts', closed: 'NOT_PLANNED' }),
]

export async function expectColumns(page: Page, names: string[]) {
  await expect(tool(page, 'Tickets').locator('h3')).toHaveText(names)
}
