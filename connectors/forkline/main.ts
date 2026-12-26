// What works on Forkline: the runs of foremen with their workers, the tasks that an agent or a
// program started, and the runners that work on a prompt. It only reads. What a person changes is in
// `change.ts`.
//
// A look should cost little. So Flab holds for it what it read of tasks and how far it read the
// events, and a task is only read again when something says that it can have changed. Of a run that
// isn't open, only what the list says is asked.

import { type Agent, connector, count, note, Problem } from '@forkline/flab-connector'
import { about as aboutOne } from './about.ts'
import { changed } from './change.ts'
import {
  type Entries,
  type Entry,
  type Events,
  list,
  OF_RUN,
  OF_TASK,
  type Run,
  type Runner,
  type Runs,
  type State,
  said,
  stateOf,
  type Task,
  unreadable,
  type Worker,
  type Workers,
} from './forkline.ts'
import { routines } from './routines.ts'

const API = 'https://api.forkline.dev/v1'
const DAY = 24 * 60 * 60 * 1000
/** How long what has ended stays. */
const KEPT = 2 * DAY
const MOST_RUNS = 20
const MOST = 200
/** Each task is a request of its own, in every look. */
const MOST_TASKS = 50
const MOST_PAGES = 10
const PAGE = 200

const FINAL = ['completed', 'failed', 'cancelled']
/** Which run comes first, so that what needs you is never among those that are left out. */
const FIRST = ['needs_you', 'stopped', 'working', 'waiting']
/** A runner that is there. The list also has those that are gone. */
const ALIVE = ['pending', 'starting', 'running']
/** The runs that can change from one look to the next. Only these are asked alone. */
const OPEN = ['needs_you', 'working', 'waiting']
/** Of the tasks that Flab holds, the oldest that ended are let go beyond this. */
const MOST_HELD = 200

/** A time with its zone, which Flab can read. */
const time = (value: unknown) =>
  typeof value === 'string' && /(Z|[+-]\d\d:\d\d)$/.test(value) && !Number.isNaN(Date.parse(value))
    ? value
    : undefined
const web = (value: unknown) =>
  typeof value === 'string' && /^https?:\/\/[^/\s\\][^\s\\]*$/.test(value) ? value : undefined
const lately = (value: unknown) => Date.now() - Date.parse(String(value)) < KEPT
const excerpt = (value: unknown) => said(value)?.slice(0, 2_000)
const short = (value: unknown) => said(value)?.slice(0, 300)
/** Forkline gives the address that a repository was added with. A user or a token in it is left out. */
const cleanAddress = (value: unknown) => {
  try {
    const url = new URL(String(value))
    return /^https?:$/.test(url.protocol) ? `${url.origin}${url.pathname}` : undefined
  } catch {
    return undefined
  }
}
/** So many addresses of repositories are remembered. */
const MOST_REPOSITORIES = 500
/** The parts of an agent that are there. */
const agent = (it: Agent): Agent =>
  Object.fromEntries(
    Object.entries(it).filter(([, value]) => value !== undefined),
  ) as unknown as Agent

/** What is held of a task, with short names because it goes to Flab and back each time. */
interface Held {
  /** Its status, and the parent, runner and repository. */
  s?: string
  p?: string
  r?: string
  rp?: string
  /** A pull request or an issue that it is about. */
  pr?: number
  i?: number
  /** When it was made, started, ended and put on hold. */
  c?: string
  st?: string
  co?: string
  su?: string
  /** Why it failed, the start of its answer, its pull request and the session that started it. */
  e?: string
  a?: string
  u?: string
  se?: string
  /** Its title from the queue, the name of its runner and of its repository. */
  t?: string
  m?: string
  n?: string
}

/** 0 is a task that was read and isn't one to show. */
interface Memory {
  cursor?: string
  /** Tasks that are still to read, because there were too many for one look. */
  todo: string[]
  tasks: Record<string, Held | 0>
  /** The task of each run's foreman, which only the run itself says and not the list. */
  roots?: Record<string, string>
  /** The address of each repository, by its id, as the runners said it. */
  addresses?: Record<string, string>
}

function memory(kept: string | undefined): Memory {
  const none: Memory = { todo: [], tasks: {} }
  try {
    const it = JSON.parse(kept ?? '')
    return Array.isArray(it.todo) && typeof it.tasks === 'object' && it.tasks ? it : none
  } catch {
    return none
  }
}

