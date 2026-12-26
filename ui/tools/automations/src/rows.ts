/**
 * The text of each row, and nothing that a source didn't say. A start that ended isn't a success:
 * only what it left counts, and what became of a pull request is what the Git host says.
 */
import {
  type Automation,
  type AutomationSource,
  type AutomationStart,
  type Facts,
  isIn,
  moment,
  type Ref,
  type Ticket,
  visibly,
} from '@forkline/flab-tool'

/** The rest of them are counted. */
const shown = 5

export interface StartRow {
  at: string
  text: string
  /** Where it can be looked at. */
  url?: string
  ref?: Ref
}

export interface Row {
  key: string
  title: string
  /** Where it lives. */
  where: string
  /** What starts it, whether it is on, when it starts next and what it covers. */
  facts: string[]
  note?: string
  /** For what time the starts below are. */
  seen: string
  starts: StartRow[]
  more?: string
  pulls?: string
  url?: string
  /** What the button that leads there is called. */
  open?: string
}

export interface List {
  rows: Row[]
  /** On the page of a repository: what may belong there and isn't shown. */
  hidden: string
}

/** The address of a thing as two of them are compared. */
const comparable = (url: string) => url.replace(/\/+$/, '').toLowerCase()

/** What the Git host says of each pull request that a connection shows. */
function fates(tickets: readonly Ticket[]) {
  const all = new Map<string, string>()
  for (const ticket of tickets) {
    for (const change of ticket.changes ?? []) {
      if (change.url) all.set(comparable(change.url), change.state)
    }
  }
  return all
}

const fate = {
  open: 'still open',
  merged: 'merged',
  closed: 'closed without merging',
} as const

const posted = {
  comment: 'Posted a comment',
  review: 'Posted a review',
  commit: 'Pushed a commit',
}

function leftBy(start: AutomationStart, known: Map<string, string>) {
  const all = (start.left ?? []).map(({ url, what }) => {
    if (what !== 'pull_request') return what ? posted[what] : 'Left something'
    const state = url ? known.get(comparable(url)) : undefined
    const became = state && state in fate ? fate[state as keyof typeof fate] : undefined
    return became
      ? `Left a pull request: ${became}`
      : 'Left a pull request. Flab doesn’t know what became of it'
  })
  return all.length ? all.join('. ') : 'Left something'
}

const going = ['queued', 'pending', 'claimed', 'starting', 'running', 'working', 'suspended']

function textOf(start: AutomationStart, known: Map<string, string>) {
  const why = start.why ? visibly(start.why) : ''
  const because = why ? `: ${why}` : ''
  switch (start.outcome) {
    case 'left':
      return leftBy(start, known)
    case 'nothing':
      return `Posted nothing${because}`
    case 'skipped':
      return `Didn’t start${because}`
    case 'failed': {
      const besides = start.left?.length ? `. ${leftBy(start, known)}` : ''
      return `Failed${because}${besides}`
    }
  }
  const word = start.word ? visibly(start.word) : ''
  if (word === 'completed') return 'Ended. Nothing says what it left'
  if (word === 'cancelled') return 'Cancelled'
  if (going.includes(word)) return `Not ended yet (${word})`
  return word || 'Nothing says what came of it'
}

function startRow(start: AutomationStart, known: Map<string, string>): StartRow {
  const url = start.left?.find((one) => one.url)?.url ?? start.url
  return {
    at: moment(start.at),
    text: textOf(start, known),
    ...(url && { url }),
    ...(start.conversation && { ref: start.conversation }),
  }
}

/**
 * How many pull requests come from branches that begin so. Those of a fork don't count: anybody can
 * name a branch of theirs like that.
 */
function pullsOf(one: Automation, facts: Facts) {
  const { branches, repository = [] } = one
  if (!branches) return undefined
  const prefix = visibly(branches)
  if (!repository.length) {
    return `Pull requests from ${prefix} aren’t counted: its product names no repository with a host.`
  }
  const { connections = [], tickets = [] } = facts
  if (!connections.length) {
    return `Pull requests from ${prefix} aren’t counted: no connection shows any.`
  }
  const own = tickets.filter(
    (ticket) =>
      ticket.type === 'change' &&
      ticket.fork !== true &&
      ticket.branch?.startsWith(branches) &&
      repository.some((address) => isIn(ticket, address)),
  )
  const known = fates(own)
  const count = { merged: 0, closed: 0, open: 0 }
  for (const ticket of own) {
    const state = known.get(comparable(ticket.url))
    if (state === 'merged' || state === 'closed' || state === 'open') count[state]++
    else count[ticket.state === 'open' ? 'open' : 'closed']++
  }
  const all = (['merged', 'closed', 'open'] as const)
    .filter((state) => count[state])
    .map((state) => `${count[state]} ${fate[state]}`)
  const unseen = connections.some((it) => it.only_open)
    ? ' A connection gives only open ones, so merged and closed ones are missing.'
    : ''
  const found = all.length
    ? `${all.join(', ')}. They may include other work.`
    : 'none that your connections show.'
  return `Pull requests from ${prefix}: ${found}${unseen}`
}

