/** What becomes of a removal that Flab goes on with after its answer, or whose answer got lost. */
import type { How, Removal, Talks } from './source.ts'

const pause = 2_000
const longest = 10 * 60_000
/** Flab answers after a minute at the latest, and a look takes no time. */
const longestAnswer = 90_000
const longestLook = 10_000

/** Nothing if it takes longer. What was asked for goes on, and nobody waits for it. */
async function within<T>(answer: Promise<T>, time: number): Promise<T | undefined> {
  let timer: ReturnType<typeof setTimeout> | undefined
  const over = new Promise<undefined>((end) => {
    timer = setTimeout(() => end(undefined), time)
  })
  try {
    return await Promise.race([answer, over])
  } finally {
    clearTimeout(timer)
  }
}

/**
 * Waits until it is known. What wasn't decided has neither `done` nor `going_on`, and all is still
 * there. After all this time, or if `isOver` says so, it is what Flab said last, which can be
 * nothing.
 */
export async function becameOf(
  talks: Talks,
  id: string,
  how: How,
  isOver: () => boolean,
): Promise<Removal | { refused: string } | undefined> {
  const end = performance.now() + longest
  let last: Removal | undefined
  while (performance.now() < end) {
    await new Promise((again) => setTimeout(again, pause))
    if (isOver()) return last
    const now = await (how === 'delete'
      ? deletionOf(talks, id)
      : within(talks.copyRemoval(id), longestLook))
    if (now && ('refused' in now || !now.going_on)) return now
    last = now ?? last
  }
  return last
}

/**
 * Only the answer to the one who asks says whether the engine kept a copy, so a look at the
 * conversation isn't enough. Without `sure`, asking decides nothing. An error ends it: Flab tries
 * again by itself, after longer and longer pauses, and asking would go around them.
 */
async function deletionOf(
  talks: Talks,
  id: string,
): Promise<Removal | { refused: string } | undefined> {
  const outcome = await within(talks.remove(id, 'delete'), longestAnswer)
  if (outcome?.result === 'done') return outcome.value
  if (outcome?.result === 'unknown' && outcome.reason) return { refused: outcome.reason }
  // It isn't there to be asked about.
  if (outcome?.result === 'refused' && (await within(talks.isGone(id), longestLook)))
    return { done: true }
  return undefined
}
