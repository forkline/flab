// The routines of Forkline, as its public documentation and OpenAPI file describe them: what starts
// each one, and what its starts of the last 7 days left, which is as long as Forkline keeps them. It
// only reads them, with GET, and needs the scope `routines:read`.
//
// A start says only what Forkline says. A task that ended isn't a success: what counts is what it
// posted, and what became of a pull request is for the Git host to say.

import { type Automation, note, type Start } from '@forkline/flab-connector'
import { list, said } from './forkline.ts'

type Get = <T>(path: string, gone?: number[]) => Promise<T | undefined>

interface Routine {
  id?: string
  name?: string
  status?: string
  spec?: {
    on?: {
      events?: unknown
      schedule?: { cron?: unknown; timezone?: unknown; at?: unknown }
      webhook?: unknown
    }
    repositories?: { include?: unknown }
  } | null
  last_run?: { created_at?: string } | null
  compile_error?: string | null
  paused_reason?: object | null
  stopped_on?: { issues?: number; pull_requests?: number } | null
}
interface Run {
  created_at?: string
  outcome?: string
  reason?: string
  repository?: { full_name?: string } | null
  task?: { id?: string; status?: string; merged_into_task_id?: string | null } | null
  foreman_run?: { state?: string } | null
}
interface Task {
  id?: string
  status?: string
  posted?: boolean | null
  posted_kind?: string | null
  posted_url?: string | null
  not_posted_reason?: string | null
  error_message?: string | null
  post_error?: string | null
  repository_url?: string
}

/** Forkline documents no page for one routine, so the link leads to the app. */
const APP = 'https://app.forkline.dev'
/** Each routine that started lately is two more requests. */
const MOST_ROUTINES = 20
const MOST_PAGE = 50
/** As many starts as Flab keeps of each. */
const MOST_STARTS = 10
const DAYS = 7
/** For so long, a token that lacks the scope isn't tried again. */
const AGAIN = 10 * 60 * 1000
/** The starts, and not those that a filter of the routine set aside or that came twice. */
const STARTS = 'task_created,skipped_active,limited,run_limit,errors'
const NOT_STARTED = [
  'skipped_active',
  'concurrency_limited',
  'run_limit',
  'credit_exhausted',
  'fan_out_refused',
  'dropped_overload',
]
const WRONG = ['template_error', 'condition_error', 'error']
const KINDS = ['pull_request', 'comment', 'review', 'commit']
const NO_SCOPE =
  'The token lacks the scope routines:read, so Forkline’s routines aren’t here. Give the token that scope.'

const web = (value: unknown) =>
  typeof value === 'string' && /^https?:\/\/[^/\s\\][^\s\\]*$/.test(value) ? value : undefined
const time = (value: unknown) =>
  typeof value === 'string' && /(Z|[+-]\d\d:\d\d)$/.test(value) && !Number.isNaN(Date.parse(value))
    ? value
    : undefined
const texts = (value: unknown) => (Array.isArray(value) ? value.flatMap((it) => said(it) ?? []) : [])

function startsWhen(on: NonNullable<NonNullable<Routine['spec']>['on']> | undefined) {
  const events = texts(on?.events)
  if (events.length) return `On ${events.join(', ')}`
  const cron = said(on?.schedule?.cron)
  if (cron) return `Schedule ${cron} (${said(on?.schedule?.timezone) ?? 'UTC'})`
  const at = said(on?.schedule?.at)
  if (at) return `Once, at ${at}`
  return on?.webhook ? 'A call of its webhook' : undefined
}

/** Forkline names repositories without their host, so this is only words. */
function covers(include: unknown) {
  if (include === 'all') return 'All repositories of the account'
  if (!Array.isArray(include)) return undefined
  const names = include.map((one) => said((one as { name?: unknown } | null)?.name))
  return names.every(Boolean)
    ? `${names.join(', ')} (Forkline names no host)`
    : `${include.length} chosen repositories`
}

function noteOn(it: Routine) {
  if (said(it.compile_error)) {
    return 'It doesn’t run: Forkline can’t compile its definition.'
  }
  if (it.paused_reason) return 'Forkline paused it: a repository of it is restricted.'
  const pulls = it.stopped_on?.pull_requests ?? 0
  const issues = it.stopped_on?.issues ?? 0
  const all = [
    pulls && `${pulls} pull request${pulls === 1 ? '' : 's'}`,
    issues && `${issues} issue${issues === 1 ? '' : 's'}`,
  ].filter(Boolean)
  return all.length ? `Paused on ${all.join(' and ')}.` : undefined
}

