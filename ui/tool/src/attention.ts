/**
 * What a person has to do something about, by the same rules in every tool. See
 * `docs/decisions/0019-today.md#what-needs-you`. Nothing here is a guess: each reason is a fact, and has a
 * place where the person can act.
 */
import { links } from './links.ts'
import type {
  AutomationSource,
  ConnectionAgents,
  ConversationSummary,
  Listed,
  Ref,
  RunSummary,
  Ticket,
  TicketChange,
  TicketConnection,
  Work,
} from './model.ts'
import type { Query, QueryAnswer } from './query.ts'
import { visibly } from './visibly.ts'
import { dateOf, readWhen, startOfDay, type When } from './when.ts'

/** What you know. Leave out what you couldn't read, and tell the person that it's missing. */
export interface Facts {
  works?: readonly Work[]
  runs?: readonly RunSummary[]
  conversations?: readonly ConversationFacts[]
  tickets?: readonly Ticket[]
  /** The connections that give agents, each with what it has. */
  agents?: readonly ConnectionAgents[]
  /** What starts without the person, by where it is read. */
  automations?: readonly AutomationSource[]
  /** How each connection for tickets is, as far as it was asked. */
  connections?: readonly TicketConnection[]
}

export type ConversationFacts = Pick<ConversationSummary, 'ref' | 'title' | 'state' | 'changed'> & {
  /** The work item that the person said it works on. A query gives only its id. */
  work?: string | Ref
  repository?: string[]
  /** A message of yours can’t be sent. A query says only that. */
  held?: string
  /** When the latest turn ended with an answer. */
  answered?: string
  /** How many files that turn edited, as far as its engine showed it. */
  files?: number
  /** When the person last had it open in Flab. */
  opened?: string
}

/** The part of a view that this needs. */
interface Reads {
  list<K extends string>(kind: K, of?: Ref): Promise<Listed<K>[]>
  query(query: Query): Promise<QueryAnswer>
}

const fields = {
  'flab/work': 'works',
  'flab/run': 'runs',
  'flab/conversation': 'conversations',
  'flab/ticket': 'tickets',
  'flab/connection': 'agents',
  'flab/automation': 'automations',
} as const

/** How old an answer of a connection for agents can be for these lists, in seconds. */
const goodEnough = 300

/**
 * Reads these kinds, which have to be in your `reads`. One that fails doesn't take the others with
 * it. `gaps` says in a sentence what is missing, so show it: without it, nobody knows whether
 * nothing is there or nobody could look.
 *
 * Asking for `flab/connection` has Flab ask the connections that give agents, at most every five
 * minutes.
 */
export async function readFacts(
  view: Reads,
  kinds: readonly (keyof typeof fields)[],
): Promise<{ facts: Facts; gaps: string }> {
  const missing: string[] = []
  const asking: string[] = []
  const said: string[] = []
  /** What a person has to get or sign in to, each only once. */
  const why = new Set<string>()
  const names = { works: 'the work items', runs: 'the runs', conversations: 'the conversations' }
  const facts: Record<string, unknown> = {}
  async function read(kind: keyof typeof fields) {
    if (kind === 'flab/work' || kind === 'flab/run') return view.list(kind)
    if (kind === 'flab/automation') {
      const all = (await view.list(kind)) as AutomationSource[]
      for (const one of all) said.push(...aboutAutomations(one))
      return all
    }
    if (kind === 'flab/connection') {
      const of = { connection: 'local', kind: 'flab/within', id: String(goodEnough) }
      const all = (await view.list(kind, of)) as ConnectionAgents[]
      for (const one of all) said.push(...aboutAgents(one))
      return all
    }
    // The list has only the newest 50.
    const query = { from: kind, sort: '-changed', limit: kind === 'flab/ticket' ? 1_000 : 500 }
    const { rows, connections = [] } = await view.query(query)
    for (const connection of connections) {
      const { state, title, at } = connection
      if (state === 'ready') continue
      if (connection.why) why.add(visibly(connection.why))
      const since = at && state !== 'asking' ? ` since ${moment(at)}` : ''
      const name = `${ofConnection(title)}${since}`
      ;(state === 'asking' ? asking : missing).push(name)
    }
    if (kind === 'flab/ticket') facts.connections = connections
    return rows.map(({ ref, data }) => ({ ...data, ref }))
  }
  await Promise.all(
    kinds.map(async (kind) => {
      const field = fields[kind]
      try {
        facts[field] = await read(kind)
      } catch {
        const others = {
          tickets: 'the tickets',
          agents: 'the agents',
          automations: 'what starts by itself',
        }
        const what =
          field === 'tickets' || field === 'agents' || field === 'automations'
            ? others[field]
            : names[field]
        missing.push(what)
      }
    }),
  )
  const gaps = [
    missing.length && `Flab couldn’t ask for ${inWords(missing)}, so something may be missing.`,
    ...why,
    asking.length && `Flab is still asking for ${inWords(asking)}.`,
    ...said,
  ]
  return { facts: facts as Facts, gaps: gaps.filter(Boolean).join(' ') }
}