/** A time that comes: `today 18:30`, `tomorrow 18:30` or `Mon 28 Dec, 18:30`. */
function coming(at: string) {
  const time = new Date(at)
  if (Number.isNaN(time.getTime())) return 'an unknown time'
  const days = Math.round((dayOf(time) - dayOf(new Date())) / 86_400_000)
  const clock = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' })
  const day = new Intl.DateTimeFormat('en-GB', { weekday: 'short', day: 'numeric', month: 'short' })
  if (days === 0) return `today ${clock.format(time)}`
  if (days === 1) return `tomorrow ${clock.format(time)}`
  return `${day.format(time)}, ${clock.format(time)}`
}

const dayOf = (time: Date) => Date.UTC(time.getFullYear(), time.getMonth(), time.getDate())

/**
 * What starts it, and when next. A zone is said only if it isn't that of this computer, and then
 * the next time says that it is by the clock here.
 */
function times({ when, next, timezone }: Automation) {
  const isElsewhere = !!timezone && timezone !== Intl.DateTimeFormat().resolvedOptions().timeZone
  const zone = isElsewhere ? ` (${visibly(timezone)})` : ''
  return {
    when: when && `${visibly(when)}${zone}`,
    next: next && `Next: ${coming(next)}${isElsewhere ? ' here' : ''}`,
  }
}

function whereOf(source: AutomationSource, one: Automation) {
  if (source.from === 'yours') return 'Yours, on this computer'
  if (source.from === 'declared') return `Declared in ${visibly(one.product ?? 'a product')}`
  return `On ${visibly(source.title)}`
}

function rowOf(
  source: AutomationSource,
  one: Automation,
  given: Facts,
  known: Map<string, string>,
  address: string | undefined,
): Row {
  // On the page of a repository, only the starts that name it. Those of your own are all in the
  // place that it names.
  const all = one.starts ?? []
  const isFiltered = !!address && source.from !== 'yours'
  const starts = isFiltered
    ? all.filter((start) => isIn({ repository: [start.repository ?? ''] }, address))
    : all
  const nameless = isFiltered ? all.filter((start) => !start.repository).length : 0
  const rest = (isFiltered ? 0 : (one.more ?? 0)) + Math.max(0, starts.length - shown)
  const span = one.days ? `Last ${one.days} days` : source.from === 'yours' ? 'Last starts' : ''
  let seen = span
  if (!one.starts) seen = 'Starts: Not seen'
  else if (!starts.length && !nameless) {
    const none = isFiltered ? 'No starts in this repository' : 'No starts'
    seen = one.days ? `${none} in the last ${one.days} days` : 'It hasn’t started yet'
  }
  const { when, next } = times(one)
  const facts = [
    when,
    one.on === true ? 'On' : one.on === false ? 'Off' : undefined,
    one.on === undefined && one.word ? visibly(one.word) : undefined,
    next,
    one.covers && visibly(one.covers),
  ].filter((it): it is string => !!it)
  const besides = [
    rest > 0 && `${rest} more that aren’t shown.`,
    nameless === 1 && 'One start doesn’t say which repository it was in, so it isn’t here.',
    nameless > 1 && `${nameless} starts don’t say their repository, so they aren’t here.`,
    isFiltered && !!one.more && 'Older starts aren’t shown.',
  ].filter(Boolean)
  const pulls = pullsOf(one, given)
  return {
    key: `${one.ref.connection} ${one.id}`,
    title: visibly(one.title),
    where: whereOf(source, one),
    facts,
    seen,
    starts: starts.slice(0, shown).map((start) => startRow(start, known)),
    ...(one.note && { note: visibly(one.note) }),
    ...(besides.length > 0 && { more: besides.join(' ') }),
    ...(pulls && { pulls }),
    ...(one.url && {
      url: one.url,
      open: source.from === 'connection' ? `Open ${visibly(source.title)}` : 'Open its page',
    }),
  }
}

/** Every automation, or only those that a source puts into this repository. */
export function listOf(facts: Facts, address: string | undefined): List {
  const known = fates(facts.tickets ?? [])
  const rows: Row[] = []
  let unnamed = 0
  for (const source of facts.automations ?? []) {
    for (const one of source.automations ?? []) {
      if (address && !one.repository?.length) unnamed++
      if (isIn(one, address)) rows.push(rowOf(source, one, facts, known, address))
    }
  }
  const hidden =
    unnamed === 0
      ? ''
      : unnamed === 1
        ? 'One automation doesn’t say which repository it is of, so it isn’t here.'
        : `${unnamed} automations don’t say which repository they are of, so they aren’t here.`
  return { rows, hidden }
}
