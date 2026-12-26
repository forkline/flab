import type { EntryPart, Ref } from '@forkline/flab-tool'
import { NoReply, Refusal, type Source } from './api.ts'

/** While something works, the core wants to hear at least every 10 seconds that somebody follows. */
const again = 4_000
/**
 * Between two tries if Flab doesn't answer, twice as long each time up to the longest. It is also
 * asked as soon as it is back.
 */
const patience = { first: 2_000, longest: 30_000 }

export interface Followed {
  after: string
  agent?: string | undefined
}

/**
 * Follows what grows. The core says that there is something new, and each follower asks for what
 * comes after the last part that it has. So a lost connection, a new start of the core or an event
 * that never came costs time and no text.
 */
export function createFollowing(news: Source['news']) {
  /** Those that wait, or would see that something is new after their next answer. */
  const all = new Set<{ id: string; wake(): void }>()

  /** Without an id, everyone looks. */
  function wake(id?: string) {
    for (const one of all) if (id === undefined || one.id === id) one.wake()
  }

  /**
   * Reads something of one, and asks again while Flab doesn't answer. Whoever shows what was there
   * before following can't do without it, and nothing else would read it again.
   */
  async function read<T>(id: string, load: () => Promise<T>, signal: AbortSignal): Promise<T> {
    let wait = patience.first
    let resume = () => {}
    const mine = { id, wake: () => resume() }
    const stop = () => resume()
    signal.addEventListener('abort', stop, { once: true })
    all.add(mine)
    try {
      while (true) {
        try {
          return await load()
        } catch (error) {
          if (!(error instanceof NoReply) || signal.aborted) throw error
          await new Promise<void>((resolve) => {
            const timer = setTimeout(resolve, wait)
            resume = () => {
              clearTimeout(timer)
              resolve()
            }
          })
          if (signal.aborted) throw error
          wait = Math.min(wait * 2, patience.longest)
        }
      }
    } finally {
      all.delete(mine)
      signal.removeEventListener('abort', stop)
    }
  }

  /** Ends when the signal aborts, and fails if this can't be followed. */
  async function follow(
    ref: Ref,
    { after, agent }: Followed,
    signal: AbortSignal,
    onParts: (parts: EntryPart[]) => Promise<void>,
  ) {
    let end = after
    let isNew = false
    let wait = patience.first
    let resume = () => {}
    const mine = {
      id: ref.id,
      wake() {
        isNew = true
        resume()
      },
    }
    const pause = (time: number | undefined) =>
      new Promise<void>((resolve) => {
        if (isNew || signal.aborted) return resolve()
        const timer = time === undefined ? undefined : setTimeout(resolve, time)
        resume = () => {
          clearTimeout(timer)
          resolve()
        }
      })
    const stop = () => resume()
    signal.addEventListener('abort', stop, { once: true })
    all.add(mine)
    try {
      while (!signal.aborted) {
        isNew = false
        const answer = await news(ref, { after: end, agent }, signal).catch((error) => {
          const canComeBack =
            error instanceof NoReply ||
            (error instanceof Refusal && (error.status === 401 || error.status >= 500))
          if (signal.aborted || canComeBack) return undefined
          throw error
        })
        if (signal.aborted) return
        if (!answer) {
          await pause(wait)
          wait = Math.min(wait * 2, patience.longest)
          continue
        }
        wait = patience.first
        // Until this is taken, nothing else is asked for. The core puts together what comes.
        if (answer.parts.length) await onParts(answer.parts)
        end = answer.end
        if (!answer.more) await pause(answer.working ? again : undefined)
      }
    } finally {
      all.delete(mine)
      signal.removeEventListener('abort', stop)
    }
  }

  return { wake, follow, read }
}
