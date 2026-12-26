/**
 * The parts of Forkline's answers that `main.ts` and `change.ts` use, as its OpenAPI file describes
 * them, and what its words mean for Flab.
 */
import { type Agent, Problem } from '@forkline/flab-connector'

export type State = Agent['state']

export const OF_RUN: Record<string, State> = {
  working: 'working',
  waiting: 'waiting',
  needs_you: 'asking',
  finished: 'done',
  stopped: 'stopped',
  cancelled: 'stopped',
}
export const OF_TASK: Record<string, State> = {
  pending: 'queued',
  claimed: 'starting',
  running: 'working',
  suspended: 'waiting',
  completed: 'done',
  failed: 'failed',
  cancelled: 'stopped',
}
export const stateOf = (all: Record<string, State>, word: unknown): State =>
  (typeof word === 'string' && Object.hasOwn(all, word) && all[word]) || 'unknown'

/** A text with something in it, or nothing. */
export const said = (value: unknown) =>
  typeof value === 'string' && value.trim() ? value : undefined
export const list = <T>(value: T[] | undefined): T[] => {
  if (!Array.isArray(value)) throw unreadable()
  return value.filter((it) => typeof it === 'object' && it !== null)
}
export const unreadable = () =>
  new Problem('Forkline answered with something that Flab can’t read.', 'Look again later.')

/** Some of these name the session of the agent that started the work, if the service says it. */
export interface Started {
  client_session_id?: string | null
}
export interface Repository {
  id?: string
  full_name?: string
}
/** A run in a list, and with more when it is asked for alone. */
export interface Run extends Started {
  id?: string
  title?: string
  state?: string
  state_since?: string
  created_at?: string
  ended_at?: string | null
  repository?: Repository
  foreman?: { root_task_id?: string } | null
  question_excerpt?: string | null
  stop_reason?: string | null
  stop?: { reason?: string; text?: string } | null
  question?: { text?: string } | null
  on_hold?: boolean
  runner_seconds?: number
  final_report?: { text?: string | null } | null
}
export interface Runs {
  runs: Run[]
  next_cursor?: string | null
}
export interface Worker extends Started {
  task_id?: string
  first_task_id?: string
  title?: string
  role?: string | null
  status?: string
  started_at?: string | null
  ended_at?: string | null
  answer_excerpt?: string | null
  error?: string | null
  pull_request?: { url?: string; state?: string | null } | null
}
export interface Workers {
  workers: Worker[]
  total?: number
}
export interface Task extends Started {
  task_id?: string
  status?: string
  origin?: string
  parent_task_id?: string | null
  merged_into?: string | null
  repository_id?: string | null
  runner_id?: string | null
  issue_number?: number | null
  pr_number?: number | null
  created_at?: string
  started_at?: string | null
  completed_at?: string | null
  error?: { message?: string } | null
  result?: { body?: string; truncated?: boolean } | null
  pull_request?: { url?: string } | null
}
export interface Event extends Started {
  type?: string
  occurred_at?: string
  task_id?: string | null
  origin?: string | null
}
export interface Events {
  events: Event[]
  next_cursor?: string | null
  truncated?: boolean
}
export interface Runner extends Started {
  id?: string
  name?: string
  status?: string
  source?: string
  routine_id?: string | null
  routine_name?: string | null
  foreman?: object | null
  started_at?: string | null
  stopped_at?: string | null
  session_turns?: { state?: string }[] | null
  /** Only if the service says which task it works on. */
  task_id?: string | null
}
/** What an answer, a message or "Wake again" started. */
export interface Accepted {
  task_id?: string
  /** `now` or `next_turn`. */
  delivered?: string
}
export interface Cancelled {
  cancelled_workers?: string[]
}
export interface OpenWorker {
  task_id?: string
  title?: string | null
  role?: string | null
  status?: string
}
/** Of a `409`, and of another refusal as far as it says something. */
export interface Conflict {
  code?: string
  message?: string
  state?: string | null
  /** For `wake_blocked`. */
  reason?: string | null
  question?: { id?: string; text?: string; options?: string[] } | null
  open_workers?: OpenWorker[]
  open_launches?: { task_id?: string; routine_name?: string | null; status?: string }[]
}
export interface Turn {
  task_id?: string
  owner_text?: string | null
  /** Only of the first one. */
  prompt?: string | null
  answer?: string | null
  answer_truncated?: boolean
  asked_question?: { id?: string; text?: string; state?: string } | null
  status?: string
  error?: string | null
  created_at?: string
  ended_at?: string | null
}
export interface Turns {
  turns: Turn[]
  next_cursor?: string | null
}
/** A run that is asked for alone, with what a person can do with it. */
export interface Detail extends Omit<Run, 'question'> {
  question?: {
    id?: string
    text?: string
    options?: string[]
    asked_at?: string
    about?: { title?: string | null; answer_excerpt?: string | null } | null
  } | null
  stop?: { reason?: string; text?: string; detail?: string | null } | null
  actions?: {
    can_answer?: boolean
    can_reply?: boolean
    can_wake?: boolean
    can_cancel?: boolean
    wake_blocked_reason?: string | null
    steer_blocked_reason?: string | null
  }
  open_workers?: OpenWorker[]
  open_launches?: { task_id?: string; routine_name?: string | null; status?: string }[]
  final_report?: {
    text?: string | null
    done?: number
    failed?: number
    cancelled?: number
  } | null
}
export interface TokenNow {
  scopes?: string[]
}

/** Where Forkline gives only a code. */
export const BLOCKED: Record<string, string> = {
  inactive: 'The routine of this run is switched off, so it can’t go on.',
  repository: 'Forkline can’t use the repository of this run any more, so it can’t go on.',
  refused: 'Forkline refuses to let this run go on.',
}
/** A runner or a task that waits for one. */
export interface Entry {
  id?: string
  kind?: string
  repository_id?: string | null
  repository_owner?: string
  repository_name?: string
  repository_url?: string
  foreman?: object | null
  queued?: { title?: string | null } | null
  runner?: Runner | null
}
export interface Entries {
  entries: Entry[]
  has_more?: boolean
}
