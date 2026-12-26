/** What tools share: how their things are described, and which actions they have. */
import type { Asker, Published, Ref, SharedRecord } from '@forkline/flab-tool'
import type { AddedAction, AddedKind, Asked, Source } from './api.ts'
import { kindName } from './kinds.ts'
import { visibly } from './visibly.ts'

/** What the tools of the Flab repository add, all together. */
export interface Adds {
  kinds: AddedKind[]
  actions: AddedAction[]
}

/** A kind in a word. One that nobody describes keeps its full name. */
export function titleOfKind(kind: string, { kinds }: Adds) {
  const title = kinds.find(({ name }) => name === kind)?.title
  return title ? visibly(title) : kind.startsWith('flab/') ? kindName(kind) : kind
}

export const actionsOn = (kind: string, { actions }: Adds) =>
  actions.filter(({ on }) => on === kind)

/** The fields for a list: the name of the thing first, and its id if it has none. */
export function rowOf({ ref, data }: SharedRecord, { kinds }: Adds) {
  const row = kinds.find(({ name }) => name === ref.kind)?.row ?? []
  const [name = '', ...rest] = row.map((field) => textOf(data[field]))
  return { name: name || ref.id, rest: rest.filter(Boolean).join(', ') }
}

/** A value as one line of plain text. */
export function textOf(value: unknown) {
  if (value === undefined || value === null) return ''
  return typeof value === 'string' ? value : JSON.stringify(value)
}

const time = new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium', timeStyle: 'short' })
export const when = (at: string) => time.format(new Date(at))

export function whoOf(by: Asker | undefined) {
  if (by?.who === 'tool') return `the tool ${by.claimed_name}`
  if (by?.who === 'person') return 'you, in Flab’s page'
  return by?.who === 'account' ? 'a command or a program of yours' : 'someone unknown'
}

/** How an action went that was asked for. */
export function howOf({ ended }: Asked) {
  if (!ended || ended.result === 'unknown') return 'Nobody knows how it ended.'
  const how = { done: 'Done.', refused: 'Didn’t happen.', failed: 'Didn’t work.' }[ended.result]
  return ended.reason ? `${how} ${visibly(ended.reason)}` : how
}

/**
 * Gives each tool the events that it listens to. Flab only says that there is something new, so this
 * asks for all that came after the last one.
 */
export function createDelivery(published: Source['published']) {
  const listeners = new Set<{ names: string[]; hear(event: Published): void }>()
  /** The last one that was handed out. `undefined` until it's known where to begin. */
  let last: string | null | undefined
  let busy = false
  let again = false

  async function look() {
    if (listeners.size === 0) return
    again = true
    if (busy) return
    busy = true
    try {
      while (again) {
        again = false
        const isFirst = last === undefined
        const news = await published(last)
        if (!isFirst) {
          for (const event of news.events) {
            for (const { names, hear } of [...listeners])
              if (names.includes(event.event)) hear(event)
          }
          // There can be more than fits into one answer.
          if (news.events.length > 0) again = true
        }
        last = news.last
      }
    } catch {
      // The next event or the next connection makes this look again, from the same place.
    } finally {
      busy = false
    }
  }

  return {
    look: () => void look(),
    listen(names: string[], hear: (event: Published) => void) {
      const listener = { names, hear }
      listeners.add(listener)
      // Whoever comes first begins now, and not where someone left an hour ago.
      if (listeners.size === 1 && !busy) last = undefined
      void look()
      return () => void listeners.delete(listener)
    },
  }
}

export const isSameRef = (a: Ref, b: Ref) =>
  a.connection === b.connection && a.kind === b.kind && a.id === b.id

/** The oldest first. As texts, `08.8Z` would come after `08.894Z`. */
export const inOrder = (events: readonly Published[]) =>
  events.toSorted((a, b) => Date.parse(a.at) - Date.parse(b.at))