export default connector(async function* ({ give, fetch, kept, keep, change, send, about, find }) {
  /** What the address has. Nothing if it says one of `gone`. */
  const get = async <T>(path: string, gone: number[] = []): Promise<T | undefined> => {
    // A redirect would be a mistake, so none is followed.
    const answer = await fetch(`${API}${path}`, { redirect: 'manual' }).catch((error) => {
      throw new Problem('Forkline didn’t answer.', error.message)
    })
    if (gone.includes(answer.status)) return undefined
    if (answer.status !== 200) throw explain(answer.status)
    const body = await answer.json().catch(() => undefined)
    if (typeof body !== 'object' || body === null) throw unreadable()
    return body as T
  }
  const need = async <T>(path: string) => (await get<T>(path)) as T

  if (change) {
    yield { changed: await changed(change, send, get) }
    return
  }

  if (about !== undefined) {
    yield* aboutOne(about, get, kept, keep)
    return
  }

  if (give === 'flab/automation') {
    yield* routines(get, kept, keep)
    return
  }

  const notes = new Set<string>()
  /** How many there are that aren't given. */
  let left = 0

  // The runs, the open ones apart, so that newer ones that ended don't push them out.
  const [open, ended] = await Promise.all(
    ['working,waiting,needs_you,stopped', 'finished,cancelled'].map((states) =>
      need<Runs>(`/foreman-runs?state=${states}&limit=100`),
    ),
  )
  const runs = [
    ...list(open?.runs).sort((a, b) => FIRST.indexOf(a.state ?? '') - FIRST.indexOf(b.state ?? '')),
    ...list(ended?.runs)
      .filter((run) => lately(run.ended_at ?? run.state_since))
      .sort((a, b) => Date.parse(b.ended_at ?? '') - Date.parse(a.ended_at ?? '')),
  ].filter((run) => said(run.id))
  if (runs.length > MOST_RUNS) {
    notes.add(`${runs.length - MOST_RUNS} more runs aren’t shown.`)
  }
  if (open?.next_cursor || ended?.next_cursor) {
    notes.add('There are more runs than Flab reads.')
  }

  const ofRuns = await Promise.all(
    runs.slice(0, MOST_RUNS).map(async (listed) => {
      // What isn't open stays as it is until somebody selects it.
      if (!OPEN.includes(listed.state ?? '')) return { run: listed, workers: undefined }
      const at = `/foreman-runs/${encodeURIComponent(listed.id as string)}`
      const [detail, workers] = await Promise.all([
        get<Run>(at, [404]),
        // 403: the run reaches repositories that the token's account can't use.
        get<Workers>(`${at}/workers?limit=200`, [403, 404]),
      ])
      // It was deleted meanwhile.
      if (!detail) return undefined
      // The later word counts: it can have ended since the list.
      return { run: { ...listed, ...detail }, workers, isRead: true }
    }),
  )

  const held = memory(kept)
  const agents: Agent[] = []
  /** The id of the repository that each agent works in. Its address is only said further below. */
  const repositoryOf = new Map<string, string | undefined>()
  /** Tasks that are part of a run, which the other lists don't show again. */
  const inRuns = new Set<string>()
  /** What was read of a run while it was open stays when it has ended. */
  const roots: Record<string, string> = {}
  for (const found of ofRuns) {
    if (!found) continue
    const { run, workers, isRead } = found
    // Its foreman's own task is the run, and doesn't show again.
    const id = run.id as string
    const root = said(run.foreman?.root_task_id) ?? said(held.roots?.[id])
    if (root) {
      roots[id] = root
      inRuns.add(root)
    }
    repositoryOf.set(id, said(run.repository?.id))
    agents.push(ofRun(run, root, isRead ? undefined : 'Select it to see its workers'))
    if (!workers) {
      if (isRead) notes.add('Forkline doesn’t show the workers of some runs to this token.')
      continue
    }
    const all = list(workers.workers)
    left += Math.max(0, (workers.total ?? all.length) - all.length)
    for (const worker of all) {
      const first = said(worker.first_task_id) ?? said(worker.task_id)
      if (!first) {
        notes.add('Some of what Forkline sent has no id, so it isn’t shown.')
        continue
      }
      inRuns.add(first)
      if (worker.task_id) inRuns.add(worker.task_id)
      repositoryOf.set(first, said(run.repository?.id))
      agents.push(ofWorker(first, run.id as string, worker))
    }
  }

  // The runners and what waits for one: all that waits and the newest runners, and besides them
  // the older ones that still run.
  const [newest_, running_] = await Promise.all([
    need<Entries>('/runners/list?per_page=100'),
    need<Entries>('/runners/list?status=running&per_page=100'),
  ])
  if (running_?.has_more) notes.add('There are more runners than Flab reads.')
  const rows = [...list(newest_?.entries), ...list(running_?.entries)]
  const entries = [...new Map(rows.map((entry) => [entry.id, entry])).values()]
  const repositories = new Map<string, string>()
  const addresses = new Map(Object.entries(held.addresses ?? {}))
  for (const entry of entries) {
    const { repository_id: id, repository_owner: owner, repository_name: name } = entry
    if (id && owner && name) repositories.set(id, `${owner}/${name}`)
    const address = cleanAddress(entry.repository_url)
    // The newest one is last, so that the ones that are gone make room first.
    if (id && address && addresses.delete(id) !== undefined) addresses.set(id, address)
    else if (id && address) addresses.set(id, address)
  }
  held.addresses = Object.fromEntries([...addresses].slice(-MOST_REPOSITORIES))
  const alone = entries.filter((entry) => !entry.foreman && !entry.runner?.foreman)
  const queued = alone.filter((entry) => entry.kind === 'queued' && said(entry.id))
  const runners = alone.filter(
    (entry): entry is Entry & { runner: Runner } =>
      entry.kind === 'runner' &&
      !!said(entry.runner?.id) &&
      // With a prompt, and not one that a person works in or that a routine started.
      entry.runner?.source === 'autonomous' &&
      !entry.runner.routine_id &&
      !entry.runner.routine_name,
  )

  // What ended or was put on hold in the last two days, or since the last look.
  const events = []
  let truncated = false
  for (let page = 0; page < MOST_PAGES; page++) {
    const from = held.cursor ? `&cursor=${encodeURIComponent(held.cursor)}` : ''
    const answer = await need<Events>(
      `/events?types=task.completed,task.failed,task.cancelled,task.suspended` +
        `&maxAgeMs=${KEPT}&limit=${PAGE}${from}`,
    )
    const some = list(answer.events)
    events.push(...some)
    truncated ||= !!held.cursor && answer.truncated === true
    const next = said(answer.next_cursor)
    if (!next || next === held.cursor) break
    held.cursor = next
    // An empty page can have a cursor that goes on.
    if (some.length > 0 && some.length < PAGE) break
    if (page === MOST_PAGES - 1) notes.add('There are more events than Flab has read yet.')
  }
  events.sort((a, b) => Date.parse(b.occurred_at ?? '') - Date.parse(a.occurred_at ?? ''))

  const ours = (origin: unknown) => origin === 'mcp' || origin === 'api'
  const waiting = new Set(queued.map((entry) => entry.id as string))
  const named = runners.flatMap((entry) => said(entry.runner.task_id) ?? [])
  // The origin in an event only saves a request. The task's own counts.
  const told = new Set(
    events.flatMap((it) => (!it.origin || ours(it.origin) ? (said(it.task_id) ?? []) : [])),
  )
  const todo = new Set(held.todo)
  // Of one that goes on after it was on hold, only its busy runner tells.
  const busy = new Set(
    runners.flatMap(({ runner }) =>
      (runner.session_turns ?? []).some((turn) => turn.state !== 'idle') ? (runner.id ?? []) : [],
    ),
  )
  const isToRead = (id: string) => {
    if (told.has(id) || todo.has(id)) return true
    const before = Object.hasOwn(held.tasks, id) ? held.tasks[id] : undefined
    if (before === undefined) return true
    if (before === 0) return false
    // What ended doesn't change, unless it is queued once more.
    if (FINAL.includes(before.s ?? '')) return waiting.has(id)
    // It left the queue or came back to it, or it is about to start, which no event says.
    if (before.s === 'suspended' && busy.has(before.r ?? '')) return true
    return truncated || before.s === 'claimed' || (before.s === 'pending') !== waiting.has(id)
  }
  const ids = [...new Set([...waiting, ...named, ...told, ...todo, ...Object.keys(held.tasks)])]
    .filter((id) => !inRuns.has(id))
    .filter(isToRead)
  const read = await Promise.all(
    ids.slice(0, MOST_TASKS).map((id) => get<Task>(`/tasks/${encodeURIComponent(id)}`, [403, 404])),
  )
  held.todo = ids.slice(MOST_TASKS)
  left += held.todo.length
  for (const [at, task] of read.entries()) {
    const id = ids[at] as string
    const before = held.tasks[id] || {}
    const event = events.find((it) => it.task_id === id)
    held.tasks[id] =
      !task || !ours(task.origin) || task.merged_into
        ? 0
        : {
            s: said(task.status),
            p: said(task.parent_task_id),
            r: said(task.runner_id),
            rp: said(task.repository_id),
            pr: task.pr_number ?? undefined,
            i: task.issue_number ?? undefined,
            c: time(task.created_at),
            st: time(task.started_at),
            co: time(task.completed_at),
            su: task.status === 'suspended' ? time(event?.occurred_at) : undefined,
            e: short(task.error?.message),
            a: short(task.result?.body),
            u: web(task.pull_request?.url),
            se: said(task.client_session_id) ?? said(event?.client_session_id),
            t: before.t,
            m: before.m,
            n: before.n,
          }
  }

  const titles = new Map(queued.map((entry) => [entry.id, said(entry.queued?.title)]))
  const names = new Map(runners.map((entry) => [entry.runner.id, said(entry.runner.name)]))
  const tasks = new Map<string, Held>()
  for (const [id, task] of Object.entries(held.tasks)) {
    const isOld = task !== 0 && FINAL.includes(task.s ?? '') && !lately(task.co)
    if (task === 0 || isOld || inRuns.has(id)) {
      // The events aren't read twice, so only what a list still names has to be remembered.
      if (!waiting.has(id) && !named.includes(id)) delete held.tasks[id]
      else held.tasks[id] = 0
      continue
    }
    task.t = titles.get(id) ?? task.t
    task.m = names.get(task.r ?? '') ?? task.m
    task.n = repositories.get(task.rp ?? '') ?? task.n
    tasks.set(id, task)
  }
  const over = [...tasks]
    .filter(([, task]) => FINAL.includes(task.s ?? ''))
    .sort(([, a], [, b]) => Date.parse(b.co ?? '') - Date.parse(a.co ?? ''))
  for (const [id] of over.slice(Math.max(0, MOST_HELD - (tasks.size - over.length)))) {
    tasks.delete(id)
    delete held.tasks[id]
    left++
  }

  // A task and its follow-ups are one line of work, under the first of them that is here.
  const rootOf = (id: string) => {
    const seen = new Set([id])
    let at = id
    for (;;) {
      const parent = tasks.get(at)?.p
      if (!parent || !tasks.has(parent) || seen.has(parent)) return at
      seen.add(parent)
      at = parent
    }
  }
  const lines = new Map<string, [string, Held]>()
  const newest = (task: Held) => Date.parse(task.c ?? '') || 0
  for (const [id, task] of tasks) {
    const root = rootOf(id)
    const before = lines.get(root)
    if (!before || newest(task) > newest(before[1])) lines.set(root, [id, task])
  }
  for (const [root, [id, task]] of lines) {
    const state = stateOf(OF_TASK, task.s)
    const about = task.pr
      ? `Task for pull request #${task.pr}`
      : task.i
        ? `Task for issue #${task.i}`
        : `Task ${root.slice(0, 8)}`
    const reports = []
    if (task.a) reports.push({ what: 'result' as const, text: task.a })
    if (task.u) reports.push({ what: 'pull_request' as const, url: task.u })
    repositoryOf.set(root, task.rp)
    agents.push(
      agent({
        id: root,
        task: id,
        state,
        word: task.s,
        title: task.t ?? task.m ?? about,
        container: task.n,
        started: task.st,
        ended: task.co,
        since: state === 'waiting' ? task.su : undefined,
        why: task.e,
        session: task.se,
        reports: reports.length ? reports : undefined,
      }),
    )
  }

  // Runners whose task nothing names.
  for (const { runner, ...entry } of runners) {
    const task = said(runner.task_id)
    if (!ALIVE.includes(runner.status ?? '')) continue
    // A task that was read says it all, also that it isn't one to show.
    if (task && Object.hasOwn(held.tasks, task)) continue
    const turns = runner.session_turns ?? []
    const busy = turns.some((turn) => turn.state !== 'idle')
    // A task that names it says more, unless the runner works on something else by now.
    const isShown = [...tasks.values()].some(
      (it) => it.r === runner.id && (!FINAL.includes(it.s ?? '') || !busy),
    )
    if (isShown) continue
    const running: State = turns.length === 0 ? 'starting' : busy ? 'working' : 'waiting'
    const states: Record<string, State> = { pending: 'starting', starting: 'starting', running }
    repositoryOf.set(runner.id as string, entry.repository_id ?? undefined)
    agents.push(
      agent({
        id: runner.id as string,
        state: stateOf(states, runner.status),
        word: said(runner.status),
        title: said(runner.name),
        role: 'Runner',
        container: repositories.get(entry.repository_id ?? ''),
        started: time(runner.started_at),
        session: said(runner.client_session_id),
      }),
    )
  }

  /** With the address of its repository, if Forkline said it. Flab never makes one up. */
  const placed = (it: Agent): Agent => {
    const repository = addresses.get(repositoryOf.get(it.id) ?? '')
    return repository ? { ...it, repository } : it
  }

  // What a conversation here started, and no list has: it ended before Flab saw it open, or long ago.
  for (const id of find ?? []) {
    const root = /^[\w-]+$/.test(id) && !inRuns.has(id)
    if (!root || agents.some((it) => it.id === id || it.task === id)) continue
    const task = await get<Task>(`/tasks/${id}`, [403, 404])
    if (task) {
      repositoryOf.set(id, said(task.repository_id))
      yield { agent: placed(ofAsked(id, task)) }
    }
  }
  for (const it of agents.slice(0, MOST)) yield { agent: placed(it) }
  left += Math.max(0, agents.length - MOST)
  if (left > 0) yield count(Math.min(agents.length, MOST) + left)
  for (const text of notes) yield note(text)
  // Too much for Flab only means that the next look reads more again.
  await keep(JSON.stringify({ ...held, roots })).catch(() => {})
})

