/**
 * The steps of a turn that has ended are one line, "Changed 2 files, ran 1 command", which opens to all of them. So a
 * message and its answer stand below each other, however many steps there were between them.
 *
 * Each step stays an entry at its place, and is only not drawn. What still works, asks, failed or was
 * decided by the person stays in view, and so does the last thing that the agent said. A message that
 * the person added while it worked belongs to the turn, and stays at its place too.
 *
 * Where a workspace asks for the last turn only, those before it aren't drawn until somebody wants
 * them. A turn that was the last one on the page stays, whatever comes after it.
 */
import type { Entry } from '@forkline/flab-tool'
import { allowances, shortens } from './entry.ts'
import { button, make, setText } from './make.ts'
import { gather, sumUp } from './runs.ts'
import { seconds } from './words.ts'

/** More that went wrong in one turn is counted in the line, so that an answer stays near. */
const mostWrong = 3

interface Item {
  entry: Entry
  element: HTMLElement
}

interface Turn {
  /** In their order. Older ones can still come before them. */
  items: Item[]
  /** Somebody opened the line, or reads the steps. */
  isOpen: boolean
  /** It is there only for who asks for all of them. */
  isPast: boolean
  folded: Set<Item>
  /** Requests that no step tells yet, and the steps that tell of one. */
  waiting: Set<Item>
  said: Set<Item>
  line?: { element: HTMLElement; say(words: string, more: string, isOpen: boolean): void }
}

/** What to do with a turn, worked out without asking the browser where anything is. */
interface Plan {
  turn: Turn
  folded: Set<Item>
  words: string
  more: string
}

export interface Folding {
  /** An entry at the end, or before all others. `element` has to be in its box already. */
  add(entry: Entry, element: HTMLElement, where: 'after' | 'before'): void
  /** It says something else now, such as that a step ended. */
  change(entry: Entry): void
  /** Folds what has ended since. `isQuiet`: nobody can have seen it yet. */
  settle(isQuiet?: boolean): void
  /** The conversation says something new about itself. */
  hear(): void
  /** Opens the line that this entry is folded into. Gives back how to close it again. */
  reveal(element: Element): (() => void) | undefined
  /** Draws the turns before the last one too. */
  showAll(): void
  /** The last turn, if it has ended: its first entry in view and the last answer. */
  last(): { first: HTMLElement; answer?: HTMLElement | undefined } | undefined
}

export interface Reading {
  /** Whether the turn of the newest message goes on. */
  goesOn(): boolean
  /**
   * Makes a change without moving what somebody reads. `goes` are those that will not be there any
   * more, and `place` is what has to stay, if that is known.
   */
  hold(change: () => void, options: { goes?: ReadonlySet<Element>; place?: HTMLElement }): void
  /** Whether somebody is reading one of these, and not just waiting at the end. */
  isReading(elements: ReadonlySet<Element>): boolean
}

/** A message that began its turn, and wasn't added to one that worked. */
const begins = (entry: Entry) => entry.type === 'message' && !entry.added

const isStep = ({ entry: { type } }: Item) =>
  type === 'tool' || type === 'agent' || type === 'thought'

const count = (number: number, what: string) => `${number} ${what}${number === 1 ? '' : 's'}`

/** About how high an entry is, so that the page is about right before it was laid out. */
const heights: Partial<Record<Entry['type'], number>> = { message: 76, answer: 200 }

/** A box of which nothing is drawn takes no room, and one with less takes less. */
export function measure(box: HTMLElement) {
  gather(box)
  let height = 0
  let isSeen = false
  for (const child of box.children as HTMLCollectionOf<HTMLElement>) {
    if (child.matches('.folded, .within, .told, .gone, .over')) continue
    isSeen = true
    const type = child.classList[0] as Entry['type']
    if (!child.hidden) height += heights[type] ?? 32
  }
  box.hidden = !isSeen
  box.style.setProperty('--height', `${height}px`)
}

export interface Short {
  /** The page begins with the last turn only. */
  isShort: boolean
  /** Whether there are others that aren't drawn, and when the last one began. */
  onPast(isThere: boolean, at?: string): void
}