/** What came of a start whose task there is. Without an outcome, nothing is claimed. */
function ofTask(status: string | undefined, task: Task | undefined): Partial<Start> {
  const url = web(task?.posted_url)
  const what = said(task?.posted_kind)
  const left =
    task?.posted === true
      ? [{ url, what: KINDS.includes(what ?? '') ? (what as 'commit') : undefined }]
      : undefined
  const why = said(task?.error_message) ?? said(task?.post_error)
  if (status === 'failed' || (task?.posted === false && said(task.post_error))) {
    return { outcome: 'failed', why, word: status, left }
  }
  if (left) return { outcome: 'left', word: status, left }
  if (status === 'completed' && task?.posted === false) {
    return { outcome: 'nothing', word: status, why: said(task.not_posted_reason) }
  }
  return { word: status }
}

function startOf(run: Run, tasks: Map<string, Task>): Start | undefined {
  const at = time(run.created_at)
  if (!at) return undefined
  const outcome = said(run.outcome)
  const why = said(run.reason)
  if (outcome && NOT_STARTED.includes(outcome)) {
    return { at, outcome: 'skipped', word: outcome, why }
  }
  if (outcome && WRONG.includes(outcome)) return { at, outcome: 'failed', word: outcome, why }
  if (outcome !== 'task_created') return { at, word: outcome }
  // One that waited behind another was answered by that one's turn.
  const id = said(run.task?.merged_into_task_id) ?? said(run.task?.id)
  const task = tasks.get(id ?? '')
  const status = said(task?.status) ?? said(run.task?.status) ?? said(run.foreman_run?.state)
  return { at, ...ofTask(status, task), repository: web(task?.repository_url) }
}

const lastRun = (it: Routine) => Date.parse(it.last_run?.created_at ?? '') || 0

export async function* routines(
  get: Get,
  kept: string | undefined,
  keep: (text: string) => Promise<void>,
) {
  let refused = 0
  try {
    refused = Number(JSON.parse(kept ?? '').refused) || 0
  } catch {}
  if (Date.now() - refused < AGAIN) {
    yield note(NO_SCOPE)
    await keep(kept as string).catch(() => {})
    return
  }
  const answer = await get<{ routines?: Routine[] }>('/routines', [403])
  if (!answer) {
    yield note(NO_SCOPE)
    await keep(JSON.stringify({ refused: Date.now() })).catch(() => {})
    return
  }
  const all = list(answer.routines)
    .filter((it) => said(it.id))
    .sort(
      (a, b) =>
        Number(b.status === 'published') - Number(a.status === 'published') ||
        lastRun(b) - lastRun(a),
    )
  if (all.length > MOST_ROUTINES) {
    yield note(
      `Forkline has ${all.length} routines. Flab reads ${MOST_ROUTINES}: the published ones with the newest starts first.`,
    )
  }
  const read = await Promise.all(
    all.slice(0, MOST_ROUTINES).map(async (it) => {
      // Nothing of one that didn't start in the days that Forkline keeps.
      const isQuiet = Date.now() - lastRun(it) > (DAYS + 1) * 24 * 60 * 60 * 1000
      const at = `/routines/${encodeURIComponent(it.id as string)}`
      const [runs, tasks] = isQuiet
        ? [{ runs: [] }, { tasks: [] }]
        : await Promise.all([
            get<{ runs?: Run[]; next_cursor?: string | null }>(
              `${at}/runs?days=${DAYS}&limit=${MOST_PAGE}&outcome=${STARTS}`,
              [403, 404],
            ),
            get<{ tasks?: Task[] }>(`${at}/tasks?days=${DAYS}&limit=${MOST_PAGE}`, [403, 404]),
          ])
      return { it, runs, tasks }
    }),
  )
  for (const { it, runs, tasks } of read) {
    const byId = new Map((tasks ? list(tasks.tasks ?? []) : []).map((task) => [task.id ?? '', task]))
    const starts = (runs ? list(runs.runs ?? []) : []).flatMap((run) => startOf(run, byId) ?? [])
    const cut = (runs as { next_cursor?: string | null } | undefined)?.next_cursor
    const automation: Automation = {
      id: it.id as string,
      title: said(it.name) ?? 'A routine without a name',
      url: APP,
      word: said(it.status),
      on:
        it.status === 'published'
          ? true
          : it.status === 'draft' || it.status === 'disabled'
            ? false
            : undefined,
      when: startsWhen(it.spec?.on),
      covers: covers(it.spec?.repositories?.include),
      note: !runs
        ? 'Forkline doesn’t show its starts to this token.'
        : cut
          ? `More than ${MOST_PAGE} starts in ${DAYS} days: Flab read the newest ${MOST_PAGE}.`
          : noteOn(it),
      days: DAYS,
      starts: starts.slice(0, MOST_STARTS),
      more: Math.max(0, starts.length - MOST_STARTS) || undefined,
    }
    yield {
      automation: Object.fromEntries(
        Object.entries(automation).filter(([, value]) => value !== undefined),
      ) as unknown as Automation,
    }
  }
}