function ofRun(run: Run, root: string | undefined, unread: string | undefined): Agent {
  const state: State =
    run.state === 'stopped' && (run.stop?.reason ?? run.stop_reason) === 'failed'
      ? 'failed'
      : stateOf(OF_RUN, run.state)
  const report = excerpt(run.final_report?.text)
  return agent({
    id: run.id as string,
    // The id that whoever started it got, by which a map finds it.
    task: root,
    unread,
    state,
    word: run.on_hold ? 'on hold' : said(run.state),
    title: said(run.title),
    role: 'Foreman',
    container: said(run.repository?.full_name),
    started: time(run.created_at),
    ended: time(run.ended_at),
    since: time(run.state_since),
    asks: state === 'asking' ? (said(run.question?.text) ?? said(run.question_excerpt)) : undefined,
    why: said(run.stop?.text),
    seconds: Number.isInteger(run.runner_seconds) ? run.runner_seconds : undefined,
    session: said(run.client_session_id),
    reports: report ? [{ what: 'result', text: report }] : undefined,
  })
}

/** A task that was read by its id, which says itself nothing about a run. */
function ofAsked(id: string, task: Task): Agent {
  const reports: NonNullable<Exclude<Agent['reports'], symbol>> = []
  const answer = short(task.result?.body)
  if (answer) reports.push({ what: 'result', text: answer })
  const url = web(task.pull_request?.url)
  if (url) reports.push({ what: 'pull_request', url })
  return agent({
    id,
    task: said(task.task_id),
    state: stateOf(OF_TASK, task.status),
    word: said(task.status),
    title: `Task ${id.slice(0, 8)}`,
    started: time(task.started_at),
    ended: time(task.completed_at),
    why: short(task.error?.message),
    reports: reports.length ? reports : undefined,
    asked: true,
  })
}

