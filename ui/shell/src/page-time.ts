/**
 * How much of its time Flab's page doesn't get. Where a tool shares the process of the page, one that
 * works all the time and pauses for a moment still answers, and nobody can do anything any more. So
 * the page looks how late its own beats come.
 */

/** Milliseconds between two beats. */
export const beatOfPage = 100
/** What this looks back at. */
const lately = 30_000
/**
 * The page had clearly less than half of that time for itself, until it says so. A person feels that,
 * and a computer that is only slow for a moment stays below it.
 */
const mostWaited = lately * 0.55
/**
 * One stop alone counts as less than that, such as that of a computer that slept for hours. Two of
 * them, with little between them, are enough.
 */
const longestStop = 10_000

export function createPageTime() {
  let last: number | undefined
  let beats: { passed: number; late: number }[] = []
  let time = 0
  let waited = 0
  return {
    /** Whether the page waited for clearly more than half of the last 30 seconds. */
    beat(now: number) {
      const passed = Math.min(last === undefined ? 0 : now - last, longestStop)
      const late = Math.max(0, passed - beatOfPage)
      last = now
      beats.push({ passed, late })
      time += passed
      waited += late
      while (beats[0] && time - beats[0].passed >= lately) {
        time -= beats[0].passed
        waited -= beats[0].late
        beats.shift()
      }
      return waited > mostWaited
    },
    /** Begins anew, such as when the page was hidden. A browser holds its beats back then. */
    forget() {
      last = undefined
      beats = []
      time = waited = 0
    },
  }
}
