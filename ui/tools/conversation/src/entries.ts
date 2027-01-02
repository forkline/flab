import type { Entry, EntryPart, Ref } from '@forkline/flab-tool'
import { type Drawn, draw, type Uses } from './entry.ts'
import type { Folding } from './folding.ts'
import { button, make } from './make.ts'
import { gather, goesOn } from './runs.ts'

/**
 * Entries in one box. For everything that it could skip, the browser looks in each frame whether it
 * is near the visible part. So it skips whole boxes, and looks at the entries only in those that are
 * near. See experiment 40.
 */
const inBox = 20
/** With steps that are one line, which stay together. */
const mostInBox = 200
/** The newest ones, which are there first. */
const atFirst = 50
/** Older entries that are read at once. */
const page = 200
/** Milliseconds of a frame for older entries, so that there is time for everything else. */
const slice = 6
const isFull = (box: Element, end: Element | null, next: Element) =>
  box.childElementCount >= (goesOn(end, next) ? mostInBox : inBox)
const nextFrame = () => new Promise(requestAnimationFrame)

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
  /** Goes to the end again if it was there. */
  stay: () => void,
  /** Hears of each entry that comes while the conversation is shown. */
  came: (entry: Entry) => void,
  /** Hears of each of the newest ones that were there already. */
  read: (entry: Entry) => void,
  folding: Folding,
  /** What stands above the first one. */
  above: HTMLElement,
  /** What stands below the last one. */
  below: HTMLElement,
) {
  const newestOne = uses.arrivals.list(signal)
  const reply = uses.replies(signal)
  const older = make('div')
  const newest = make('div')
  const { view } = uses
  const known = new Map<number, Drawn>()
  let oldest = Number.POSITIVE_INFINITY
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
    oldest = Math.min(oldest, entry.n)
    return drawn.element
  }

  function take(part: EntryPart) {
    const n = 'n' in part ? part.n : part.entry
    const there = known.get(n)
    if ('n' in part) {
      if (there) {
        there.show(part)
        folding.change(part)
        gather(there.element.parentElement)
      } else if (n < oldest && known.size > 0) ahead.set(n, part)
      else {
        const element = add(part)
        append(element)
        folding.add(part, element, 'after')
        came(part)
      }
    } else there?.add(part.add)
  }

  /** Into the last box, or a new one if that is full. */
  function append(element: HTMLElement) {
    let box = newest.lastElementChild
    if (!box || isFull(box, box.lastElementChild, element)) {
      box = make('div', 'box')
      newest.append(box)
    }
    box.append(element)
    gather(box)
  }

  place.setAttribute('aria-busy', 'true')
  const first = await view.entries(ref, { limit: atFirst })
  if (signal.aborted) return
  for (const entry of first.entries) {
    read(entry)
    const element = add(entry)
    append(element)
    folding.add(entry, element, 'after')
  }
  folding.settle(true)
  place.replaceChildren(above, older, newest, below)
  stay()
  const settle = () => {
    folding.settle()
    stay()
  }
  void follow(uses, ref, { after: first.end, signal }, take, settle).catch(fail)

  // The steps that go on into older ones go on in their box.
  let box = (newest.firstElementChild ?? undefined) as HTMLElement | undefined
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
        const entry = waiting.pop() as Entry
        const element = add(entry)
        if (!box || isFull(box, box.firstElementChild, element)) {
          gather(box)
          box = make('div', 'box')
          older.prepend(box)
        }
        box.prepend(element)
        folding.add(entry, element, 'before')
      }
      gather(box)
      folding.settle(true)
      stay()
    }
  }
  place.setAttribute('aria-busy', 'false')

  function fail(error: Error) {
    if (signal.aborted) return
    place.append(make('p', 'problem', `Nothing new arrives here. ${error.message}`))
    stay()
  }
}

/** The entry before or after this one that is in view, also in another box. */
export function neighbour(entry: Element, step: 1 | -1): HTMLElement | undefined {
  const next = step > 0 ? 'nextElementSibling' : 'previousElementSibling'
  const end = step > 0 ? 'firstElementChild' : 'lastElementChild'
  let at: Element | null = entry
  do {
    // Up to the messages themselves, and no further.
    while (at && !at[next]) {
      const parent: Element | null = at.parentElement
      if (!parent || parent.matches('main, .inside')) return
      at = parent
    }
    at = at?.[next] ?? null
    while (at && at.localName !== 'article' && !at.matches('[hidden]')) at = at[end]
  } while (at?.matches('[hidden], .folded, .within, .told, .gone, .over'))
  return (at as HTMLElement | null) ?? undefined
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
  const below = { ...uses, asking: undefined, live: undefined, goes: undefined }
  function add(entry: Entry) {
    const drawn = draw(entry, below)
    newestOne(entry, drawn)
    drawn.show(entry)
    drawn.element.dataset.n = String(entry.n)
    known.set(entry.n, drawn)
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
      older.disabled = true
      const part = await uses.view
        .entries(ref, { agent, before: oldest, limit: atFirst })
        .finally(() => {
          older.disabled = false
        })
      oldest = part.entries[0]?.n
      list.prepend(...part.entries.map(add))
      if (!part.more) older.remove()
    })
    older.className = 'older'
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
