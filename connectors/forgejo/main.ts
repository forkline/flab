// The issues or pull requests of a repository or an owner on a Forgejo server: 50 at a time and up
// to 500 of each. The first 100 issues say their pull requests, and the first 100 pull requests
// their branch, reviews and checks.

import {
  type Change,
  connector,
  count,
  each,
  isKnown,
  note,
  Problem,
  unknown, sessionIn } from '@forkline/flab-connector'
import type { Comment, Full, Issue, Link, Named, Pull, Review, Status, User } from './forgejo.ts'

const MOST = 500
const MOST_WITH_CHANGES = 100
const NAME = '[A-Za-z0-9_-][A-Za-z0-9._-]*'
const REPOSITORY = new RegExp(`^${NAME}/${NAME}$`)

interface Settings {
  server: string
  from: string
  state: string
  labels: string
  person: string
  team: string
  /** `issues` if it isn't there, `pull requests` or `both`. */
  give?: string
}

export default connector<Settings>(async function* ({ settings, signedIn, fetch }) {
  const { from, state, labels, person } = settings
  const give = settings.give ?? 'issues'
  const team = names(settings.team)
  const api = `${settings.server.replace(/\/$/, '')}/api/v1`
  // The names go into addresses, so they have to be exactly what they look like.
  if (!new RegExp(`^${NAME}(/${NAME})?$`).test(from)) {
    throw new Problem(
      'The repository or owner can’t be used.',
      'Write it like “acme/shop” or “acme” in the connection.',
    )
  }
  // A redirect is a mistake in the connection, so none is followed.
  const get = (path: string) => fetch(`${api}${path}`, { redirect: 'manual' })
  /** An answer to what the rest hangs on. */
  const first = (path: string) =>
    get(path).catch((error) => {
      throw new Problem('The server didn’t answer.', error.message)
    })
  /** One that has to be there. */
  const need = async (path: string) => {
    const answer = await first(path)
    if (answer.status !== 200) throw explain(answer.status, from)
    return answer
  }
  /** One that may be missing, and then something is not known. */
  const look = async <T>(path: string): Promise<T | typeof unknown> => {
    const answer = await get(path)
    return answer.status === 200 ? answer.json() : unknown
  }

  let me: string | undefined
  if (signedIn) {
    const answer = await first('/user')
    // The right to read the user is one of its own. Without it, only this is missing.
    if (answer.status === 403) {
      yield note(
        'The token can’t say who you are, so nothing says which pull requests are yours. It needs the right to read the user.',
      )
    } else if (answer.status === 200) me = (await answer.json()).login
    else throw explain(answer.status, from)
  }

  const oneRepository = from.includes('/')
  const question = new URLSearchParams({ state, type: 'issues', limit: '50' })
  if (labels) question.set('labels', labels)
  if (!oneRepository) question.set('owner', from)
  if (person) {
    if (!oneRepository) {
      throw new Problem(
        'Forgejo finds the tickets of a person only in one repository.',
        'Write a repository in the connection, such as “acme/shop”, or leave out the person.',
      )
    }
    question.set('assigned_by', person)
  }
  const list = oneRepository ? `/repos/${from}/issues` : '/repos/issues/search'

  /** Those of one type, up to 500, and how many there are. */
  const listed = async (type: 'issues' | 'pulls') => {
    question.set('type', type)
    const all: Issue[] = []
    let total: number | undefined
    for (let page = 1; page <= 25; page++) {
      const answer = await need(`${list}?${question}&page=${page}`)
      const issues: Issue[] | null = await answer.json().catch(() => ({}))
      if (issues && !Array.isArray(issues)) throw explain(200, from)
      all.push(...(issues ?? []))
      const said = answer.headers.get('x-total-count')
      total = /^\d+$/.test(said ?? '') ? Number(said) : undefined
      if (!issues?.length || all.length >= Math.min(MOST, total ?? MOST)) break
    }
    return { all, total }
  }
  const none = { all: [] as Issue[], total: 0 }
  const issuesListed = give === 'pull requests' ? none : await listed('issues')
  const pullsListed = give === 'issues' ? none : await listed('pulls')
  const all = issuesListed.all
  const total =
    issuesListed.total === undefined || pullsListed.total === undefined
      ? undefined
      : issuesListed.total + pullsListed.total

  // The names come from the server, so only what can be a name goes into an address.
  const at = (it: Named) => `/repos/${it.repository.full_name}`
  const asked = all.slice(0, MOST_WITH_CHANGES).filter(isNamed)
  const histories = await each(asked, (issue) =>
    look<Link[] | null>(`${at(issue)}/issues/${issue.number}/timeline?limit=50`),
  )
  const historyOf = new Map(asked.map((issue, n) => [issue.id, histories[n]]))
  if (all.length > MOST_WITH_CHANGES) {
    yield note(
      `Only the first ${MOST_WITH_CHANGES} tickets say their pull requests, because each one is a request of its own.`,
    )
  }

  // The pull requests that close one of them and are still open.
  const found = histories.flatMap((history) => (isKnown(history) ? closing(history ?? []) : []))
  // And those that are tickets themselves.
  const own = pullsListed.all.slice(0, MOST_WITH_CHANGES).filter(isNamed)
  const ownOpen = own.filter((pull) => pull.state === 'open')
  const both = [...found, ...(ownOpen as unknown as Pull[])]
  const open = [...new Map(both.map((pull) => [pull.id, pull])).values()]
    .filter((pull) => pull.state === 'open' && isNamed(pull))
    .sort(byId)
    .slice(0, 100)
  if (pullsListed.all.length > MOST_WITH_CHANGES) {
    yield note(
      `Only the first ${MOST_WITH_CHANGES} pull requests say their branch, reviews and checks, because each one is a request of its own.`,
    )
  }

  // Where the changes of each one are. In one repository, a page of them says it for 50 at once.
  const heads = new Map<string, Full>()
  if (oneRepository && own.length) {
    const missing = new Set(own.map((pull) => pull.number))
    for (let page = 1; page <= 10 && missing.size; page++) {
      const some = await look<Full[] | null>(
        `/repos/${from}/pulls?state=${state}&limit=50&page=${page}`,
      )
      if (!isKnown(some) || !some?.length) break
      for (const full of some) {
        missing.delete(full.number)
        heads.set(`${from}#${full.number}`.toLowerCase(), full)
      }
    }
  } else {
    const fulls = await each(own, (pull) => look<Full>(`${at(pull)}/pulls/${pull.number}`))
    own.forEach((pull, n) => {
      const full = fulls[n]
      if (isKnown(full)) heads.set(nameOf(pull).toLowerCase(), full as Full)
    })
  }
  // Only what is open waits for a word.
  const talked = ownOpen.filter((pull) => pull.comments)
  const comments = await each(talked, (pull) =>
    look<Comment[]>(`${at(pull)}/issues/${pull.number}/comments`),
  )
  const commentsOf = new Map(talked.map((pull, n) => [pull.id, comments[n]]))
  const reviews = await each(open, (pull) =>
    look<Review[]>(`${at(pull)}/pulls/${pull.number}/reviews?limit=50`),
  )
  const statuses = await each(open, (pull) =>
    look<Status>(`${at(pull)}/commits/refs%2Fpull%2F${pull.number}%2Fhead/status`),
  )
  const facts = new Map(open.map((pull, n) => [pull.id, [reviews[n], statuses[n]] as const]))

  // Which tickets each pull request closes, as far as the histories of the issues say.
  const closedBy = new Map<number, string[]>()
  asked.forEach((issue, n) => {
    const history = histories[n]
    if (!history || !isKnown(history)) return
    for (const pull of closing(history)) {
      closedBy.set(pull.id, [...(closedBy.get(pull.id) ?? []), nameOf(issue)])
    }
  })
  const change = (pull: Pull): Change => {
    // Those that are closed weren't asked about.
    const [its = unknown, status = unknown] = facts.get(pull.id) ?? []
    return {
      id: nameOf(pull),
      url: pull.html_url,
      state: pull.pull_request.merged ? 'merged' : pull.state,
      draft: pull.pull_request.draft,
      review: isKnown(its) ? review(its) : unknown,
      checks: isKnown(status) ? checks(status) : unknown,
      mine: me ? pull.user.login === me : unknown,
      asks_me: me && isKnown(its) ? asks(me, its) : unknown,
    }
  }
  const changesOf = (issue: Issue) => {
    const history = historyOf.has(issue.id) ? (historyOf.get(issue.id) ?? []) : unknown
    if (!isKnown(history)) return unknown
    const found = closing(history).sort(byId).map(change)
    // If there is only one that you may not see, nobody knows how it is.
    const hidden = history.some(
      (it) => it.type === 'pull_ref' && it.ref_action === 'closes' && !it.ref_issue,
    )
    return found.length || !hidden ? found : unknown
  }

  const said = (user: User | null | undefined, at: string | undefined): Said => {
    const by = user && user.id !== -1 ? user.login : undefined
    const who = !by
      ? undefined
      : by === me
        ? 'you'
        : user?.id === -2
          ? 'bot'
          : team.has(by.toLowerCase())
            ? 'team'
            : 'outside'
    return { who, by, at }
  }
  // Without knowing who you are or who your team is, whoever isn't a bot could be you.
  const isAnyone = !me && !team.size
  if (isAnyone) {
    yield note(
      'Flab can’t tell your words and your team’s from those of others. Put your name into “Your team” in the connection.',
    )
  }
  /** A pull request as a ticket. It is its own only change. */
  const pullTicket = (pull: Issue) => {
    const [its = unknown, status = unknown] = facts.get(pull.id) ?? []
    const full = heads.get(nameOf(pull).toLowerCase())
    const merged = pull.pull_request?.merged
    const isOpen = pull.state === 'open'
    const closes = closedBy.get(pull.id)
    const found = facts.has(pull.id)
    return {
      id: nameOf(pull),
      title: pull.title,
      url: pull.html_url,
      state: pull.state,
      reason: isOpen
        ? unknown
        : merged
          ? ('done' as const)
          : merged === false
            ? ('not_planned' as const)
            : unknown,
      container: pull.repository.full_name,
      people: (pull.assignees ?? []).map((it) => it.login),
      labels: (pull.labels ?? []).map((it) => it.name),
      milestone: pull.milestone?.title ?? null,
      changed: pull.updated_at,
      // A comment later changes `updated_at`, and not this.
      ...(pull.closed_at && { more: { forgejo: { closed: pull.closed_at } } }),
      text: textOf(pull),
      changes: [
        {
          id: nameOf(pull),
          url: pull.html_url,
          state: merged ? ('merged' as const) : pull.state,
          draft: pull.pull_request?.draft ?? unknown,
          review: found && isKnown(its) ? review(its) : unknown,
          checks: found && isKnown(status) ? checks(status) : unknown,
          mine: me && pull.user ? pull.user.login === me : unknown,
          asks_me: me && found && isKnown(its) ? asks(me, its) : unknown,
        },
      ],
      // Only from the issues that say it, so none is never said.
      closes: closes ?? unknown,
      branch: full?.head?.ref ?? unknown,
      branch_repository: full?.head?.repo?.full_name ?? unknown,
      fork: forked(full),
      commit: full?.head?.sha ?? unknown,
      // Forgejo would need another request for the message of the commit.
      session: sessionIn(pull.body) ?? unknown,
      ...pullFacts(pull, isKnown(its) ? (its as Review[]) : unknown),
    }
  }
  /** Whether the branch is in another repository, if both are said. */
  const forked = (full: Full | undefined) => {
    const head = full?.head?.repo?.full_name
    const base = full?.base?.repo?.full_name
    return head && base ? head !== base : unknown
  }
  /** Reviews are words too. */
  const pullFacts = (pull: Issue, reviews: Review[] | typeof unknown) => {
    const its = pull.comments ? (commentsOf.get(pull.id) ?? unknown) : []
    const known = pull.state === 'open' && isKnown(its) && isKnown(reviews) && facts.has(pull.id)
    // A page of reviews can leave some out.
    const all = known && reviews.length < 50
    const words = [
      ...(isKnown(its) ? its.map((it) => ({ user: it.user, at: it.created_at })) : []),
      ...(isKnown(reviews) ? reviews : [])
        .filter((it) => !['PENDING', 'REQUEST_REVIEW'].includes(it.state))
        .map((it) => ({ user: it.user, at: it.submitted_at })),
    ]
      .sort((a, b) => Date.parse(a.at ?? '') - Date.parse(b.at ?? ''))
      .map((it) => said(it.user, it.at))
    const found = told(said(pull.user, pull.created_at), all ? words : [], all)
    const answered = words.some(isOurs) ? ('yes' as const) : found.answered
    return { ...unsure({ ...found, answered }, words), type: 'change' as const }
  }
  /** Without knowing who anybody is, only little can be said. */
  const unsure = <T extends ReturnType<typeof told>>(found: T, seen: Said[]) => {
    if (seen.some(isOurs)) return { ...found, answered: 'yes' as const }
    if (!isAnyone) return found
    return {
      ...found,
      from: found.from === 'bot' ? found.from : unknown,
      last_from: unknown,
      answered: unknown,
      unanswered_since: unknown,
    }
  }

  // The history that was read for the pull requests has the comments too.
  const factsOf = (issue: Issue) => {
    const history = historyOf.get(issue.id)
    const seen = (history && isKnown(history) ? history : [])
      .filter((it) => it.type === 'comment')
      .sort(byId)
      .map((it) => said(it.user, it.created_at))
    // It's one page, with the oldest first. If some are missing, they are the last ones.
    const hasLast = issue.comments !== undefined && seen.length >= issue.comments
    const all = hasLast && seen.length <= 10
    return unsure(
      told(said(issue.user, issue.created_at), hasLast ? seen.slice(-10) : [], all),
      seen,
    )
  }

  // Forgejo ignores a label that it doesn't know, and then gives all tickets.
  const wanted = labels
    .split(',')
    .map((it) => it.trim())
    .filter(Boolean)
  const isWanted = (issue: Issue) =>
    !wanted.length || !!issue.labels?.some((it) => wanted.includes(it.name))
  const kept = all.slice(0, MOST).filter(isWanted)
  const keptPulls = pullsListed.all.slice(0, MOST).filter(isWanted)
  for (const issue of kept) {
    yield {
      ticket: {
        id: nameOf(issue),
        title: issue.title,
        url: issue.html_url,
        state: issue.state,
        container: issue.repository.full_name,
        people: (issue.assignees ?? []).map((it) => it.login),
        labels: (issue.labels ?? []).map((it) => it.name),
        changed: issue.updated_at,
        text: textOf(issue),
        changes: changesOf(issue),
        milestone: issue.milestone?.title ?? null,
        ...factsOf(issue),
      },
    }
  }
  for (const pull of keptPulls) yield { ticket: pullTicket(pull) }
  if (
    kept.length < Math.min(all.length, MOST) ||
    keptPulls.length < Math.min(pullsListed.all.length, MOST)
  ) {
    yield note(
      `Forgejo doesn’t know one of the labels “${labels}” there. Tickets with none of them are left out.`,
    )
  } else if (total !== undefined) yield count(total)
})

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

