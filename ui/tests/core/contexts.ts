/** What an engine says of the context and of its commands, for the tests and the pictures. */
import type { Page } from '@playwright/test'
import type { Step } from './bench.ts'
import { menu, strip } from './talking.ts'

const update = (update: object): Step => ({ send: ['session/update', { sessionId: 's1', update }] })

/** A size of 0 is one that it doesn't know. */
export const uses = (used: number, size = 100_000) =>
  update({ sessionUpdate: 'usage_update', used, size })

export interface Offered {
  name: string
  description?: string
}
export const offers = (availableCommands: Offered[]) =>
  update({ sessionUpdate: 'available_commands_update', availableCommands })

/** OpenCode takes this size where it knows none. A script with `busy` says that it is OpenCode. */
export const unsure = (used: number): Step[] => [{ busy: false }, uses(used, 200_000)]

/** The line that comes by itself. */
export const line = (page: Page) => strip(page).getByText(/^The context (is|was) \d+% full/)
export const whatTheyDo = (page: Page) =>
  menu(page).getByRole('button', { name: 'What its commands do' })
