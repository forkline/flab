/** A morning for the test of "Since you looked": every kind of thing that can have come out. */
import { expect, type Page } from '@playwright/test'
import type { Bench } from './bench.ts'
import { ago, asking, connect, type Forkline, run } from './there.ts'
import { addTickets, setTickets, connect as toTracker } from './tickets.ts'
import { writeItem } from './today.ts'

/** A pull request as `pulls.graphql` gets it. */
export const pull = (
  number: number,
  title: string,
  given: { state?: 'OPEN' | 'MERGED'; branch?: string; checks?: string; mine?: boolean } = {},
) => {
  const state = given.state ?? 'OPEN'
  return {
    number,
    title,
    url: `https://github.com/acme/shop/pull/${number}`,
    pullState: state,
    updatedAt: ago(30),
    closedAt: state === 'MERGED' ? ago(30) : null,
    createdAt: ago(90),
    body: '',
    isDraft: false,
    reviewDecision: null,
    viewerDidAuthor: given.mine ?? false,
    headRefName: given.branch ?? `topic-${number}`,
    isCrossRepository: false,
    headRepository: { nameWithOwner: 'acme/shop' },
    author: { login: given.mine ? 'ana' : 'kim', __typename: 'User' },
    authorAssociation: 'MEMBER',
    comments: { totalCount: 0, nodes: [] },
    reviews: { totalCount: 0, nodes: [] },
    repository: { nameWithOwner: 'acme/shop' },
    labels: { nodes: [] },
    assignees: { nodes: [] },
    milestone: null,
    closingIssuesReferences: { nodes: [] },
    reviewRequests: { nodes: [] },
    commits: {
      nodes: [
        {
          commit: {
            oid: String(number).repeat(40).slice(0, 40),
            message: title,
            statusCheckRollup: given.checks ? { state: given.checks } : null,
          },
        },
      ],
    },
  }
}

/**
 * A run that succeeded, a conversation that answered, pull requests, and agents on Forkline, and
 * Flab serves them.
 */
export async function morning(bench: Bench, fake: Forkline) {
  addTickets(bench)
  toTracker(bench, 'work', 'My pulls', { give: 'pull requests', filter: 'author:@me' })
  setTickets(bench, [
    pull(8, 'Round each line', { state: 'MERGED', branch: 'claude/round', checks: 'SUCCESS' }),
    pull(9, 'Print receipts', { mine: true, checks: 'FAILURE' }),
  ])
  asking(fake)
  fake.runs.push(
    run('r2', 'finished', {
      title: 'Move to the new mailer',
      ended_at: ago(20),
      final_report: { text: 'The mailer is moved' },
    }),
    run('r3', 'finished', { title: 'Look for dead links', ended_at: ago(25) }),
  )
  connect(bench, fake)
  writeItem(bench, 'cent', 'Round to the nearest cent', Date.now() - 86_400_000, {
    product: 'shop',
  })
  const { ref } = await bench.flab('run', '--work', 'cent')
  await bench.waitFor(ref.id, 'waiting')
  await bench.flab('answer', ref.id, 'accept')
  await bench.waitFor(ref.id, 'succeeded')
  await bench.talk('Why is the total off?')
  await expect
    .poll(async () => (await bench.flab('conversations')).conversations[0].state)
    .toBe('ready')
  await bench.serve(undefined, [])
}

/** The person says that Flab may ask GitHub, in the panel that shows what needs them. */
export async function addSince(page: Page) {
  const look = page.getByRole('button', { name: 'Look at the command of My pulls' }).first()
  await look.click()
  await page.getByRole('dialog').getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
}