/** Why what a connection says about its agents isn't all there is. */
function aboutAgents({ title, state, at, wait_until, asking }: ConnectionAgents): string[] {
  const name = `“${visibly(title)}”`
  const asOf = at ? `, and what it said is from ${moment(at)}` : ''
  if (wait_until) return [`${name} asked Flab to wait until ${moment(wait_until)}${asOf}.`]
  if (state === 'failed') {
    return [
      `${name} didn’t answer${at ? ` since ${moment(at)}` : ''}, so something may be missing.`,
    ]
  }
  if (state === 'asks' || state === 'broken') {
    return [`Flab can’t ask ${name} for its agents, so something may be missing.`]
  }
  return asking && !at ? [`Flab is still asking ${name}.`] : []
}

/** Why what a source says about its automations isn't all there is. */
function aboutAutomations(one: AutomationSource): string[] {
  const { title, state, at, wait_until, asking, notes = [], more, problem, todo } = one
  const name = `“${visibly(title)}”`
  const said = notes.map((note) => `${name}: ${visibly(note)}`)
  if (more) said.push(`${name} has ${more} more that aren’t here.`)
  if (state === 'asks') {
    said.push(`Flab may not ask ${name} yet. Allow it in Connections.`)
  } else if (state === 'failed' || state === 'broken') {
    const why = [problem, todo].filter(Boolean).join(' ')
    const since = at ? ` since ${moment(at)}` : ''
    said.push(`${name} didn’t answer${since}, so something may be missing. ${visibly(why)}`.trim())
  } else if (wait_until) {
    said.push(`${name} asked Flab to wait until ${moment(wait_until)}.`)
  } else if (asking && !at) {
    said.push(`Flab is still asking ${name}.`)
  } else if (problem) {
    said.push(`${name}: ${visibly(problem)}`)
  }
  return said
}

/** The time, and the day too if that isn't today. */
export function moment(at: string) {
  const time = readWhen(at)?.start
  if (time === undefined) return 'an unknown time'
  const isToday = dateOf(time) === dateOf(Date.now())
  const clock = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' })
  const day = new Intl.DateTimeFormat('en-GB', { weekday: 'short', day: 'numeric', month: 'short' })
  return isToday ? clock.format(time) : `${day.format(time)}, ${clock.format(time)}`
}

const ofConnection = (title: TicketConnection['title']) => `the tickets of “${visibly(title)}”`

export function inWords(all: string[]) {
  const last = all.at(-1) ?? ''
  return all.length < 2 ? last : `${all.slice(0, -1).join(', ')} and ${last}`
}

/** The most urgent first: somebody who waits comes before something that waits. */
export const reasons = ['asks', 'review', 'stopped', 'look_again', 'checks'] as const
export type Reason = (typeof reasons)[number]

