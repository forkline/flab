/** Code in an answer, with colours. */
import type { CodeBlock } from '@forkline/flab-tool'
import { visibly } from '@forkline/flab-tool'
import { addCodeStyle, kindClass } from '@forkline/flab-tool/code'
import { languageOf, type Piece, pieces } from '@forkline/flab-tool/syntax'
import { make } from './make.ts'
import { codePiece } from './piece.ts'

/** So many lines are one piece of the page, which the browser leaves out while it's out of view. */
const together = 50
/** What comes after this has no colours, so that no answer keeps the page busy. */
const most = 300_000
/** Drawing takes no longer at once, so that scrolling stays smooth. */
const slice = 5

interface Part {
  element: HTMLElement
  from: number
  to: number
  /** Where to begin to read for it: a comment can begin far above. */
  read: number
}

interface Shown {
  source: string
  language: string
  parts: Part[]
  /** So many of the parts are as they stay. */
  done: number
  later?: ReturnType<typeof setTimeout>
}

const blocks = new WeakMap<HTMLElement, Shown>()

export const isCode = (element: HTMLElement | undefined) =>
  element !== undefined && blocks.has(element)

/** `before` is how this piece was drawn until now. More at its end leaves the lines above alone. */
export function showCode(
  { source: written, language }: Pick<CodeBlock, 'source' | 'language'>,
  before?: HTMLElement,
) {
  const source = visibly(written)
  const shown = before && blocks.get(before)
  if (before && shown && shown.language === language) {
    if (shown.source === source) return before
    if (source.startsWith(shown.source)) {
      draw(before, source, language, shown)
      return before
    }
  }
  addCodeStyle()
  const block = make('pre', 'code')
  block.tabIndex = 0
  block.setAttribute('role', 'group')
  block.setAttribute('aria-label', 'Code')
  block.append(make('code'))
  const element = codePiece(block, () => blocks.get(element)?.source ?? '')
  draw(element, source, language)
  return element
}

function draw(element: HTMLElement, source: string, language: string, before?: Shown) {
  const code = element.firstElementChild?.firstElementChild as HTMLElement
  clearTimeout(before?.later)
  // The last one can get more lines, and its last word can become another one.
  const same = Math.min(before?.done ?? 0, (before?.parts.length ?? 1) - 1)
  const parts = before?.parts.slice(0, same) ?? []
  const again = before?.parts[same]
  for (const { element } of before?.parts.slice(same) ?? []) element.remove()
  const rest = split(source, again?.from ?? 0, again?.read ?? 0)
  code.append(...rest.map(({ element }) => element))
  const shown: Shown = { source, language, parts: [...parts, ...rest], done: same }
  blocks.set(element, shown)
  colour(shown)
}

function split(source: string, from: number, read: number): Part[] {
  const parts: Part[] = []
  let at = from
  do {
    let to = at
    let lines = 0
    while (lines < together && to < source.length) {
      const next = source.indexOf('\n', to)
      to = next === -1 ? source.length : next + 1
      lines++
    }
    const element = make('span', 'lines', source.slice(at, to))
    element.style.setProperty('--lines', String(lines))
    parts.push({ element, from: at, to, read: parts.length === 0 ? read : at })
    at = to
  } while (at < source.length)
  return parts
}

/** Colours the first part that isn't done now, and the others when there is time. */
function colour(shown: Shown) {
  const { source, parts } = shown
  const language = languageOf(shown.language)
  const first = parts[shown.done]
  if (!language || !first) {
    shown.done = parts.length
    return
  }
  const found = pieces(source.slice(0, most), language, first.read)
  let piece = next()
  one()
  later()

  function next(): Piece | undefined {
    const { value, done } = found.next()
    return done ? undefined : value
  }

  function one() {
    const { element, from, to } = parts[shown.done] as Part
    const nodes: (Node | string)[] = []
    let at = from
    while (piece && piece.from < to) {
      const start = Math.max(piece.from, at)
      const end = Math.min(piece.to, to)
      if (start > at) nodes.push(source.slice(at, start))
      nodes.push(make('span', kindClass(piece.kind), source.slice(start, end)))
      at = end
      // It goes on in the next part, which is read from here when more comes.
      if (piece.to > to) break
      piece = next()
    }
    if (at < to) nodes.push(source.slice(at, to))
    element.replaceChildren(...nodes)
    shown.done++
    const following = parts[shown.done]
    if (following && piece && piece.from < to) following.read = piece.from
  }

  function later() {
    if (shown.done < parts.length) shown.later = setTimeout(go)
  }

  function go() {
    const end = performance.now() + slice
    while (shown.done < parts.length && performance.now() < end) {
      if (piece) one()
      // Nothing after this has a colour.
      else shown.done = parts.length
    }
    later()
  }
}
