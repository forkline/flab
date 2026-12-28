/** Where Setup leads outside of its own page. */
import type { SetUp } from '../talk/set-up.ts'

export interface Actions {
  /** Opens a workspace. */
  goTo(id: string): void
  /** A conversation in your Flab repository, with Flab's words in the field, not sent. */
  askAgent(what: SetUp, product?: string): void
  /** The form for a new workspace. Missing where none can be made. */
  newWorkspace?: (() => void) | undefined
  /** The end of the day, which starts at a time. Missing where there is none. */
  endOfDay?: (() => void) | undefined
}
