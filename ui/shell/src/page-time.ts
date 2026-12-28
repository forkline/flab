/**
 * How much of its time Flab's page doesn't get. Where a tool shares the process of the page, one that
 * works all the time and pauses for a moment still answers, and nobody can do anything any more. So
 * the page looks how late its own beats come.
 */

/** Milliseconds between two beats. */
export const beatOfPage = 100
/** One long stop, such as of a computer that slept, isn't the work of a tool. */
const mostOfOne = 1_500
/**
 * So much more has the page to wait than it runs, until it says so. A slow computer has to stay below
 * it while a tool opens: see `docs/experiments/0092-was-it-pressed-in-the-preview.md`.
 */
export const mostWaiting = 5_000

export function createPageTime() {
  let last: number | undefined
  let waiting = 0
  return {
    /** Whether the page waited for most of the time, for several seconds. */
    beat(now: number) {
      const passed = last === undefined ? beatOfPage : now - last
      last = now
      const late = Math.min(passed - beatOfPage, mostOfOne)
      waiting = Math.max(0, waiting + late - beatOfPage)
      return waiting > mostWaiting
    },
    /** Begins anew, such as when the page was hidden. A browser holds its beats back then. */
    forget() {
      last = undefined
      waiting = 0
    },
    get waiting() {
      return waiting
    },
  }
}
