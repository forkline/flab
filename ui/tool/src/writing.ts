/**
 * Keeps what somebody is writing in a tool and didn't send yet, as Flab does with its own field: for
 * each conversation, also when they go to another one, close the tool or load the page again.
 */
interface Store {
  get<T>(key: string): Promise<T | undefined>
  set(key: string, value: unknown): Promise<void>
}

/** Flab writes a file for each. A page that is loaded again can lose what was typed in this time. */
const pause = 300

export function writing<Words>(store: Store, name: string) {
  /** What isn't kept yet. */
  const waits = new Map<string, { words: Words | undefined }>()
  const busy = new Set<string>()
  let timer: ReturnType<typeof setTimeout> | undefined

  /** One after the other, so that the last words are those that stay. */
  async function save(key: string) {
    if (busy.has(key)) return
    busy.add(key)
    for (let next = waits.get(key); next; next = waits.get(key)) {
      // Nobody can do anything about it while they write. The words are still in front of them.
      await store.set(key, next.words ?? null).catch(() => {})
      if (waits.get(key) === next) waits.delete(key)
    }
    busy.delete(key)
  }
  function saveAll() {
    clearTimeout(timer)
    timer = undefined
    for (const key of waits.keys()) void save(key)
  }
  for (const type of ['blur', 'pagehide']) addEventListener(type, saveAll)

  const keyOf = (of: string) => `${name} ${of}`
  return {
    async get(of: string): Promise<Words | undefined> {
      const key = keyOf(of)
      const kept = waits.has(key) ? undefined : await store.get<Words | null>(key)
      const next = waits.get(key)
      return next ? next.words : (kept ?? undefined)
    },
    /** Without `words`, nothing is written there any more. */
    set(of: string, words: Words | undefined) {
      waits.set(keyOf(of), { words })
      if (words === undefined) saveAll()
      else timer ??= setTimeout(saveAll, pause)
    },
  }
}
