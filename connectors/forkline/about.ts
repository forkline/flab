// What a person sees of one foreman before they press anything: its conversation, its open question,
// what is open and what they may do. Of anything else, such as a worker, its answer. It only reads.
//
// A turn that has ended doesn't change, so full pages of them are held and not read again.

import { type Entry, type Line, note, type Open, type Talk } from '@forkline/flab-connector'
import {
  BLOCKED,
  type Detail,
  list,
  OF_RUN,
  OF_TASK,
  type OpenWorker,
  type Runner,
  said,
  stateOf,
  type Task,
  type TokenNow,
  type Turn,
  type Turns,
  unreadable,
  type Worker,
  type Workers,
} from './forkline.ts'

export type Get = <T>(path: string, gone?: number[]) => Promise<T | undefined>

/** As many pages as one look reads. The next look goes on. */
const MOST_PAGES = 10
/** What Flab holds is at most this long, or the oldest turns are left out. */
const MOST_HELD = 400_000
const ONGOING = ['pending', 'claimed', 'running', 'suspended']

const time = (value: unknown) =>
  typeof value === 'string' && /(Z|[+-]\d\d:\d\d)$/.test(value) && !Number.isNaN(Date.parse(value))
    ? value
    : undefined
const web = (value: unknown) =>
  typeof value === 'string' && /^https?:\/\/[^/\s\\][^\s\\]*$/.test(value) ? value : undefined
const whole = (value: unknown) =>
  typeof value === 'number' && Number.isInteger(value) && value >= 0 ? value : undefined

/** The turns that are final and fill whole pages, and where the next page begins. */
interface Held {
  turns: Turn[]
  cursor?: string
  /** Older ones were left out. */
  cut?: boolean
}

function held(kept: string | undefined): Held {
  try {
    const it = JSON.parse(kept ?? '')
    return Array.isArray(it.turns) ? it : { turns: [] }
  } catch {
    return { turns: [] }
  }
}

/** Its question can still be answered, or it still works. */
const isFinal = (turn: Turn) =>
  !ONGOING.includes(turn.status ?? '') && turn.asked_question?.state !== 'open'

async function turnsOf(run: string, get: Get, before: Held) {
  let { cursor } = before
  const kept = [...before.turns]
  const last: Turn[] = []
  let isHolding = true
  let isMore = false
  for (let page = 0; page < MOST_PAGES; page++) {
    const from = cursor ? `&cursor=${encodeURIComponent(cursor)}` : ''
    const answer = await get<Turns>(`/foreman-runs/${run}/turns?limit=100${from}`)
    const some = list(answer?.turns)
    const next = said(answer?.next_cursor)
    // A page that is full and has ended is held, and the next look begins after it.
    if (isHolding && next && next !== cursor && some.every(isFinal)) {
      kept.push(...some)
      before.cursor = next
    } else {
      isHolding = false
      last.push(...some)
    }
    if (!next || next === cursor) break
    cursor = next
    isMore = page === MOST_PAGES - 1
  }
  before.turns = kept
  return { all: [...kept, ...last], isMore }
}

/** `open` is the question that the run asks now. A turn can be behind it, so only that one is open. */
function entriesOfTurn(turn: Turn, open?: Detail['question']): Entry[] {
  const task = said(turn.task_id)
  const at = time(turn.created_at)
  if (!task || !at) return []
  const ended = time(turn.ended_at) ?? at
  const out: Entry[] = []
  const prompt = said(turn.prompt)
  if (prompt) out.push({ key: `p:${task}`, at, type: 'note', title: 'Its task', text: prompt })
  const words = said(turn.owner_text)
  if (words) out.push({ key: `m:${task}`, at, type: 'message', task, text: words })
  const answer = said(turn.answer)
  if (answer) {
    const cut = turn.answer_truncated === true
    out.push({ key: `a:${task}`, at: ended, type: 'answer', text: answer, cut })
  }
  const error = said(turn.error)
  if (error) out.push({ key: `e:${task}`, at: ended, type: 'report', what: 'error', text: error })
  const question = turn.asked_question
  const id = said(question?.id)
  if (id && id !== said(open?.id) && said(question?.text)) {
    const state = question?.state === 'open' ? 'replaced' : said(question?.state)
    out.push({ key: `q:${id}`, at: ended, type: 'question', text: question?.text, state })
  }
  return out
}

