/**
 * A press in a tool opens an address. WebKit opens a window only in what follows from the press, and
 * only a message to the window of the page carries that along, for a bit less than a second, also into
 * timers. So the library of a tool sends a word right before the address, and the first timer after the
 * decision opens it. See `docs/experiments/0095-does-a-press-in-a-tool-open-a-window.md`.
 */

const timers = [0, 50, 150, 300, 600, 900]
/** Room for the last timer. */
const lasts = 850
/** The word and the address take two ways. */
const patience = 100

export function openWindow(href: string) {
  window.open(href, '_blank', 'noopener,noreferrer')
}

export function createPresses() {
  /** The last word, and what is to be opened with it. */
  let last: { at: number; href?: string; go?(href: string): void; isUsed: boolean } | undefined
  let running: ReturnType<typeof setTimeout>[] = []
  let heard = () => {}

  const isFresh = () => last !== undefined && !last.isUsed && performance.now() - last.at < lasts

  function clear() {
    for (const timer of running) clearTimeout(timer)
    running = []
  }

  return {
    came() {
      // One is on its way already, and this is the same press.
      if (last?.href !== undefined && !last.isUsed) return
      clear()
      const mine: typeof last = { at: performance.now(), isUsed: false }
      last = mine
      running = timers.map((after) =>
        setTimeout(() => {
          if (mine.href === undefined || mine.isUsed) return
          mine.isUsed = true
          ;(mine.go ?? openWindow)(mine.href)
        }, after),
      )
      heard()
    },
    /** Waits a moment for the word, if it isn't there. */
    async arrived() {
      if (isFresh()) return
      await new Promise<void>((resolve) => {
        heard = resolve
        setTimeout(resolve, patience)
      })
    },
    /** False if no press can open it any more. `go` is where it opens instead of a window. */
    open(href: string, go?: (href: string) => void) {
      if (!last || !isFresh() || last.href !== undefined) return false
      last.href = href
      if (go) last.go = go
      return true
    },
    close: clear,
  }
}
