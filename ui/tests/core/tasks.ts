/** What an engine says of its list of tasks, for the tests and the pictures. */
import type { Page } from '@playwright/test'
import type { Step } from './bench.ts'
import { press, strip } from './talking.ts'

export type Task = [text: string, status: string]

/** As ACP's `plan`, which has the whole list each time. */
export const plans = (...tasks: Task[]): Step => ({
  send: [
    'session/update',
    {
      sessionId: 's1',
      update: {
        sessionUpdate: 'plan',
        entries: tasks.map(([content, status]) => ({ content, status, priority: 'medium' })),
      },
    },
  ],
})

export const few: Task[] = [
  ['Read how a total is rounded', 'completed'],
  ['Round once, at the end', 'in_progress'],
  ['Write a test for it', 'pending'],
  ['Ask the bank how it rounds', 'cancelled'],
]

/** More than the open list shows at once. */
export const many: Task[] = [
  ...few,
  [`Look at every place that adds money up, ${'and say what it does '.repeat(8)}`, 'pending'],
  ['A_name_without_a_space_that_is_longer_than_a_narrow_window_has_room_for', 'pending'],
  ...Array.from({ length: 20 }, (_, at): Task => [`Check file ${at + 1}`, 'pending']),
]

export const tasksButton = (page: Page) => press(page, /^Tasks: /)
export const tasksList = (page: Page) =>
  strip(page).getByRole('dialog', { name: 'The agent’s tasks' })
/** What a screen reader hears. */
export const heard = (page: Page) =>
  strip(page).getByRole('status').filter({ hasText: 'The agent has a list of tasks.' })