const nameOf = (it: Named) => `${it.repository.full_name}#${it.number}`
const textOf = ({ body }: { body: string | null }) => [...(body ?? '')].slice(0, 10_001).join('')
const isNamed = (it: Named) =>
  REPOSITORY.test(it.repository.full_name) && Number.isInteger(it.number)
const byId = (a: { id: number }, b: { id: number }) => a.id - b.id

/** The last of each group, by id. */
const lastOf = <T extends { id: number }>(items: T[], group: (item: T) => unknown) => [
  ...new Map(items.toSorted(byId).map((item) => [group(item), item])).values(),
]

/** The pull requests that close the issue. The last word about each one counts: it can stop that. */
const closing = (history: Link[]) =>
  lastOf(
    history.filter((it) => it.type === 'pull_ref' && it.ref_issue),
    (it) => it.ref_issue?.id,
  ).flatMap((it) => (it.ref_action === 'closes' && it.ref_issue ? it.ref_issue : []))

/** The last word of each person counts. Asking them again is a word too. */
const lastWords = (reviews: Review[], counts: (state: string) => boolean) =>
  lastOf(
    reviews.filter((it) => it.dismissed !== true && counts(it.state)),
    (it) => it.user?.id ?? `team ${it.team?.id}`,
  )

function review(reviews: Review[]): Change['review'] {
  const counted = ['APPROVED', 'REQUEST_CHANGES', 'REQUEST_REVIEW']
  const words = lastWords(reviews, (state) => counted.includes(state)).map((it) => it.state)
  if (words.includes('REQUEST_CHANGES')) return 'changes_wanted'
  if (words.includes('REQUEST_REVIEW')) return 'waiting'
  return words.includes('APPROVED') ? 'approved' : unknown
}