function ofWorker(id: string, run: string, worker: Worker): Agent {
  const reports: NonNullable<Exclude<Agent['reports'], symbol>> = []
  const answer = excerpt(worker.answer_excerpt)
  if (answer) reports.push({ what: 'result', text: answer })
  const url = web(worker.pull_request?.url)
  if (url) {
    reports.push({ what: 'pull_request', url, state: said(worker.pull_request?.state) })
  }
  return agent({
    id,
    parent: run,
    task: said(worker.task_id),
    state: stateOf(OF_TASK, worker.status),
    word: said(worker.status),
    title: said(worker.title),
    role: said(worker.role),
    started: time(worker.started_at),
    ended: time(worker.ended_at),
    why: said(worker.error),
    session: said(worker.client_session_id),
    reports: reports.length ? reports : undefined,
  })
}

const PROBLEMS: Record<number, [string, string]> = {
  401: ['Forkline doesn’t accept the token.', 'Make a new one, and put it into the file.'],
  403: ['Forkline doesn’t allow this.', 'Give the token the scope runners:read.'],
  429: ['Forkline says that it was asked too often.', 'Flab looks again by itself.'],
}

function explain(status: number) {
  const [problem, todo] = PROBLEMS[status] ?? [
    `Forkline answered with the mistake ${status}.`,
    'Look again later.',
  ]
  return new Problem(problem, todo)
}
