/**
 * What the oldest WebKitGTK that the desktop app runs with, 2.42, doesn't have yet, so that the
 * rest of Flab can call it. A browser that has one of these keeps its own. See
 * `docs/experiments/0086-what-the-oldest-webkitgtk-lacks.md`.
 *
 * It's a function and not only an import, because the core leaves out a file of this library of
 * which nothing is used.
 */
export function fillIn() {
  // Tests load the library where there is no page, and nothing is missing there.
  if (typeof Element === 'undefined') return

  // Since 2.44. Before it, the browser skips nothing, so what has a box can be seen.
  Element.prototype.checkVisibility ??= function (this: Element) {
    return this.getClientRects().length > 0
  }

  // Since 2.44.
  AbortSignal.any ??= (signals) => {
    const one = new AbortController()
    for (const signal of signals) {
      if (signal.aborted) {
        one.abort(signal.reason)
        break
      }
      // Once one has aborted, it listens to none any more.
      signal.addEventListener('abort', () => one.abort(signal.reason), { signal: one.signal })
    }
    return one.signal
  }

  // Since 2.44.
  Map.groupBy ??= <K, T>(items: Iterable<T>, keyOf: (item: T, index: number) => K) => {
    const groups = new Map<K, T[]>()
    let index = 0
    for (const item of items) {
      const key = keyOf(item, index++)
      const group = groups.get(key)
      if (group) group.push(item)
      else groups.set(key, [item])
    }
    return groups
  }

  // Since 2.46.
  URL.parse ??= (url, base) => (URL.canParse(url, base) ? new URL(url, base) : null)
}
