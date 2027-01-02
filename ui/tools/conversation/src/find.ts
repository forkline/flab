/**
 * Finds words in the conversation that is shown: in every entry of it, also in a step that is folded,
 * in a thought that nobody opened and in what another agent did. Going to one opens what it is in, and
 * "Escape" leaves the page as it was before. See `docs/decisions/0061-a-conversation.md`.
 */
import type { Entry, View } from '@forkline/flab-tool'
import { fills } from './entry.ts'
import type { Folding } from './folding.ts'
import { button, make, setText } from './make.ts'
import { openRun } from './runs.ts'

/** It has the keyboard, and nobody went to it with a key. So no line is around it until the next one. */
function quietly(main: HTMLElement) {
  main.style.outline = 'none'
  const over = () => main.style.removeProperty('outline')
  for (const type of ['keydown', 'blur']) main.addEventListener(type, over, { once: true })
}

/** What is searched. Spaces and letters are as in a search of all conversations. */
interface Folded {
  text: string
  /** Where each sign of it was before, if that isn't the same place. */
  from?: number[]
}

const more = /[\u0080-\uffff]/

/** Without capitals and accents, as Flab's search of all conversations has it. */
export function foldWords(text: string): Folded {
  if (!more.test(text)) return { text: text.toLowerCase().replace(/\s/g, ' ') }
  let folded = ''
  const from: number[] = []
  let at = 0
  for (const sign of text) {
    const plain = sign.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().replace(/\s/g, ' ')
    for (let n = 0; n < plain.length; n++) from.push(at)
    folded += plain
    at += sign.length
  }
  return { text: folded, from }
}

/** Where the words are, one after the other. */
export function placesOf(text: string, words: string): number[] {
  const places: number[] = []
  if (!words) return places
  for (let at = text.indexOf(words); at !== -1; at = text.indexOf(words, at + words.length))
    places.push(at)
  return places
}

/** What nobody sees, and what only Flab's own buttons say. */
const isLeftOut = (element: Element) =>
  element.matches(
    '[hidden], [aria-hidden=true], .step > .state, .inside, .flab-keep, .flab-now, .keep, .link',
  )
const inLine = new Set('A B BDI CODE DEL EM I KBD MARK S SPAN STRONG SUB SUP'.split(' '))
/** Words that go over this aren't together. Nobody types it. */
const gap = '\u0001'

interface Words {
  text: string
  nodes: { node: Text; at: number }[]
}

/** The words of an entry as somebody reads them, with the place of each. */
function wordsOf(entry: Element): Words {
  const nodes: Words['nodes'] = []
  const parts: string[] = []
  let length = 0
  const add = (text: string) => {
    parts.push(text)
    length += text.length
  }
  const walk = (place: Node) => {
    for (let node = place.firstChild; node; node = node.nextSibling) {
      if (node instanceof Text) {
        nodes.push({ node, at: length })
        add(node.data)
      } else if (node instanceof Element && !isLeftOut(node)) {
        const isOwn = !inLine.has(node.tagName)
        if (isOwn) add(gap)
        walk(node)
        if (isOwn) add(gap)
      }
    }
  }
  walk(entry)
  return { text: parts.join(''), nodes }
}

/** The words of an entry that isn't drawn. */
function wordsFrom(entry: Entry): string {
  switch (entry.type) {
    case 'message':
    case 'answer':
    case 'thought':
      return entry.text
    case 'tool':
      return [
        entry.command ?? entry.path ?? entry.title,
        entry.output,
        ...(entry.changes ?? []).map(({ path }) => path),
      ]
        .filter(Boolean)
        .join(gap)
    case 'agent':
    case 'permission':
      return entry.title ?? ''
    default:
      return ''
  }
}

interface Hit {
  /** The entry of the main agent that it is in. */
  place: HTMLElement
  /** The entries in it that lead to one of another agent, from outside to inside. */
  path: number[]
  /** It is the first, second, … one there. */
  nth: number
}

const isSame = (a: Hit, b: Hit) =>
  a.place === b.place && a.nth === b.nth && a.path.join() === b.path.join()

/** What an agent below the main one did, as far as it was read. */
interface Inside {
  entries: { n: number; text: string; agent?: string }[]
  isDone: boolean
  /** When it was read. */
  time: number
}

export interface Findable {
  talk: HTMLElement
  main: HTMLElement
  folding(): Folding | undefined
  /** What another agent did, before one of its entries. */
  inside(agent: string, before?: number): ReturnType<View['entries']>
  /** Says how to get back to what one sees now. */
  leave(): () => void
  /** The person is done finding, and goes on writing. */
  done(): void
  /** From now on, what comes at the end doesn't move the page. */
  stand(): void
  /** What one sees, from above. */
  inView(): Set<HTMLElement>
}