/** Forgejo doesn't say here whether you are in a team. */
function asks(me: string, reviews: Review[]) {
  const last = lastWords(reviews, (state) => state !== 'COMMENT' && state !== 'PENDING')
  const asked = last.filter((it) => it.state === 'REQUEST_REVIEW').map((it) => it.user?.login)
  if (asked.includes(me)) return true
  return asked.includes(undefined) ? unknown : false
}

/** "warning" isn't one of Flab's words, so it isn't known. */
function checks({ total_count, state = '' }: Status): Change['checks'] {
  if (total_count === 0) return 'none'
  const words = {
    success: 'passed',
    failure: 'failed',
    error: 'failed',
    pending: 'running',
  } as const
  return Object.hasOwn(words, state) ? words[state as keyof typeof words] : unknown
}

const PROBLEMS: Record<number, [string, string]> = {
  401: [
    'The server doesn’t accept the token.',
    'Make a new one that can read issues and repositories, and put it into the file.',
  ],
  403: [
    'The server doesn’t allow this.',
    'If you use a token, give it the right to read issues and repositories.',
  ],
  429: ['The server says that it was asked too often.', 'Flab looks again by itself.'],
}

function explain(code: number, from: string) {
  if (code === 404) {
    return new Problem(
      `There is no “${from}” on this server, or it isn’t public.`,
      'Look at the name in the connection. For what isn’t public, the connection needs a token.',
    )
  }
  if (code >= 300 && code < 400) {
    return new Problem(
      'The server sends on to another address.',
      'Write the address or the name that it has now in the connection.',
    )
  }
  if (code < 300) {
    return new Problem(
      'The server printed something else than issues.',
      'Look at the address of the server in the connection.',
    )
  }
  const [problem, todo] = PROBLEMS[code] ?? [
    `The server answered with the mistake ${code}.`,
    'Look again later.',
  ]
  return new Problem(problem, todo)
}
