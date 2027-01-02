/**
 * Which conversations wait for the person, for what, and in which order. See
 * `docs/decisions/0019-today.md#the-queue-one-after-the-other`. The core has the same rules in
 * `queue.rs`, and both run `crates/flab-core/tests/queue-cases.json`.
 */
import type { ConversationSummary } from './model.ts'
import { readWhen } from './when.ts'

/** Why one is in the queue. The first of them comes first. */
export const queueReasons = ['pinned', 'asks', 'stopped', 'back'] as const
export type QueueReason = (typeof queueReasons)[number]

export const queueWords: Record<QueueReason, string> = {
  pinned: 'Pinned by you',
  asks: 'It asks and can’t go on',
  stopped: 'It stopped half way',
  back: 'It came back',
}

/** What a list or a query says of it. */
export type QueueFacts = Partial<
  Pick<
    ConversationSummary,
    'state' | 'held' | 'failed' | 'answered' | 'closing' | 'mark' | 'since' | 'changed' | 'started'
  >
>

/** What the person did with it. Only Flab's own page knows, and it tells no tool. */
export interface QueueDid {
  /** Anything after it is new. */
  done?: { seen: number }
  /** Put off until a moment, or until something new happens, whichever is first. */
  later?: { seen: number; until?: string }
  /** Since when. */
  pinned?: string
  /** When they last had it on the screen. */
  opened?: string | undefined
}

export interface Queued<T> {
  one: T
  reason: QueueReason
  /** Since when it waits, in milliseconds since 1970. */
  since: number
}

/** After a week, what stopped or came back is only old. What waits for an answer never is. */
const recently = 7 * 86_400_000

/** Those that wait for the person, the next one first. */
export function queue<T extends QueueFacts>(
  all: readonly T[],
  did: (one: T) => QueueDid | undefined,
  now: number,
): Queued<T>[] {
  const found = all.flatMap((one) => placeOf(one, did(one) ?? {}, now) ?? [])
  return found
    .toSorted(
      (a, b) =>
        queueReasons.indexOf(a.reason) - queueReasons.indexOf(b.reason) || a.order - b.order,
    )
    .map(({ order: _, ...rest }) => rest)
}

function placeOf<T extends QueueFacts>(one: T, did: QueueDid, now: number) {
  const { state, held, closing, mark = 0 } = one
  if (closing || !state || (state === 'working' && held === undefined)) return
  if (did.done && did.done.seen >= mark) return
  let since = timeOf(one.since ?? one.changed ?? one.started)
  if (did.later && did.later.seen >= mark) {
    const until = did.later.until && timeOf(did.later.until)
    if (!until || until > now) return
    // It waits again since the moment that the person chose.
    since = until
  }
  if (did.pinned) return { one, reason: 'pinned' as const, since, order: timeOf(did.pinned) }
  const reason = reasonOf(one)
  if (!reason) return
  const asks = state === 'asking' || held !== undefined
  // Looking at it doesn't make an interrupted one go on.
  const isSeen = state !== 'interrupted' && !!did.opened && timeOf(did.opened) >= since
  if (!asks && (isSeen || now - since >= recently)) return
  return { one, reason, since, order: since }
}

function reasonOf({ state, held, failed, answered }: QueueFacts): QueueReason | undefined {
  if (state === 'asking') return 'asks'
  if (held !== undefined || state === 'interrupted' || failed !== undefined) return 'stopped'
  return answered ? 'back' : undefined
}

const timeOf = (text: string | undefined) => readWhen(text)?.start ?? 0
