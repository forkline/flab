// The issues or pull requests that a filter of GitHub finds, 50 at a time and up to 500 of each. It
// asks through `gh`, so your sign-in stays there.

import {
  type Change,
  connector,
  count,
  note,
  Problem,
  sessionIn,
  type Ticket,
  unknown,
} from '@forkline/flab-connector'
import type { Answer, Issue, List, Pull, PullTicket, Search, Written } from './github.ts'

interface Settings {
  filter: string
  projects: string
  team: string
  /** `issues` if it isn't there, `pull requests` or `both`. */
  give?: string
}

export default connector<Settings>(async function* ({ settings, run }) {
  const team = names(settings.team)
  const give = settings.give ?? 'issues'

  /** GitHub can answer and complain at once, such as about one organization of many. */
  const ask = async (question: string, type: 'issue' | 'pr', after: string) => {
    const said = await run('gh', [
      // Each value is one argument, so a filter stays a filter.
      ...['api', 'graphql', '-F', `query=@${question}`],
      ...['-f', `filter=is:${type} ${settings.filter}`, '-f', `after=${after}`],
    ])
    const answer = parse(said.output)
    return { ...said, answer, search: answer?.data?.search }
  }

  let total = 0
  let projects = settings.projects === 'yes'
  if (give !== 'pull requests') {
    let after = ''
    for (let page = 0; page < 10; page++) {
      let withStatus: Search | null | undefined
      if (projects) {
        withStatus = (await ask('statuses.graphql', 'issue', after)).search
        if (!withStatus) {
          // The tickets are worth more than their status.
          yield note(
            'GitHub didn’t give the status in its Projects. Run “gh auth refresh --scopes read:project” in a terminal, and then look again.',
          )
          projects = false
        }
      }
      const { code, errors, answer, search } = await ask('tickets.graphql', 'issue', after)
      if (!search) throw explain(code, errors, answer)
      const me = answer?.data?.viewer?.login
      const statuses = new Map(
        withStatus?.nodes.map((it) => [it?.url, it ? statusOf(it) : unknown]),
      )
      for (const issue of search.nodes) {
        if (issue?.url) {
          const more = statuses.get(issue.url)
          yield {
            ticket: { ...ticket(issue, issue.url, me, more), ...factsOf(issue, me, team) },
          }
        }
      }
      if (page === 0) total += search.issueCount
      if (search.nodes.some((it) => it && !it.url)) {
        yield note('This filter also finds pull requests, and they aren’t shown.')
      }
      yield* complaints(answer)
      if (!search.pageInfo.hasNextPage) break
      after = search.pageInfo.endCursor
    }
  }
  if (give !== 'issues') {
    let after = ''
    for (let page = 0; page < 10; page++) {
      const { code, errors, answer } = await ask('pulls.graphql', 'pr', after)
      const search = answer?.data?.search as unknown as Search<PullTicket> | null | undefined
      if (!search) throw explain(code, errors, answer)
      const me = answer?.data?.viewer?.login
      for (const pull of search.nodes) {
        if (pull?.url) yield { ticket: pullTicket(pull, me, team) }
      }
      if (page === 0) total += search.issueCount
      yield* complaints(answer)
      if (!search.pageInfo.hasNextPage) break
      after = search.pageInfo.endCursor
    }
  }
  yield count(total)
})

function* complaints(answer: Answer | undefined) {
  const complaint = answer?.errors?.[0]?.message
  if (complaint) yield note(`GitHub left something out: ${complaint}`)
}

/** A pull request as a ticket. It is its own only change. */
function pullTicket(pull: PullTicket, me: string | undefined, team: Set<string>): Ticket {
  const { nodes: closing } = pull.closingIssuesReferences ?? {}
  // If there is only one that you may not see, nobody knows which they are.
  const hidden = !closing || (!seen(pull.closingIssuesReferences).length && closing.length)
  const [newest] = seen(pull.commits)
  return {
    id: nameOf(pull),
    title: pull.title,
    url: pull.url,
    state: pull.pullState === 'OPEN' ? 'open' : 'closed',
    reason: PULL_REASONS[pull.pullState] ?? unknown,
    container: pull.repository.nameWithOwner,
    people: seen(pull.assignees).map((it) => it.login),
    labels: seen(pull.labels).map((it) => it.name),
    milestone: pull.milestone?.title ?? null,
    changed: pull.updatedAt,
    // Also when it was merged. A comment later changes `updatedAt`, and not this.
    ...(pull.closedAt && { more: { github: { closed: pull.closedAt } } }),
    text: textOf(pull),
    changes: [change({ ...pull, state: pull.pullState }, me)],
    closes: hidden ? unknown : seen(pull.closingIssuesReferences).map(nameOf),
    branch: pull.headRefName,
    // Nothing for a fork that was deleted.
    branch_repository: pull.headRepository?.nameWithOwner ?? unknown,
    fork: pull.isCrossRepository,
    commit: newest?.commit.oid ?? unknown,
    // What the text says counts before what the newest commit says.
    session: sessionIn(pull.body, newest?.commit.message) ?? unknown,
    ...pullFacts(pull, me, team),
  }
}

