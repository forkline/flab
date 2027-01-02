/**
 * Calls `saw` with `true` when what is in `element` comes onto the screen, and with `false` when it
 * leaves it, so that what arrived while the person looked counts as seen. Returns what ends it.
 */
export function whileSeen(element: Element, saw: (isOn: boolean) => void) {
  let isShown = false
  let wasOn = false
  const look = () => {
    const isOn = isShown && document.visibilityState === 'visible'
    if (isOn === wasOn) return
    wasOn = isOn
    saw(isOn)
  }
  const observer = new IntersectionObserver((entries) => {
    isShown = entries.at(-1)?.isIntersecting ?? false
    look()
  })
  observer.observe(element)
  document.addEventListener('visibilitychange', look)
  return () => {
    observer.disconnect()
    document.removeEventListener('visibilitychange', look)
    isShown = false
    look()
  }
}

/** Under which name the page keeps when each conversation was last on the screen. */
const place = ['flab/opened', 'conversations'] as const
/** When a person looked at what they marked as not read. */
const never = new Date(0).toISOString()
/** So many are kept. */
export const mostOpened = 500

/** When the person last had each conversation on the screen, as ISO times by its id. */
export type Opened = Record<string, string>

/** What the list of conversations knows about where the person looked. */
export interface Looked {
  /** For one that is on the screen now, it is the time before that. */
  opened: Opened
  /** Since when each of those is on the screen that are there now. */
  on: Opened
  /** Since when all are kept. Missing if none was left out. */
  since?: string | undefined
}

interface Kept {
  load(tool: string, key: string): Promise<string | null>
  save(tool: string, key: string, json: string): Promise<void>
}

/** Keeps when each conversation was last on the screen. `changed` runs after each time. */
export function createOpened(kept: Kept, changed: () => void) {
  /** Those on the screen now. Two panels can show the same one. */
  const looks = new Map<
    string,
    { panels: number; began: string; before?: string | undefined; unread?: boolean }
  >()
  /** One after the other, so that none overwrites what another one added. */
  let turn = Promise.resolve()

  async function read(): Promise<Opened> {
    const json = await kept.load(...place).catch(() => null)
    return json === null ? {} : JSON.parse(json)
  }

  /**
   * Something came to one that is on the screen. A page that is reloaded doesn't say that it leaves,
   * so it is kept at once that this was seen.
   */
  function still(id: string) {
    const look = looks.get(id)
    if (!look || look.unread) return
    turn = turn
      .then(() => keep(id, new Date().toISOString()))
      .catch(() => {})
      .then(changed)
  }

  async function keep(id: string, at: string, all?: Opened) {
    const newest = Object.entries({ ...(all ?? (await read())), [id]: at }).sort(([, a], [, b]) =>
      b.localeCompare(a),
    )
    await kept.save(...place, JSON.stringify(Object.fromEntries(newest.slice(0, mostOpened))))
  }

  function saw(id: string, isOn: boolean) {
    const at = new Date().toISOString()
    const look = looks.get(id)
    const isNew = isOn && !look
    if (look) look.panels += isOn ? 1 : -1
    else if (isOn) looks.set(id, { panels: 1, began: at })
    if (look?.panels === 0) looks.delete(id)
    turn = turn
      .then(async () => {
        const all = await read()
        const now = looks.get(id)
        if (isNew && now?.began === at) now.before = all[id]
        // They said that they haven't read it, while they had it open. So leaving it says nothing.
        if (!isOn && look?.unread) return
        await keep(id, at, all)
      })
      // Then it shows as not opened, which only shows it once more.
      .catch(() => {})
      .then(changed)
  }

  /** As if nobody had looked at it yet, also if it is on the screen: until it is opened again. */
  function unread(id: string) {
    const look = looks.get(id)
    if (look) look.unread = true
    turn = turn
      .then(async () => {
        if (look) look.before = never
        await kept.save(...place, JSON.stringify({ ...(await read()), [id]: never }))
      })
      .catch(() => {})
      .then(changed)
  }

  async function looked(): Promise<Looked> {
    await turn
    const opened = await read()
    // Before the one on the screen is taken out below.
    const times = Object.values(opened).sort()
    const since = times.length < mostOpened ? undefined : times[0]
    const on: Opened = {}
    for (const [id, { began, before }] of looks) {
      on[id] = began
      if (before === undefined) delete opened[id]
      else opened[id] = before
    }
    return { opened, on, since }
  }

  return { read, saw, still, unread, looked }
}
