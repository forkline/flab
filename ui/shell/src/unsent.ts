/**
 * What a person typed into one of Flab's forms and didn't send. It stays in this browser, also when
 * the window is closed, so nothing has to ask before it closes. The conversations keep their own, in
 * `talk/drafts.svelte.ts`.
 */

/** `none` stands for nothing typed. */
export function unsent<T extends string | object>(place: string, none: T): T {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(place) ?? 'null')
    if (kept === null || typeof kept !== typeof none) return none
    return typeof none === 'object' ? { ...none, ...(kept as T & object) } : (kept as T)
  } catch {
    return none
  }
}

export function keepUnsent<T extends string | object>(place: string, typed: T, none: T) {
  const json = JSON.stringify(typed)
  try {
    if (json === JSON.stringify(none)) localStorage.removeItem(place)
    else localStorage.setItem(place, json)
  } catch {
    // The browser doesn't keep it, such as with a full storage. It is still in the form.
  }
}