/** Reviews are words too. */
function pullFacts(pull: PullTicket, me: string | undefined, team: Set<string>) {
  let all = true
  // From when on nothing is missing: before it, one list may have less than another.
  let since = ''
  const words: Said[] = []
  for (const list of [pull.comments, pull.reviews]) {
    const nodes = list?.nodes
    // What isn't submitted yet has no time, and nobody has read it.
    const its = (nodes ?? [])
      .filter((it) => !it || !('state' in it) || it.state !== 'PENDING')
      .map((it) => (it ? said(it, me, team) : {}))
    words.push(...its)
    if (nodes !== undefined && (list?.totalCount ?? Infinity) <= nodes.length) continue
    all = false
    const first = its[0]?.at
    if (!first) since = '9999'
    else if (first > since) since = first
  }
  words.sort((a, b) => (a.at ?? '').localeCompare(b.at ?? ''))
  const found = told(
    said(pull, me, team),
    words.filter((it) => all || (it.at ?? '') >= since),
    all,
  )
  return {
    ...found,
    type: 'change' as const,
    answered: words.some(isOurs) ? ('yes' as const) : found.answered,
  }
}

function parse(text: string): Answer | undefined {
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}

const seen = <T>(list?: List<T> | null) => (list?.nodes ?? []).filter((it) => it !== null)
const nameOf = (it: { number: number; repository: { nameWithOwner: string } }) =>
  `${it.repository.nameWithOwner}#${it.number}`
const textOf = ({ body }: { body: string | null }) => [...(body ?? '')].slice(0, 10_001).join('')

/** The status in the first project that has one. */
function statusOf(issue: Issue) {
  const field = seen(issue.projectItems).find((it) => it.fieldValueByName?.name)?.fieldValueByName
  if (!field?.name) return unknown
  const statuses = field.field?.options?.map((it) => it.name) ?? []
  return { github: { status: field.name, statuses } }
}

/** Something that was written: by whom as you see it, by which name, and when. */
interface Said {
  who?: 'you' | 'team' | 'outside' | 'bot'
  by?: string
  at?: string
}

const isOurs = (it: Said) => it.who === 'you' || it.who === 'team'

/**
 * What the words tell. `comments` are the last ones, the oldest first, and `all` says that there are
 * no others.
 */
function told(opening: Said, comments: Said[], all: boolean) {
  const last = comments.findLast((it) => it.who !== 'bot')
  const wrote = last?.who && last.who !== 'bot' ? last : undefined
  // Who is unknown may be of the team, so it ends the search too.
  let since: string | undefined
  for (const it of (all ? [opening, ...comments] : comments).toReversed()) {
    if (it !== opening && it.who === 'bot') continue
    if (!it.who || isOurs(it)) break
    since = it.at
  }
  const isNobody = all && comments.every((it) => it.who === 'outside' || it.who === 'bot')
  return {
    type: 'issue' as const,
    author: opening.by ?? unknown,
    opened: opening.at ?? unknown,
    from: opening.who ?? unknown,
    last_from: (wrote?.who as 'you' | 'team' | 'outside' | undefined) ?? unknown,
    last_by: wrote?.by ?? unknown,
    last_at: wrote?.at ?? unknown,
    answered: comments.some(isOurs) ? ('yes' as const) : isNobody ? ('no' as const) : unknown,
    unanswered_since: since ?? unknown,
  }
}

/** The names in the setting, as they are compared. */
const names = (list: string) =>
  new Set(
    list
      .split(',')
      .map((it) => it.trim().replace(/^@/, '').toLowerCase())
      .filter(Boolean),
  )

