/**
 * Steps that are done and stand one after the other are one line, "Changed 2 files, ran 1 command",
 * which opens to all of them. It is so while the agent works, too: what it does now stays below as a
 * line of its own. Each step stays an entry at its place, and is only not drawn.
 *
 * When a turn has ended, the line of `folding.ts` takes their place.
 */
import { button, make, setText } from './make.ts'

export type What = 'change' | 'read' | 'find' | 'web' | 'look' | 'run' | 'use'

export interface Did {
  what: What
  /** The files of it, or the page, each of which counts once. */
  paths?: string[]
  added?: number
  removed?: number
  /** It went well, and nobody has to see it. */
  joins: boolean
}

/** What each step did, once it has ended. */
export const did = new WeakMap<Element, Did>()

const count = (number: number, what: string) => `${number} ${what}${number === 1 ? '' : 's'}`

const say: Record<What, (number: number) => string> = {
  change: (number) => `changed ${count(number, 'file')}`,
  read: (number) => `read ${count(number, 'file')}`,
  find: (number) => (number === 1 ? 'searched once' : `searched ${number} times`),
  web: (number) => `opened ${count(number, 'page')}`,
  look: (number) => `looked at ${count(number, 'page')}`,
  run: (number) => `ran ${count(number, 'command')}`,
  use: (number) => `used ${number === 1 ? 'a tool' : `tools ${number} times`}`,
}

/** "Changed 2 files, ran 1 command", and the lines that came and went. */
export function sumUp(steps: readonly Element[]) {
  const files = new Map<What, Set<unknown>>()
  let added = 0
  let removed = 0
  for (const step of steps) {
    const one = did.get(step)
    if (!one) continue
    const known = files.get(one.what) ?? new Set()
    files.set(one.what, known)
    for (const path of one.paths?.length ? one.paths : [step]) known.add(path)
    added += one.added ?? 0
    removed += one.removed ?? 0
  }
  const words = (Object.keys(say) as What[])
    .flatMap((what) => {
      const number = files.get(what)?.size
      return number ? [say[what](number)] : []
    })
    .join(', ')
  return {
    words: words.charAt(0).toUpperCase() + words.slice(1),
    lines: [added > 0 && `+${added}`, removed > 0 && `−${removed}`].filter(Boolean).join(' '),
  }
}

interface Line {
  element: HTMLElement
  isOpen: boolean
  show(steps: readonly Element[]): void
}

const lines = new WeakMap<Element, Line>()

function lineOf(): Line {
  const element = make('article', 'run')
  // The keys lead from one to the next. See `main.ts`.
  element.tabIndex = -1
  const words = make('span')
  const more = make('span', 'quiet')
  const press = button('', () => {
    line.isOpen = !line.isOpen
    gather(element.parentElement)
  })
  press.append(words, ' ', more)
  element.append(press)
  const line: Line = {
    element,
    isOpen: false,
    show(steps) {
      const sum = sumUp(steps)
      setText(words, sum.words)
      setText(more, sum.lines)
      press.setAttribute('aria-expanded', String(line.isOpen))
      element.setAttribute('aria-label', [sum.words, sum.lines].filter(Boolean).join(', '))
    },
  }
  lines.set(element, line)
  return line
}

/** Somebody looks into it, so it doesn't go away below them. */
const isRead = (step: Element) =>
  step.querySelector('details[open]') !== null || step.contains(document.activeElement)

/** Puts the steps of one box into their lines. */
export function gather(box: Element | null | undefined) {
  if (!box) return
  const old = new Set<Element>()
  let last: Element | undefined
  let all: Element[] = []
  let steps: Element[] = []
  /** Thoughts after the last step, which only belong to it if another one comes. */
  let between: Element[] = []

  const close = () => {
    for (const one of between) one.classList.remove('within')
    if (steps.length < 2) {
      for (const one of all) one.classList.remove('within')
    } else {
      const before = last && lines.get(last)
      const line = before ?? lineOf()
      old.delete(line.element)
      const isNews = all.some((one) => !one.classList.contains('within') && isRead(one))
      if (isNews) line.isOpen = true
      line.show(steps)
      const [first] = all
      if (first && line.element.nextElementSibling !== first) first.before(line.element)
      for (const one of all) one.classList.toggle('within', !line.isOpen)
    }
    last = undefined
    all = []
    steps = []
    between = []
  }

  for (const entry of [...box.children]) {
    if (lines.has(entry)) {
      old.add(entry)
      // The line of steps that were the first ones until others came before them.
      last ??= entry
      continue
    }
    if (entry.matches('.told, .open, .before')) continue
    if (entry.matches('.folded, .unfolded, .gone, .over')) {
      close()
      entry.classList.remove('within')
      continue
    }
    if (did.get(entry)?.joins) {
      all.push(...between, entry)
      between = []
      steps.push(entry)
    } else if (steps.length > 0 && entry.matches('.thought')) between.push(entry)
    else {
      close()
      entry.classList.remove('within')
    }
  }
  close()
  for (const line of old) line.remove()
}

/** Opens the line that this step is in. Gives back how to close it again. */
export function openRun(step: Element) {
  if (!step.classList.contains('within')) return
  let before = step.previousElementSibling
  while (before && !lines.has(before)) before = before.previousElementSibling
  const line = before && lines.get(before)
  if (!line) return
  const set = (isOpen: boolean) => {
    line.isOpen = isOpen
    gather(line.element.parentElement)
  }
  set(true)
  return () => set(false)
}

/**
 * Steps that stand one after the other stay in one box, so that one line can say them. Also one that
 * still runs, and what can stand between them without ending the line.
 */
export const goesOn = (one: Element | null | undefined, next: Element) =>
  one?.matches(inRun) === true && next.matches(inRun)
const inRun = '.tool, .thought, .permission, .run'