/** A worker, and what Forkline says about its work. */
function entriesOfWorker(worker: Worker, since: string): Entry[] {
  const first = said(worker.first_task_id) ?? said(worker.task_id)
  if (!first) return []
  const at = time(worker.started_at) ?? since
  const ended = time(worker.ended_at) ?? at
  const out: Entry[] = [
    {
      key: `w:${first}`,
      at,
      type: 'worker',
      id: said(worker.task_id) ?? first,
      title: said(worker.title),
      agent: stateOf(OF_TASK, worker.status),
    },
  ]
  // The key puts it right after its worker.
  const report = (what: 'result' | 'pull_request' | 'error', more: Partial<Entry>) =>
    out.push({ key: `w:${first}:${what}`, at: ended, type: 'report', what, ...more })
  const title = said(worker.title)
  const url = web(worker.pull_request?.url)
  if (url) {
    report('pull_request', { url, state: said(worker.pull_request?.state), title })
  }
  const answer = said(worker.answer_excerpt)
  if (answer && worker.status === 'completed') report('result', { text: answer, title })
  const error = said(worker.error)
  if (error) report('error', { text: error, title })
  return out
}

const open = (worker: OpenWorker): Open => ({
  id: said(worker.task_id) ?? '',
  title: said(worker.title),
  role: said(worker.role),
  state: stateOf(OF_TASK, worker.status),
  word: said(worker.status),
})

const REACH =
  'This run works in repositories that the account of the token can’t use, so Flab can’t send there.'

/** What can be done now, and why the rest can't, as Forkline says it. */
function ways(run: Detail) {
  const actions = run.actions ?? {}
  const can: NonNullable<Exclude<Talk['can'], symbol>> = []
  const cannot: Partial<Record<'answer' | 'reply' | 'wake' | 'cancel', string>> = {}
  const steer = actions.steer_blocked_reason ? REACH : undefined
  const is = (what: 'answer' | 'reply' | 'wake' | 'cancel', may?: boolean, why?: string) => {
    if (may) can.push(what)
    else if (why) cannot[what] = why
  }
  if (said(run.question?.id)) is('answer', actions.can_answer, steer)
  const final = run.state === 'cancelled' ? 'It was cancelled, and that is final.' : steer
  is('reply', actions.can_reply, final)
  if (run.state === 'stopped') {
    const why = said(actions.wake_blocked_reason)
    const blocked = why && Object.hasOwn(BLOCKED, why) ? BLOCKED[why] : why && said(run.stop?.text)
    is('wake', actions.can_wake, steer ?? blocked)
  }
  is('cancel', actions.can_cancel)
  return { can, cannot }
}

/** Only the sentence for a token that can't change anything, as Forkline says what it can. */
async function tokenOf(get: Get) {
  const now = await get<TokenNow>('/me/api-tokens/current', [401, 403, 404])
  if (!Array.isArray(now?.scopes) || now.scopes.includes('runners:write')) return undefined
  return 'The token can only read. To send from here, make one with the scope runners:write and put it into the file that the connection names.'
}

