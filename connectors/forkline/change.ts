// What a person does with a foreman on Forkline: answer, write, wake again and cancel. Flab makes the
// request, from `writes` in `extension.yaml`, and sends it once. This says when, and what the answer
// means.

import { type Answer, type Changed, type Press, Problem } from '@forkline/flab-connector'
import {
  type Accepted,
  BLOCKED,
  type Cancelled,
  type Conflict,
  list,
  OF_RUN,
  OF_TASK,
  said,
  stateOf,
  type Turns,
  unreadable,
} from './forkline.ts'

/** So many pages of turns are read to find one. */
const MOST_PAGES = 5

type Get = <T>(path: string, gone?: number[]) => Promise<T | undefined>
type Now = NonNullable<Changed['now']>

export async function changed(
  press: Press,
  send: () => Promise<Answer>,
  get: Get,
): Promise<Changed> {
  const answer = await send().catch(() => {
    throw new Problem('Forkline didn’t answer.')
  })
  const body = await answer.json().catch(() => undefined)
  if (answer.status !== 200) return refused(answer.status, body ?? {})
  if (typeof body !== 'object' || body === null) throw unreadable()
  if (press.what === 'cancel') {
    const { cancelled_workers: stopped } = body as Cancelled
    if (!Array.isArray(stopped)) throw unreadable()
    return { result: 'done', stopped: stopped.filter((id) => said(id)) }
  }
  const { task_id: id, delivered } = body as Accepted
  const task = said(id)
  if (!task) throw unreadable()
  const done: Changed = {
    result: 'done',
    task,
    when: delivered === 'now' ? 'now' : delivered === 'next_turn' ? 'next' : undefined,
  }
  if (press.what !== 'answer') return done
  // Forkline takes the first answer to a question, and says yes to a later one too.
  const used = await wordsOf(press.id, task, get).catch(() => undefined)
  if (used === undefined) {
    return { ...done, reason: 'Flab couldn’t see whether these are the words that Forkline used.' }
  }
  return used.trim() === press.text?.trim()
    ? done
    : {
        result: 'refused',
        reason: 'This question was answered before, with other words. Yours weren’t used.',
        now: { question: null },
      }
}

/** What the person is said to have written in the turn that this task is. */
async function wordsOf(run: string, task: string, get: Get) {
  let cursor = ''
  for (let page = 0; page < MOST_PAGES; page++) {
    const at = `/foreman-runs/${encodeURIComponent(run)}/turns?limit=100${cursor}`
    const answer = await get<Turns>(at)
    const turn = list(answer?.turns).find((it) => it.task_id === task)
    if (turn) return said(turn.owner_text)
    const next = said(answer?.next_cursor)
    if (!next) return undefined
    cursor = `&cursor=${encodeURIComponent(next)}`
  }
  return undefined
}

const REFUSED: Record<number, string> = {
  400: 'Forkline doesn’t take this text.',
  401: 'Forkline doesn’t accept the token. Make a new one, and put it into the file.',
  403: 'The token can only read. Give it the scope runners:write.',
  404: 'Forkline doesn’t know this run any more.',
  429: 'Too many tasks wait for a runner there. Send it again later.',
}

function refused(status: number, conflict: Conflict): Changed {
  if (status !== 409) {
    const reason =
      status === 403 && conflict.code === 'FOREMAN_STEER_REACH'
        ? 'This run works in repositories that the account of the token can’t use.'
        : REFUSED[status]
    if (reason) return { result: 'refused', reason }
    throw new Problem(`Forkline answered with the mistake ${status}.`)
  }
  const { code, message, state, reason, question } = conflict
  const now: Now = {}
  if (said(state)) {
    now.state = stateOf(OF_RUN, state)
    now.word = said(state)
  }
  if (code === 'question_not_open') {
    const id = said(question?.id)
    const text = said(question?.text)
    const options = Array.isArray(question?.options) ? question.options : []
    now.question = id && text ? { id, text, options: options.filter((it) => said(it)) } : null
  }
  if (code === 'workers_changed') {
    // Flab shows no list in which one has no id.
    now.open = list(conflict.open_workers).map((worker) => ({
      id: said(worker.task_id) ?? '',
      title: said(worker.title),
      role: said(worker.role),
      state: stateOf(OF_TASK, worker.status),
      word: said(worker.status),
    }))
    now.also = list(conflict.open_launches ?? []).map((launch) => ({
      id: said(launch.task_id) ?? '',
      title: said(launch.routine_name),
      state: stateOf(OF_TASK, launch.status),
      word: said(launch.status),
    }))
  }
  const why = said(reason)
  const blocked = why && Object.hasOwn(BLOCKED, why) ? BLOCKED[why] : undefined
  return {
    result: 'refused',
    reason: blocked ?? said(message) ?? 'Forkline says that this isn’t possible now.',
    now,
  }
}