export function foldings({ goesOn, hold, isReading }: Reading, short?: Short): Folding {
  let isShort = short?.isShort === true
  const turns: Turn[] = []
  const of = new Map<number, { turn: Turn; item: Item }>()
  const changed = new Set<Turn>()

  /** Nothing of it was on the page yet. */
  let isFirst = true

  const begin = (): Turn => ({
    items: [],
    isOpen: false,
    isPast: false,
    folded: new Set(),
    waiting: new Set(),
    said: new Set(),
  })

  /** Those that were there before the one that the page begins with. */
  function leaveOut() {
    const past = isFirst ? turns.slice(0, -1) : []
    isFirst = false
    for (const turn of past) {
      turn.isPast = true
      changed.add(turn)
    }
    short?.onPast(
      turns.some(({ isPast }) => isPast),
      turns.at(-1)?.items[0]?.entry.at,
    )
  }

  function showPast() {
    isShort = false
    const past = turns.filter(({ isPast }) => isPast)
    for (const turn of past) {
      turn.isPast = false
      show(turn)
    }
    short?.onPast(false)
  }

  function hasEnded(turn: Turn) {
    if (turn !== turns.at(-1)) return true
    const first = turn.items[0]?.entry
    return (first?.type === 'message' && first.seconds !== undefined) || !goesOn()
  }

  /** The last one, and the one before each message that got an answer of its own. */
  function answers(turn: Turn) {
    const all = new Set<Item>()
    let latest: Item | undefined
    for (const item of turn.items) {
      const { entry } = item
      if (entry.type === 'answer') latest = item
      else if (latest && entry.type === 'message' && entry.added === 'next') all.add(latest)
    }
    return latest ? all.add(latest) : all
  }

  /** What isn't worth a line of its own once the turn has ended. */
  function foldable(turn: Turn) {
    const folded = new Set<Item>()
    const wrong: Item[] = []
    const kept = answers(turn)
    for (const item of turn.items) {
      const { entry, element } = item
      const has = (name: string) => element.classList.contains(name)
      switch (entry.type) {
        case 'thought':
          folded.add(item)
          break
        case 'tool':
        case 'agent':
          if (has('works') || has('asks')) break
          if (has('bad')) wrong.push(item)
          folded.add(item)
          break
        case 'permission':
          if (has('told')) break
          if (entry.state === 'refused') wrong.push(item)
          if (entry.state !== 'open') folded.add(item)
          break
        case 'form':
          if (entry.state === 'cancelled' || entry.state === 'lost') folded.add(item)
          break
        case 'answer':
          // What it drew for the person is part of the answer, wherever it stands.
          if (!kept.has(item) && !element.querySelector('.flab-answered')) folded.add(item)
          break
      }
    }
    for (const item of wrong.slice(-mostWrong)) folded.delete(item)
    return folded
  }

  function plan(turn: Turn): Plan {
    const isOver = hasEnded(turn)
    const kept = isOver ? answers(turn) : new Set<Item>()
    for (const item of turn.items) {
      if (item.entry.type === 'answer') item.element.classList.toggle('final', kept.has(item))
    }
    const folded = isOver ? foldable(turn) : new Set<Item>()
    const steps = [...folded].filter(isStep)
    const seen = [...folded].filter(({ element }) => !element.classList.contains('before'))
    // One line instead of one line says less, and words alone aren't steps.
    if (steps.length === 0 || seen.length < 2)
      return { turn, folded: new Set(), words: '', more: '' }
    const wrong = steps.filter(({ element }) => element.classList.contains('bad')).length
    const [first] = turn.items
    const sum = sumUp(steps.map(({ element }) => element))
    const agents = steps.filter(({ entry }) => entry.type === 'agent').length
    const all = [sum.words, agents > 0 && `${agents} ${agents === 1 ? 'agent' : 'agents'} worked`]
    const did = all.filter(Boolean).join(', ')
    const took = first?.entry.type === 'message' ? first.entry.seconds : undefined
    return {
      turn,
      folded,
      words: (did || count(steps.length, 'step')) + (wrong ? `, ${wrong} more failed` : ''),
      more: [sum.lines, took !== undefined && took >= 1 && seconds(took)]
        .filter(Boolean)
        .join(' · '),
    }
  }

  const isNew = ({ turn, folded }: Plan) =>
    folded.size !== turn.folded.size || [...folded].some((item) => !turn.folded.has(item))

  function lineOf(turn: Turn) {
    const element = make('article', 'fold')
    element.tabIndex = -1
    const words = make('span')
    const more = make('span', 'quiet')
    const press = button('', () => {
      turn.isOpen = !turn.isOpen
      press.setAttribute('aria-expanded', String(turn.isOpen))
      hold(() => show(turn), { place: element })
    })
    press.append(words, ' ', more)
    element.append(press)
    return {
      element,
      say(says: string, small: string, isOpen: boolean) {
        setText(words, says)
        setText(more, small)
        press.setAttribute('aria-expanded', String(isOpen))
        element.setAttribute('aria-label', [says, small].filter(Boolean).join(', '))
      },
    }
  }

  /** Puts what a turn says about itself on the page. */
  function show(turn: Turn) {
    const boxes = new Set<HTMLElement>()
    for (const { element } of turn.items) {
      if (element.parentElement) boxes.add(element.parentElement)
    }
    for (const item of turn.items) {
      const isAway = turn.isPast || (turn.folded.has(item) && !turn.isOpen)
      if (item.element.classList.contains('folded') !== isAway) {
        item.element.classList.toggle('folded', isAway)
      }
      // Opened, each of them is a line of its own.
      item.element.classList.toggle('unfolded', turn.folded.has(item) && turn.isOpen)
    }
    turn.line?.element.classList.toggle('folded', turn.isPast)
    for (const box of boxes) measure(box)
  }

  function apply({ turn, folded, words, more }: Plan) {
    turn.folded = folded
    const [first] = folded
    if (!first) {
      turn.line?.element.remove()
      delete turn.line
      turn.isOpen = false
    } else {
      turn.line ??= lineOf(turn)
      const { element } = turn.line
      if (element.nextElementSibling !== first.element) first.element.before(element)
      turn.line.say(words, more, turn.isOpen)
    }
    show(turn)
  }

  /** Says at its step that something was allowed, which then has no line. */
  function tell(turn: Turn) {
    for (const item of turn.waiting) {
      const { entry, element } = item
      if (entry.type !== 'permission' || entry.state === 'open') continue
      if (entry.state !== 'allowed') {
        turn.waiting.delete(item)
        continue
      }
      const step = stepOf(turn, entry)
      if (!step) continue
      turn.waiting.delete(item)
      turn.said.add(step)
      allowances.get(step.element)?.(entry)
      element.classList.add('told')
      if (element.parentElement) measure(element.parentElement)
    }
  }

  /** What was asked for: the step with the same words, or else the last one of its kind before. */
  function stepOf(turn: Turn, asked: Extract<Entry, { type: 'permission' }>) {
    const isSame = ({ entry }: Item) =>
      entry.type === 'tool' &&
      (entry.title === asked.title ||
        (entry.command !== undefined && [asked.command, asked.title].includes(entry.command)))
    const free = turn.items.filter((item) => item.entry.type === 'tool' && !turn.said.has(item))
    const before = free.filter(({ entry }) => entry.n < asked.n)
    return (
      before.findLast(isSame) ??
      free.find(isSame) ??
      before.findLast(({ entry }) => entry.type === 'tool' && entry.kind === asked.kind)
    )
  }

  /** An answer often ends with why it failed, and then the line below doesn't say it again. */
  function shorten(turn: Turn, { entry, element }: Item) {
    if (entry.type !== 'note' || entry.what !== 'turn_failed' || !entry.text) return
    const answer = turn.items.findLast(({ entry }) => entry.type === 'answer')?.element
    const calm = (words: string) => words.replace(/\s+/g, ' ').trim()
    const words = calm(answer?.querySelector('.flab-words')?.textContent ?? '')
    if (words.includes(calm(entry.text))) shortens.get(element)?.()
  }

  const folding: Folding = {
    add(entry, element, where) {
      const item = { entry, element }
      if (where === 'after') {
        // What was the last turn has ended with this one.
        const before = turns.at(-1)
        if (begins(entry) && before) changed.add(before)
        if (begins(entry) || !before) turns.push(begin())
      } else {
        const next = turns[0]?.items[0]
        if (!next || begins(next.entry)) turns.unshift(begin())
      }
      const turn = (where === 'after' ? turns.at(-1) : turns[0]) as Turn
      if (where === 'before' && isShort && turn !== turns.at(-1)) turn.isPast = true
      if (where === 'after') turn.items.push(item)
      else turn.items.unshift(item)
      of.set(entry.n, { turn, item })
      changed.add(turn)
      if (entry.type === 'permission') turn.waiting.add(item)
      shorten(turn, item)
      tell(turn)
    },
    change(entry) {
      const known = of.get(entry.n)
      if (!known) return
      known.item.entry = entry
      changed.add(known.turn)
      tell(known.turn)
    },
    hear() {
      const last = turns.at(-1)
      if (last) changed.add(last)
      folding.settle()
    },
    settle(isQuiet = false) {
      if (isQuiet && isShort) leaveOut()
      if (changed.size === 0) return
      const plans = [...changed].map(plan)
      changed.clear()
      // One that is open only says another number.
      const news = plans.filter((one) => isNew(one) || one.turn.isPast)
      for (const one of plans) {
        if (!news.includes(one)) one.turn.line?.say(one.words, one.more, one.turn.isOpen)
      }
      if (news.length === 0) return
      if (isQuiet) {
        for (const one of news) apply(one)
        return
      }
      for (const { turn, folded } of news) {
        if (turn.line || folded.size === 0) continue
        turn.isOpen = isReading(new Set([...folded].map(({ element }) => element)))
      }
      const goes = news.flatMap(({ turn, folded }) =>
        turn.isOpen ? [] : [...folded].map(({ element }) => element),
      )
      hold(
        () => {
          for (const one of news) apply(one)
        },
        { goes: new Set(goes) },
      )
    },
    reveal(element) {
      if (!element.classList.contains('folded')) return
      const turn = turns.find(({ items }) => items.some((item) => item.element === element))
      if (turn?.isPast) {
        showPast()
        if (!element.classList.contains('folded')) return
      }
      if (!turn?.line) return
      turn.isOpen = true
      apply(plan(turn))
      return () => {
        turn.isOpen = false
        apply(plan(turn))
      }
    },
    showAll: showPast,
    last() {
      const turn = turns.at(-1)
      if (!turn || !hasEnded(turn)) return
      const seen = turn.items.filter(
        ({ element }) => !element.matches('.folded, .within, .told, .gone, .over, .before, .open'),
      )
      const first = seen[0]
      if (!first) return
      const answer = seen.findLast(({ entry }) => entry.type === 'answer')
      const isStart = first.entry.type === 'message' || !turn.line
      return {
        first: isStart ? first.element : (turn.line?.element ?? first.element),
        answer: answer?.element,
      }
    },
  }
  return folding
}