/** What GitHub calls those who belong to a repository. */
const TEAM = ['OWNER', 'MEMBER', 'COLLABORATOR']

function said(
  it: Written & { submittedAt?: string },
  me: string | undefined,
  team: Set<string>,
): Said {
  const by = it.author?.login
  const isTeam = TEAM.includes(it.authorAssociation ?? '') || team.has(by?.toLowerCase() ?? '')
  const who =
    by && by === me
      ? 'you'
      : it.author?.__typename === 'Bot'
        ? 'bot'
        : isTeam
          ? 'team'
          : by
            ? 'outside'
            : undefined
  return { who, by, at: it.createdAt ?? it.submittedAt }
}

function factsOf(issue: Issue, me: string | undefined, team: Set<string>) {
  const nodes = issue.comments?.nodes
  // One that you may not see is there, and nobody knows whose it is.
  const comments = (nodes ?? []).map((it) => (it ? said(it, me, team) : {}))
  const all = nodes !== undefined && (issue.comments?.totalCount ?? Infinity) <= nodes.length
  return told(said(issue, me, team), comments, all)
}

const REASONS: Record<string, 'done' | 'not_planned'> = {
  COMPLETED: 'done',
  NOT_PLANNED: 'not_planned',
}

function ticket(
  issue: Issue,
  url: string,
  me: string | undefined,
  more: Ticket['more'] = unknown,
): Ticket {
  const pulls = issue.closedByPullRequestsReferences
  // If there is only one that you may not see, nobody knows how it is.
  const hidden = !pulls || (!seen(pulls).length && pulls.nodes?.length)
  return {
    id: nameOf(issue),
    title: issue.title,
    url,
    state: issue.state === 'OPEN' ? 'open' : 'closed',
    reason: REASONS[issue.stateReason ?? ''] ?? unknown,
    container: issue.repository.nameWithOwner,
    people: seen(issue.assignees).map((it) => it.login),
    labels: seen(issue.labels).map((it) => it.name),
    changed: issue.updatedAt,
    text: textOf(issue),
    changes: hidden ? unknown : seen(pulls).map((it) => change(it, me)),
    more,
    milestone: issue.milestone?.title ?? null,
  }
}

function change(pull: Pull, me: string | undefined): Change {
  // A team can be asked too, and GitHub doesn't say here whether you are in it.
  const asked = seen(pull.reviewRequests).map((it) => it.requestedReviewer?.login)
  const [last] = seen(pull.commits)
  const rollup = last?.commit.statusCheckRollup
  return {
    id: nameOf(pull),
    url: pull.url,
    state: pull.state.toLowerCase() as Change['state'],
    draft: pull.isDraft,
    review: REVIEWS[pull.reviewDecision ?? ''] ?? unknown,
    checks: !last ? unknown : !rollup ? 'none' : (CHECKS[rollup.state] ?? unknown),
    mine: pull.viewerDidAuthor,
    asks_me: me && asked.includes(me) ? true : asked.includes(undefined) ? unknown : false,
  }
}

const PULL_REASONS: Record<string, 'done' | 'not_planned'> = {
  MERGED: 'done',
  CLOSED: 'not_planned',
}

const REVIEWS: Record<string, 'waiting' | 'approved' | 'changes_wanted'> = {
  APPROVED: 'approved',
  CHANGES_REQUESTED: 'changes_wanted',
  REVIEW_REQUIRED: 'waiting',
}
const CHECKS: Record<string, 'running' | 'passed' | 'failed'> = {
  SUCCESS: 'passed',
  FAILURE: 'failed',
  ERROR: 'failed',
  PENDING: 'running',
  EXPECTED: 'running',
}

function explain(code: number | null, errors: string, answer?: Answer) {
  if (code === 4 || /HTTP 401|bad credentials/i.test(errors)) {
    return new Problem(
      '“gh” isn’t signed in to GitHub.',
      'Run “gh auth login” in a terminal, and then look again.',
    )
  }
  if (answer?.errors?.[0]?.type === 'RATE_LIMITED' || /rate limit/i.test(errors)) {
    return new Problem(
      'GitHub’s limit for this hour is reached.',
      'It ends within the hour, and Flab looks again by itself.',
    )
  }
  return new Problem(
    'GitHub didn’t give the tickets.',
    errors.split('\n')[0] || '“gh” printed something else.',
  )
}
