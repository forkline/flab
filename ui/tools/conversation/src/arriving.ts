import type { Entry } from '@forkline/flab-tool'
import type { Drawn } from './entry.ts'

/**
 * Which answer can still get more: the newest one of an agent, while its conversation works. An
 * entry itself doesn't say that it is complete.
 */
export function arrivals() {
  /** Unknown until the conversation was read. */
  let head: { working: boolean; turn?: number } | undefined
  /** The latest turn of a message that is here. It can be before the head. */
  let asked = 0
  const lists = new Set<{ newest?: Drawn; n: number }>()
  const goesOn = () => !head || head.working || asked > (head.turn ?? asked)
  const tell = () => {
    for (const { newest } of lists) newest?.arriving?.(goesOn())
  }
  return {
    /** Whether the turn of the newest message goes on, as far as anybody knows. */
    goesOn,
    /** What the conversation says about itself now. */
    head(working: boolean, turn: number | undefined) {
      head = { working, turn }
      tell()
    },
    /** For the entries of one agent. Call what it gives back before an entry is shown. */
    list(signal: AbortSignal) {
      const list: { newest?: Drawn; n: number } = { n: -1 }
      lists.add(list)
      signal.addEventListener('abort', () => lists.delete(list))
      return (entry: Entry, drawn: Drawn) => {
        if (entry.type === 'message') asked = Math.max(asked, entry.turn)
        if (entry.n > list.n) {
          list.newest?.arriving?.(false)
          list.newest = drawn
          list.n = entry.n
        }
        tell()
      }
    },
  }
}
