import type { Entry, EntryPart, Ref } from '@forkline/flab-tool'
import { type Drawn, draw, type Uses } from './entry.ts'
import { button, make } from './make.ts'

/**
 * Entries in one box. For everything that it could skip, the browser looks in each frame whether it
 * is near the visible part. So it skips whole boxes, and looks at the entries only in those that are
 * near. See experiment 40.
 */
const inBox = 20
/** The newest ones, which are there first. */
const atFirst = 50
/** Older entries that are read at once. */
const page = 200
/** Milliseconds of a frame for older entries, so that there is time for everything else. */
const slice = 6
/** Milliseconds without scrolling before a diff opens. */
const still = 150

const hasChanges = (entry: Entry) => 'changes' in entry && Boolean(entry.changes?.length)
const nextFrame = () => new Promise(requestAnimationFrame)

/** Where the page is, which `main.ts` knows. */
export interface Scroll {
  isAtEnd(): boolean
  /** Goes to the end again if it was there. */
  stay(): void
}

/** Calls `show` with everything new, once for each frame however many pieces came. */
async function follow(
  uses: Uses,
  ref: Ref<'flab/conversation'>,
  options: { after: string; agent?: string; signal: AbortSignal },
  show: (part: EntryPart) => void,
  after: () => void,
) {
  await uses.view.follow(ref, options, async (parts) => {
    await nextFrame()
    if (options.signal.aborted) return
    for (const part of parts) show(part)
    after()
  })
}

/** The entries of the main agent: the newest at once, and the older ones in small steps. */
export async function showAll(
  place: HTMLElement,
  ref: Ref<'flab/conversation'>,
  uses: Uses,
  signal: AbortSignal,
  scroll: Scroll,
) {
  const newestOne = uses.arrivals.list(signal)
  const reply = uses.replies(signal)
  const older = make('div')
  const newest = make('div')
  const { view } = uses
  const known = new Map<number, Drawn>()
  let oldest = Number.POSITIVE_INFINITY
  /** Those with short diffs that aren't open yet, the newest last. */
  const diffs: Drawn[] = []
  /** Changes of entries that aren't drawn yet. */
  const ahead = new Map<number, Entry>()

  function add(given: Entry) {
    const entry = ahead.get(given.n) ?? given
    const drawn = draw(entry, uses)
    newestOne(entry, drawn)
    reply(entry, drawn)
    drawn.show(entry)
    // So that `main.ts` can go to the one that a search found.
    drawn.element.dataset.n = String(entry.n)
    known.set(entry.n, drawn)
    if (hasChanges(entry)) {
      if (entry.n < oldest) diffs.unshift(drawn)
      else diffs.push(drawn)
    }
    oldest = Math.min(oldest, entry.n)
    return drawn.element
  }

  function take(part: EntryPart) {
    const n = 'n' in part ? part.n : part.entry
    const there = known.get(n)
    if ('n' in part) {
      if (there) {
        there.show(part)
        if (hasChanges(part)) diffs.push(there)
      } else if (n < oldest && known.size > 0) ahead.set(n, part)
      else append(add(part))
    } else there?.add(part.add)
  }

  /** Into the last box, or a new one if that is full. */
  function append(element: HTMLElement) {
    let box = newest.lastElementChild
    if (!box || box.childElementCount >= inBox) {
      box = make('div', 'box')
      newest.append(box)
    }
    box.append(element)
  }

  place.setAttribute('aria-busy', 'true')
  const first = await view.entries(ref, { limit: atFirst })
  if (signal.aborted) return
  for (const entry of first.entries) append(add(entry))
  place.replaceChildren(older, newest)
  scroll.stay()
  void follow(uses, ref, { after: first.end, signal }, take, () => scroll.stay()).catch(fail)
  void openDiffs(place, () => diffs.pop(), scroll, signal)

  let box: HTMLElement | undefined
  let { more } = first
  while (more && !signal.aborted) {
    const part = await view.entries(ref, { before: oldest, limit: page })
    const waiting = part.entries
    more = part.more && waiting.length > 0
    while (waiting.length > 0) {
      await nextFrame()
      if (signal.aborted) return
      const end = performance.now() + slice
      while (waiting.length > 0 && performance.now() < end) {
        if (!box || box.childElementCount >= inBox) {
          box = make('div', 'box')
          older.prepend(box)
        }
        box.prepend(add(waiting.pop() as Entry))
      }
      scroll.stay()
    }
  }
  place.setAttribute('aria-busy', 'false')

  function fail(error: Error) {
    if (signal.aborted) return
    place.append(make('p', 'problem', `Nothing new arrives here. ${error.message}`))
    scroll.stay()
  }
}