async function* aboutRun(run: Detail, id: string, get: Get, before: Held): AsyncGenerator<Line> {
  const at = encodeURIComponent(run.id as string)
  const [{ all, isMore }, workers, token] = await Promise.all([
    turnsOf(at, get, before),
    get<Workers>(`/foreman-runs/${at}/workers?limit=200`, [403, 404]),
    tokenOf(get),
  ])
  const state =
    run.state === 'stopped' && run.stop?.reason === 'failed' ? 'failed' : stateOf(OF_RUN, run.state)
  const question = run.question
  const asked = said(question?.id) && said(question?.text)
  yield {
    talk: {
      what: 'foreman',
      state,
      word: said(run.state),
      title: said(run.title),
      container: said(run.repository?.full_name),
      since: time(run.state_since),
      why: said(run.stop?.text) ?? said(run.stop?.detail),
      hold: run.on_hold
        ? 'On hold: it waits for runner time, so nothing moves until there is some.'
        : undefined,
      seconds: whole(run.runner_seconds),
      question: asked
        ? {
            id: question?.id as string,
            text: question?.text as string,
            options: (question?.options ?? []).filter((it) => said(it)),
            about: question?.about
              ? {
                  title: said(question.about.title),
                  text: said(question.about.answer_excerpt),
                }
              : undefined,
          }
        : null,
      open: list(run.open_workers ?? []).map(open),
      also: list(run.open_launches ?? []).map((launch) => ({
        id: said(launch.task_id) ?? '',
        title: said(launch.routine_name),
        state: stateOf(OF_TASK, launch.status),
        word: said(launch.status),
      })),
      ...ways(run),
      token,
    },
  }
  for (const turn of all) {
    for (const entry of entriesOfTurn(turn, asked ? question : undefined)) yield { entry }
  }
  if (asked) {
    // In the same words as where it is answered, with whom it is about.
    const worker = said(question?.about?.title)
    const text = worker ? `${question?.text} (about ${worker})` : question?.text
    const at = time(question?.asked_at) ?? time(run.state_since) ?? new Date().toISOString()
    yield { entry: { key: `q:${question?.id}`, at, type: 'question', text, state: 'open' } }
  }
  const since = time(run.state_since) ?? new Date().toISOString()
  for (const worker of list(workers?.workers ?? [])) {
    for (const entry of entriesOfWorker(worker, since)) yield { entry }
  }
  const report = run.final_report
  const ended = time(run.ended_at)
  if (report && ended) {
    const counts = `${report.done ?? 0} done, ${report.failed ?? 0} failed, ${report.cancelled ?? 0} cancelled`
    yield { entry: { key: `f:${id}`, at: ended, type: 'report', what: 'result', text: counts } }
  }
  if (isMore) yield note('There are more turns than Flab has read yet.')
}

async function* aboutTask(task: Task): AsyncGenerator<Line> {
  const at = time(task.completed_at) ?? time(task.started_at) ?? time(task.created_at)
  if (!at) throw unreadable()
  yield {
    talk: {
      what: task.origin === 'foreman' ? 'worker' : 'task',
      state: stateOf(OF_TASK, task.status),
      word: said(task.status),
      why: said(task.error?.message),
      since: at,
    },
  }
  const body = said(task.result?.body)
  if (body) {
    const cut = task.result?.truncated === true
    yield { entry: { key: 'answer', at, type: 'answer', text: body, cut } }
  }
  const url = web(task.pull_request?.url)
  if (url) yield { entry: { key: 'pr', at, type: 'report', what: 'pull_request', url } }
  const error = said(task.error?.message)
  if (error) yield { entry: { key: 'error', at, type: 'report', what: 'error', text: error } }
}

/** Of a runner Flab knows only that it is there, and how it stands. */
function* aboutRunner(runner: Runner): Generator<Line> {
  const turns = runner.session_turns ?? []
  const busy = turns.some((turn) => turn.state !== 'idle')
  const now = turns.length === 0 ? 'starting' : busy ? 'working' : 'waiting'
  const states: Record<string, typeof now | 'failed' | 'stopped'> = {
    pending: 'starting',
    starting: 'starting',
    running: now,
    stopped: 'stopped',
    failed: 'failed',
  }
  yield {
    talk: {
      what: 'task',
      state: stateOf(states, runner.status),
      word: said(runner.status),
      title: said(runner.name),
      since: time(runner.stopped_at) ?? time(runner.started_at),
    },
  }
  yield note('This is a runner. Flab can’t read what is said on it, only Forkline shows that.')
}

/** The one with this id is a run, or else a task, or else a runner. */
export async function* about(
  id: string,
  get: Get,
  kept: string | undefined,
  keep: (text: string) => Promise<void>,
): AsyncGenerator<Line> {
  const at = encodeURIComponent(id)
  const run = await get<Detail>(`/foreman-runs/${at}`, [404])
  if (!run) {
    const task = await get<Task>(`/tasks/${at}`, [403, 404])
    if (!task) {
      const runner = await get<Runner>(`/runners/${at}`, [403, 404])
      if (runner) yield* aboutRunner(runner)
      else yield note('Forkline doesn’t know this any more, or doesn’t show it to this token.')
      return
    }
    yield* aboutTask(task)
    return
  }
  const before = held(kept)
  yield* aboutRun(run, id, get, before)
  let text = JSON.stringify(before)
  while (text.length > MOST_HELD && before.turns.length > 0) {
    before.turns = before.turns.slice(100)
    before.cut = true
    text = JSON.stringify(before)
  }
  if (before.cut) yield note('Older turns aren’t here. Forkline has them.')
  // Too much for Flab only means that the next look reads more again.
  await keep(text).catch(() => {})
}
