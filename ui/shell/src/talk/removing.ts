/** What becomes of a removal that Flab goes on with after its answer, or whose answer got lost. */
import type { How, Removal, Talks } from './source.ts'

const pause = 2_000
/** Flab answers after a minute at the latest, so this isn't a number of questions. */
const longest = 10 * 60_000

/**
 * Asks until it is known. Without `sure`, asking changes nothing that wasn't decided. With `loses`
 * in the answer, or a reason, nothing was decided, and all is still there. Nothing if `isOver` says
 * so, or if Flab hasn't said it after all this time.
 */
export async function becameOf(
  talks: Talks,
  id: string,
  how: How,
  isOver: () => boolean,
): Promise<Removal | { refused: string } | undefined> {
  const end = performance.now() + longest
  while (performance.now() < end) {
    await new Promise((again) => setTimeout(again, pause))
    if (isOver()) return
    const outcome = await talks.remove(id, how)
    if (isOver()) return
    if (outcome.result === 'done' && !outcome.value.going_on) return outcome.value
    if (outcome.result !== 'refused') continue
    // It isn't there to be asked about, or has no copy that could be removed any more.
    const isGone = await (how === 'delete' ? talks.isGone(id) : talks.isWithoutCopy(id))
    if (isGone) return { done: true }
    if (how === 'remove-copy' && isGone === false) return { refused: outcome.reason }
  }
}