/** Milliseconds of a frame for searching. */
const slice = 8
/** More of them in one entry aren't marked, but counted. */
const mostMarks = 2_000
const pause = () => new Promise((done) => setTimeout(done))

const up = 'm6 15 6-6 6 6'
const down = 'm6 9 6 6 6-6'
const close = 'M6 6l12 12M18 6 6 18'
function icon(label: string, path: string, onclick: () => void) {
  const made = button('', onclick)
  made.setAttribute('aria-label', label)
  made.title = label
  made.innerHTML = `<svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="${path}"/></svg>`
  return made
}

export function finder(on: Findable) {
  const { talk, main } = on
  // It takes no room of its own, so that nothing moves when it comes.
  const element = make('search')
  element.id = 'find'
  element.hidden = true
  const input = make('input')
  input.type = 'text'
  input.placeholder = 'Find in this conversation'
  input.setAttribute('aria-label', 'Find in this conversation')
  input.autocomplete = 'off'
  input.spellcheck = false
  const says = make('output', 'small quiet')
  const bar = make('div')
  bar.append(
    input,
    says,
    icon('The one before', up, () => step(-1)),
    icon('The next one', down, () => step(1)),
    icon('Close', close, () => {
      end(false)
      on.done()
    }),
  )
  element.append(bar)
  main.before(element)

  /** The words of each entry, until it changes. */
  let known = new WeakMap<Element, string>()
  let insides = new Map<string, Inside>()
  let hits: Hit[] = []
  let now = -1
  let asked = 0
  let isReading = false
  let problem = ''
  let goBack: (() => void) | undefined
  /** Closes again what was opened for the one that one is at. */
  let undo: (() => void)[] = []
  /** The entry that one is at, also one of another agent. */
  let at: HTMLElement | undefined
  /** And the one of the main agent that it is in. */
  let opened: HTMLElement | undefined
  let later: ReturnType<typeof setTimeout> | undefined
  /** Each time that one goes somewhere, so that an earlier way ends. */
  let goes = 0

  const words = () => foldWords(input.value.trim()).text
  const entries = () => main.querySelectorAll<HTMLElement>('main > div > .box > article[data-n]')

  function forget(records: MutationRecord[]) {
    for (const { target } of records) {
      const at = target instanceof Element ? target : target.parentElement
      const entry = at?.closest('main > div > .box > article')
      if (entry) known.delete(entry)
    }
  }
  const changes = new MutationObserver((records) => {
    forget(records)
    // Something new comes with each word of an answer.
    later ??= setTimeout(() => {
      later = undefined
      void search(true)
    }, 250)
  })

  function textOf(entry: HTMLElement) {
    const before = known.get(entry)
    if (before !== undefined) return before
    // A thought is only drawn when somebody opens it. Drawing it is nothing new.
    forget(changes.takeRecords())
    fills.get(entry)?.()
    changes.takeRecords()
    const { text } = foldWords(wordsOf(entry).text)
    known.set(entry, text)
    return text
  }

  /** What another agent did. It is read again as long as that one works. */
  async function insideOf(agent: string, works: boolean) {
    const before = insides.get(agent)
    const time = performance.now()
    if (before && (before.isDone || (works && time - before.time < 3_000))) return before
    const read: Inside = { entries: [], isDone: !works, time }
    for (let oldest: number | undefined, more = true; more; ) {
      const part = await on.inside(agent, oldest)
      read.entries.unshift(
        ...part.entries.map((entry) => ({
          n: entry.n,
          text: foldWords(wordsFrom(entry)).text,
          ...(entry.type === 'agent' && { agent: entry.id }),
        })),
      )
      oldest = part.entries[0]?.n
      more = part.more && oldest !== undefined
    }
    insides.set(agent, read)
    return read
  }

  async function search(isAgain = false) {
    const mine = ++asked
    const wanted = words()
    if (element.hidden) return
    const found: Hit[] = []
    const before = hits[now]
    isReading = wanted !== ''
    problem = ''
    const isOver = () => mine !== asked
    const addAll = (text: string, place: HTMLElement, path: number[]) => {
      const many = placesOf(text, wanted).length
      for (let nth = 0; nth < many; nth++) found.push({ place, path, nth })
    }
    async function addInside(agent: string, place: HTMLElement, path: number[], works: boolean) {
      const inside = await insideOf(agent, works)
      for (const { n, text, agent: below } of inside.entries) {
        if (isOver()) return
        addAll(text, place, [...path, n])
        // One that started itself again would have no end.
        if (below && path.length < 5) await addInside(below, place, [...path, n], works)
      }
    }
    if (wanted) {
      let until = performance.now() + slice
      for (const entry of entries()) {
        if (performance.now() > until) {
          await pause()
          if (isOver()) return
          until = performance.now() + slice
        }
        addAll(textOf(entry), entry, [])
        const { agent } = entry.dataset
        if (!agent) continue
        try {
          await addInside(agent, entry, [], entry.matches('.works, .asks'))
        } catch {
          problem = 'not all of it can be read'
        }
        if (isOver()) return
      }
    }
    hits = found
    isReading = false
    const same = before ? found.findIndex((one) => isSame(one, before)) : -1
    // While more is read or comes, one stays at the one that one sees.
    if (isAgain && same >= 0) {
      now = same
      mark()
      if (at?.isConnected) markNow(rangesOf(at)[hits[now]?.nth ?? 0])
      return show()
    }
    now = same >= 0 ? same : nearest(before?.place)
    mark()
    show()
    if (now >= 0) await go()
    else closeAgain()
  }

  /** The next one from where one is, or the last one before it. */
  function nearest(from: Element | undefined) {
    const place = from?.isConnected ? from : start
    if (!place?.isConnected) return hits.length - 1
    const next = hits.findIndex(
      (one) =>
        one.place === place ||
        (place.compareDocumentPosition(one.place) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0,
    )
    return next >= 0 ? next : hits.length - 1
  }
  /** What one saw when it began. */
  let start: Element | undefined

  function step(by: 1 | -1) {
    if (hits.length === 0) return
    now = (now + by + hits.length) % hits.length
    show()
    void go()
  }

  function show() {
    const isPartly = main.getAttribute('aria-busy') === 'true'
    const count =
      hits.length === 0
        ? isPartly || isReading
          ? 'Searches…'
          : 'Nothing found'
        : `${now + 1} of ${hits.length.toLocaleString('en-US')}${isPartly ? ', searches…' : ''}`
    setText(says, words() ? [count, problem].filter(Boolean).join(', ') : '')
    element.classList.toggle('none', hits.length === 0)
  }

  // Marks

  /** They are made for what is near the screen. */
  const near = new IntersectionObserver(
    (seen) => {
      for (const { isIntersecting, target } of seen) if (isIntersecting) markIn(target)
    },
    { root: main, rootMargin: '400px 0px' },
  )
  const canMark = 'highlights' in CSS
  function mark() {
    near.disconnect()
    if (!canMark) return
    CSS.highlights.delete('found')
    CSS.highlights.delete('found-now')
    for (const place of new Set(hits.map(({ place }) => place))) near.observe(place)
  }
  function rangesOf(entry: Element, most = Number.POSITIVE_INFINITY) {
    const wanted = words()
    const { text, nodes } = wordsOf(entry)
    const folded = foldWords(text)
    const before = (place: number) => (folded.from ? (folded.from[place] ?? text.length) : place)
    let index = 0
    /** They come in their order, so it goes on from the last one. */
    const spot = (place: number, isEnd: boolean): [Text, number] => {
      while (index + 1 < nodes.length) {
        const next = nodes[index + 1] as Words['nodes'][number]
        if (isEnd ? next.at >= place : next.at > place) break
        index++
      }
      const { node, at } = nodes[index] as Words['nodes'][number]
      return [node, Math.min(Math.max(place - at, 0), node.data.length)]
    }
    return placesOf(folded.text, wanted)
      .slice(0, most)
      .map((place) => {
        const [startContainer, startOffset] = spot(before(place), false)
        const [endContainer, endOffset] = spot(before(place + wanted.length - 1) + 1, true)
        return { startContainer, startOffset, endContainer, endOffset }
      })
  }
  function markIn(entry: Element) {
    near.unobserve(entry)
    if (!canMark || element.hidden || !words()) return
    let all = CSS.highlights.get('found')
    if (!all) {
      all = new Highlight()
      CSS.highlights.set('found', all)
    }
    for (const range of rangesOf(entry, mostMarks)) all.add(new StaticRange(range))
  }

  function markNow(range: StaticRangeInit | undefined) {
    if (!canMark || !range) return
    const one = new Highlight(new StaticRange(range))
    one.priority = 1
    CSS.highlights.set('found-now', one)
  }

  // Going there

  function closeAgain() {
    opened = undefined
    for (const again of undo.reverse()) again()
    undo = []
  }

  const open = (details: HTMLDetailsElement) => {
    if (details.open) return
    details.open = true
    undo.push(() => {
      details.open = false
    })
  }

  /** Opens all that this is in. */
  function opens(place: Element) {
    for (let one: Element | null = place; one && one !== main; one = one.parentElement) {
      if (one instanceof HTMLDetailsElement) open(one)
    }
  }

  /** An entry of another agent, once it is there. */
  async function entryIn(place: HTMLElement, n: number, mayGo: () => boolean) {
    const details = place.querySelector<HTMLDetailsElement>(':scope > details')
    if (!details) return
    open(details)
    const end = performance.now() + 20_000
    while (mayGo() && performance.now() < end) {
      const inside = details.querySelector(':scope > .inside')
      const entry = inside?.querySelector<HTMLElement>(
        `:scope > div > article[data-n="${CSS.escape(String(n))}"]`,
      )
      if (entry) return entry
      const older = inside?.querySelector<HTMLButtonElement>(':scope > button.older:not(:disabled)')
      older?.click()
      await new Promise((done) => setTimeout(done, 30))
    }
  }

  async function go() {
    const mine = ++goes
    const hit = hits[now]
    if (!hit) return
    const isHere = () => mine === goes && !element.hidden
    on.stand()
    // Going on in the same step leaves it open.
    if (opened !== hit.place) closeAgain()
    opened = hit.place
    let entry = hit.place
    const again = on.folding()?.reveal(entry)
    if (again) undo.push(again)
    // Steps that stand one after the other can be in one line.
    const apart = openRun(entry)
    if (apart) undo.push(apart)
    for (const n of hit.path) {
      const inside = await entryIn(entry, n, isHere)
      if (!isHere()) return
      if (!inside) return
      entry = inside
    }
    fills.get(entry)?.()
    // What is drawn can have fewer of them than what was written.
    const ranges = rangesOf(entry)
    const found = ranges[Math.min(hit.nth, ranges.length - 1)]
    if (!found) {
      entry.scrollIntoView({ block: 'center' })
      return
    }
    opens(found.startContainer.parentElement as Element)
    const range = document.createRange()
    range.setStart(found.startContainer, found.startOffset)
    range.setEnd(found.endContainer, found.endOffset)
    at = entry
    if (hit.path.length > 0) markIn(entry)
    markNow(found)
    // What was skipped above it gets its real height only now.
    for (let times = 0; times < 3; times++) {
      if (!isHere()) return
      bring(range)
      await new Promise(requestAnimationFrame)
    }
  }

  /** Scrolls everything that it is in, until it can be seen. */
  function bring(range: Range) {
    for (
      let at = range.startContainer.parentElement;
      at && main.contains(at);
      at = at.parentElement
    ) {
      const isHigh = at.scrollHeight > at.clientHeight + 1
      const isWide = at.scrollWidth > at.clientWidth + 1
      if (!isHigh && !isWide) continue
      const box = at.getBoundingClientRect()
      const own = range.getBoundingClientRect()
      // The bar is over the first lines.
      const above = at === main ? 64 : 4
      if (isHigh && (own.top < box.top + above || own.bottom > box.bottom - 12))
        at.scrollTop += own.top - box.top - at.clientHeight * 0.4
      if (isWide && at !== main && (own.left < box.left || own.right > box.right))
        at.scrollLeft += own.left - box.left - at.clientWidth * 0.3
    }
  }

  function begin() {
    const chosen = getSelection()
    const passage = chosen && main.contains(chosen.anchorNode) ? String(chosen).trim() : ''
    const isNew = passage !== '' && passage.length <= 100 && !passage.includes('\n')
    if (element.hidden) {
      goBack = on.leave()
      start = on.inView().values().next().value
      element.hidden = false
      changes.observe(main, { subtree: true, childList: true, characterData: true })
    }
    if (isNew) input.value = passage
    input.focus()
    input.select()
    if (input.value) void search()
  }

  function end(goesBack: boolean) {
    if (element.hidden) return
    asked++
    goes++
    clearTimeout(later)
    later = undefined
    changes.disconnect()
    near.disconnect()
    const hadKeyboard = element.contains(document.activeElement)
    element.hidden = true
    if (canMark) {
      CSS.highlights.delete('found')
      CSS.highlights.delete('found-now')
    }
    const { place } = hits[now] ?? {}
    if (goesBack) {
      closeAgain()
      goBack?.()
    }
    undo = []
    opened = undefined
    at = undefined
    hits = []
    now = -1
    setText(says, '')
    known = new WeakMap()
    insides = new Map()
    // A tool never takes the keyboard by itself.
    if (!hadKeyboard) return
    const to = goesBack || !place?.isConnected ? main : place
    to.focus({ preventScroll: true })
    if (to === main) quietly(main)
  }

  input.oninput = () => void search()
  element.addEventListener('keydown', (event) => {
    if (event.isComposing) return
    if (event.key === 'Escape') {
      event.preventDefault()
      event.stopPropagation()
      end(true)
      on.done()
    }
    if (event.key === 'Enter' && event.target === input) {
      event.preventDefault()
      step(event.shiftKey ? -1 : 1)
    }
  })

  return {
    begin: () => {
      if (!talk.hidden) begin()
    },
    /** Another conversation. */
    reset() {
      goBack = undefined
      undo = []
      hits = []
      end(false)
    },
  }
}