/** One thing, however many reasons there are. A ticket, its work item and its runs are one. */
export interface Need {
  /** Stays the same while it's the same thing. */
  key: string
  title: string
  reason: Reason
  /** The most urgent reason, in a sentence without its end. */
  why: string
  /** It is a message of yours that never went out, so nothing that began has stopped. */
  unsent?: boolean
  /** What a run asks, in full. */
  question?: string
  /** Less urgent reasons, in the same words. */
  others: string[]
  /** Where the person acts. `flab.show` goes there. */
  ref: Ref
  /** If that is somewhere else, its address for `flab.open`. */
  url?: string
  /** The work item, if there is one. */
  work?: Ref<'flab/work'>
}

type Cause = Pick<Need, 'reason' | 'why' | 'unsent' | 'question' | 'ref' | 'url'> & {
  /** What the thing is called if there is no work item. */
  title: string
  /** Small is more urgent, among the same reason. */
  rank: number
}

/** After a week, an old conversation that stopped is only old. Nothing waits for it. */
const recently = 7 * 86_400_000
/** For so long, nothing happened to a work item that counts as old. */
const long = 28 * 86_400_000

export function needsYou(facts: Facts, now: number): Need[] {
  const { works = [], runs = [], conversations = [], tickets = [] } = facts
  const { agents = [] } = facts
  const byId = new Map(works.map((work) => [work.ref.id, work]))
  const linked = links(facts)
  const causes = new Map<string, Cause[]>()
  const add = (key: string, cause: Cause) => {
    const known = causes.get(key)
    if (known) known.push(cause)
    else causes.set(key, [cause])
  }

  for (const run of runs) {
    const { ref, title, question, state } = run
    const key = linked.run(run)
    const created = timeOf(run.created)
    if (state === 'waiting') {
      const why = question ? 'A run asks' : 'A run asks you something'
      const asked = question && { question: question.text }
      // Whoever waits longest comes first.
      add(key, { reason: 'asks', why, ...asked, ref, title, rank: created })
    } else if (state === 'unknown') {
      add(key, { reason: 'stopped', why: 'A run stopped half way', ref, title, rank: -created })
    }
  }
  for (const conversation of conversations) {
    const { ref, title, state, changed } = conversation
    const at = timeOf(changed)
    const key = linked.conversation(conversation)
    if (state === 'asking') {
      const why = 'An agent can’t go on without your answer'
      add(key, { reason: 'asks', why, ref, title, rank: at })
    } else if (conversation.held !== undefined) {
      // However old: your own message still waits.
      const why = 'Your message wasn’t sent'
      add(key, { reason: 'stopped', why, unsent: true, ref, title, rank: -at })
    } else if (state === 'interrupted' && now - at < recently) {
      add(key, { reason: 'stopped', why: 'A conversation stopped half way', ref, title, rank: -at })
    }
  }
  for (const work of works) {
    const back = comesBack(work, now)
    if (back?.when !== 'now') continue
    const { ref, title } = work
    const why = `${back.isWait ? 'It waited for' : 'To look at again since'} ${back.at.words}`
    // What came up just now is more likely to matter than what you left alone for weeks.
    add(`work ${ref.id}`, { reason: 'look_again', why, ref, title, rank: -back.at.start })
  }
  for (const ticket of tickets) {
    const { ref, title, url, state } = ticket
    if (state !== 'open') continue
    const key = linked.url(url)
    for (const change of ticket.changes ?? []) {
      const reason = asksOf(change)
      if (!reason) continue
      const words = reason === 'review' ? 'Your review is wanted' : 'Your checks failed'
      const at = timeOf(ticket.changed)
      const why = `${words}: ${change.id}`
      add(key, { reason, why, ref, url: change.url, title, rank: reason === 'review' ? at : -at })
    }
  }

  for (const connection of agents) {
    for (const { key, all } of linked.trees(connection.agents ?? [])) {
      for (const agent of all) {
        const { ref, id, title, state, asks, started, ended, word, parent } = agent
        // What the service calls stopped goes on when somebody wakes it. What failed for good or
        // was cancelled is only something that came out.
        const at = typeof ended === 'number' ? ended : timeOf(ended ?? undefined)
        const isStopped = !parent && word === 'stopped' && (at === 0 || now - at < recently)
        if (state !== 'asking' && !isStopped) continue
        const there = {
          connection: ref?.connection ?? connection.ref.id,
          kind: 'flab/conversation',
          id: ref?.id ?? id,
        }
        const where = visibly(connection.title)
        const name = title ? visibly(title) : 'An agent'
        const rank = typeof started === 'number' ? started : timeOf(started ?? undefined)
        if (state !== 'asking') {
          const why = `It stopped half way on ${where}`
          add(key, { reason: 'stopped', why, ref: there, title: name, rank: -at })
          continue
        }
        const why = `An agent on ${where} asks you`
        const asked = asks ? { question: asks } : {}
        add(key, { reason: 'asks', why, ...asked, ref: there, title: name, rank })
      }
    }
  }

  const order = (a: Cause, b: Cause) =>
    reasons.indexOf(a.reason) - reasons.indexOf(b.reason) || a.rank - b.rank
  return [...causes]
    .map(([key, all]) => {
      const [first, ...rest] = all.toSorted(order) as [Cause, ...Cause[]]
      const work = key.startsWith('work ') ? byId.get(key.slice(5)) : undefined
      const { rank: _, title, ...cause } = first
      const others = [...new Set(rest.map(({ why }) => why))].filter((why) => why !== first.why)
      const need: Need = { ...cause, key, title: work?.title ?? title, others }
      if (work) need.work = work.ref
      return { need, first }
    })
    .toSorted((a, b) => order(a.first, b.first))
    .map(({ need }) => need)
}

