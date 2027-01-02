/** What is said of the list of tasks that an agent keeps. */
import type { Task } from '@forkline/flab-tool'

export interface TaskList {
  entries: Task[]
  /** How many of the agent’s list aren’t in `entries`. */
  left_out?: number
}

/** How far it is: those that are completed, of those that weren’t cancelled. */
export function howFar({ entries }: TaskList): { done: number; of: number } {
  const done = entries.filter(({ status }) => status === 'completed').length
  return { done, of: entries.filter(({ status }) => status !== 'cancelled').length }
}

export type Sign = 'todo' | 'doing' | 'done' | 'cancelled' | 'other'

const known: Record<string, { sign: Sign; words: string }> = {
  pending: { sign: 'todo', words: 'To do' },
  in_progress: { sign: 'doing', words: 'In progress' },
  completed: { sign: 'done', words: 'Done' },
  cancelled: { sign: 'cancelled', words: 'Cancelled' },
}

/** The sign of a task and its words. A status that Flab doesn’t know is said as the engine says it. */
export function statusOf(status: string): { sign: Sign; words: string } {
  const one = Object.hasOwn(known, status) ? known[status] : undefined
  return one ?? { sign: 'other', words: status || 'No status' }
}
