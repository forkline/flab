import type { OnPage } from './spot.ts'

/** A comment on a place in the shown page that waits at the field. */
export interface Mark {
  key: string
  comment: string
}

/** What somebody can do with the conversation beside the page. */
export interface Comments {
  waiting: readonly Mark[]
  /** Gives back why it doesn't work. */
  add(mark: Mark & { title: string; text: string }, page?: OnPage): Promise<string | undefined>
}

/** The card with the script for the page has this as its key. */
export const scriptKey = 'script'