/** The entry before or after this one, also in another box. */
export function neighbour(entry: Element, step: 1 | -1): HTMLElement | undefined {
  const next = step > 0 ? 'nextElementSibling' : 'previousElementSibling'
  const end = step > 0 ? 'firstElementChild' : 'lastElementChild'
  let at: Element | null = entry
  // Up to the messages themselves, and no further.
  while (at && !at[next]) {
    const parent: Element | null = at.parentElement
    if (!parent || parent.matches('main, .inside')) return
    at = parent
  }
  at = at?.[next] ?? null
  while (at && at.localName !== 'article') at = at[end]
  return (at as HTMLElement) ?? undefined
}

/** The entry in the middle of what is visible. */
export function inTheMiddle(place: HTMLElement): HTMLElement | undefined {
  const { x, y, width, height } = place.getBoundingClientRect()
  for (const part of [0.5, 0.4, 0.6, 0.25, 0.75]) {
    const there = document.elementFromPoint(x + width / 2, y + height * part)
    const entry = there?.closest<HTMLElement>('main > div article')
    if (entry) return entry
  }
}

/**
 * Opens the short diffs of what was there already, while nothing else happens. Then the browser's
 * search finds them too. What isn't near is skipped, so this lays out nothing.
 */
async function openDiffs(
  place: HTMLElement,
  next: () => Drawn | undefined,
  scroll: Scroll,
  signal: AbortSignal,
) {
  let scrolled = 0
  const onScroll = () => {
    scrolled = performance.now()
  }
  place.addEventListener('scroll', onScroll, { passive: true, signal })
  const pause = (time: number) => new Promise((resolve) => setTimeout(resolve, time))
  /** Until nothing else happens. WebKitGTK can't say when that is, so there it's a short wait. */
  const idle = () =>
    'requestIdleCallback' in window
      ? new Promise((resolve) => requestIdleCallback(resolve, { timeout: 1_000 }))
      : pause(20)

  /**
   * What somebody reads doesn't move. At the end, the last line stays where it is, and what the
   * browser skips isn't near. Asking where it is would lay it out.
   */
  const mayGrow = (entry: HTMLElement) =>
    scroll.isAtEnd() || !entry.checkVisibility({ contentVisibilityAuto: true })

  while (!signal.aborted) {
    if (performance.now() - scrolled < still) {
      await pause(still)
      continue
    }
    const drawn = next()
    if (!drawn) {
      await pause(300)
      continue
    }
    await idle()
    if (!mayGrow(drawn.element)) continue
    await drawn.prepare?.()
    scroll.stay()
  }
}

/** Those of an agent below the main one, inside its line. */
export async function showAgent(
  place: HTMLElement,
  ref: Ref<'flab/conversation'>,
  agent: string,
  uses: Uses,
  signal: AbortSignal,
) {
  const known = new Map<number, Drawn>()
  const newestOne = uses.arrivals.list(signal)
  // Only the conversation itself can be answered.
  const below = { ...uses, asking: undefined, live: undefined }
  function add(entry: Entry) {
    const drawn = draw(entry, below)
    newestOne(entry, drawn)
    drawn.show(entry)
    known.set(entry.n, drawn)
    void drawn.prepare?.()
    return drawn.element
  }
  try {
    const first = await uses.view.entries(ref, { agent, limit: atFirst })
    if (signal.aborted) return
    const list = make('div')
    list.append(...first.entries.map(add))
    place.replaceChildren(list)
    if (first.entries.length === 0) place.prepend(make('p', 'small quiet', 'Nothing yet.'))
    let oldest = first.entries[0]?.n
    const older = button('Show older ones', async () => {
      const part = await uses.view.entries(ref, { agent, before: oldest, limit: atFirst })
      oldest = part.entries[0]?.n
      list.prepend(...part.entries.map(add))
      if (!part.more) older.remove()
    })
    if (first.more) place.prepend(older)
    await follow(
      uses,
      ref,
      { after: first.end, agent, signal },
      (part) => {
        const there = known.get('n' in part ? part.n : part.entry)
        if (!('n' in part)) there?.add(part.add)
        else if (there) there.show(part)
        else {
          place.querySelector(':scope > p')?.remove()
          list.append(add(part))
        }
      },
      () => {},
    )
  } catch (error) {
    if (!signal.aborted)
      place.append(make('p', 'problem', `It can’t be read. ${(error as Error).message}`))
  }
}