/** What an open change of a ticket wants from the person. */
export function asksOf({ state, asks_me, mine, checks }: TicketChange) {
  if (state !== 'open') return
  if (asks_me) return 'review'
  return mine && checks === 'failed' ? 'checks' : undefined
}

export interface Back {
  /**
   * - `now`: its moment has come, or its day is over.
   * - `today`: it's for today, and there is still time.
   */
  when: 'now' | 'today'
  at: When
  /** It's the date that the item waits for, and not the one to look at it again. */
  isWait: boolean
}

/** Whether an open work item comes back today, by its own dates. */
export function comesBack({ state, look_again, waiting_for }: Work, now: number): Back | undefined {
  if (state !== 'open') return
  const tomorrow = startOfDay(now, 1)
  const until = waiting_for?.type === 'date' ? waiting_for.date : undefined
  const found = [look_again, until].flatMap((text, index): Back[] => {
    const at = readWhen(text)
    if (!at || at.start >= tomorrow) return []
    const isOver = at.isDay ? at.start < startOfDay(now) : at.start <= now
    return [{ when: isOver ? 'now' : 'today', at, isWait: index === 1 }]
  })
  return found.find(({ when }) => when === 'now') ?? found[0]
}

/** Whether the day to look at it again has begun, or the moment is there. */
export function isDue(work: Work, now: number) {
  const back = comesBack(work, now)
  return back !== undefined && back.at.start <= now
}

/** What an open work item waits for, in words. */
export function waitsFor({ waiting_for }: Work) {
  if (!waiting_for) return
  if (waiting_for.type === 'date') return readWhen(waiting_for.date)?.words ?? 'a date'
  return waiting_for.type === 'text' ? waiting_for.text : waiting_for.name
}

/** Nothing happened to it for four weeks, and nothing will bring it back. */
export function isForgotten(work: Work, runs: readonly RunSummary[], now: number) {
  const { state, created, changed, look_again, waiting_for, ref } = work
  if (state !== 'open' || look_again || waiting_for?.type === 'date') return false
  const last = Math.max(timeOf(changed), timeOf(created))
  // Without any date, nobody knows how old it is.
  if (last === 0 || now - last < long) return false
  return runs.every(
    (run) =>
      run.work?.id !== ref.id ||
      (run.state === 'finished' && now - Math.max(timeOf(run.ended), timeOf(run.created)) >= long),
  )
}

const timeOf = (text: string | undefined) => readWhen(text)?.start ?? 0
