import type { ChangedFile, Ref } from '@forkline/flab-tool'
import { parseDiff } from '@forkline/flab-tool/parse-diff'
import { visibly } from '@forkline/flab-tool/visibly'

/** One line of a file, before or after the change, or in both. */
export interface Line {
  kind: 'same' | 'added' | 'removed'
  text: string
  before?: number
  after?: number
  /** The characters that differ from the line that it replaces, or that replaced it. */
  differs?: [from: number, to: number]
  /** For a removed line: the one that replaced it. */
  now?: Line
}

/** Lines that are the same, and left out. */
export interface Gap {
  kind: 'gap'
  lines: number
  /** The number that the first of them has after the change. */
  from: number
  /** What that number is more than the one before the change, for all of them. */
  shift: number
  /** What is left in the middle of a long one, of which both ends are shown. */
  isRest?: boolean
}

/** What one reads from the top to the bottom. */
export type Item = Line | Gap | { kind: 'note'; text: string }

/** What stands beside each other. One side can be empty. */
export type Pair = Item | { kind: 'pair'; left: Line | undefined; right: Line | undefined }

export interface File {
  path: string
  change: ChangedFile['change']
  items: Item[]
  added: number
  removed: number
  /** Changes when its lines do. */
  sign: string
  /** Characters in its longest line. */
  width: number
  /** What the patch says of it, with nothing of its gaps shown. */
  patched: Item[]
  /** More lines may follow the last one, and the patch doesn't say how many. */
  more?: Pick<Gap, 'from' | 'shift'>
  /** The lines of its gaps that were shown, by their number after the change. */
  revealed: Map<number, Line>
  /** All its lines after the change, if Flab gives them. */
  whole?: Ref<'flab/evidence'> | undefined
}

export const isLine = (item: Item | Pair): item is Line =>
  item.kind === 'same' || item.kind === 'added' || item.kind === 'removed'

/** What a comment says it is on: the line after the change, or the one that was removed. */
export const numberOf = (line: Line) => line.after ?? line.before ?? 0

/** What Flab says of a file whose lines aren't there. */
function whyNoLines(file: ChangedFile) {
  if (file.binary) return 'This file has no text to show.'
  if (file.not_shown) return 'Flab keeps no content of this file, such as of a large one.'
  if (file.gone) return 'The content of this file isn’t there any more.'
  return 'Its lines aren’t here: the change is too long to keep all of it.'
}

/** The files of a change with their lines, in the order of the patch, and then those without any. */
export function filesOf(listed: readonly ChangedFile[], patch: string, ignoresSpace: boolean) {
  const { rows, files } = patch.trim() === '' ? { rows: [], files: [] } : parseDiff(patch, true)
  const known = new Map(listed.map((file) => [file.path, file]))
  const all = files.map((file, index): File => {
    const mine = rows.slice(file.row + 1, files[index + 1]?.row ?? rows.length)
    const told = known.get(file.path)
    known.delete(file.path)
    // Each run of lines after one head, with where it begins.
    const parts: { lines: Line[]; notes: Item[] }[] = []
    const notes: Item[] = []
    for (const { type, text, before, after } of mine) {
      if (type === 'hunk') parts.push({ lines: [], notes: [] })
      else if (type === 'note') {
        // Git's words about the file itself are in its head already.
        if (/^(new|deleted) file|^Binary files/.test(text)) continue
        const part = parts.at(-1)
        if (part) part.lines.at(-1) && part.notes.push({ kind: 'note', text: visibly(text) })
        else notes.push({ kind: 'note', text: visibly(text) })
      } else if (type !== 'file')
        parts.at(-1)?.lines.push({
          kind: type,
          text,
          ...(before !== undefined && { before }),
          ...(after !== undefined && { after }),
        })
    }
    const items = [...notes]
    let line = 1
    // How many more lines there are after the change than before, up to here.
    let shift = 0
    let onlySpace = false
    /** There are lines after the last that is here. */
    let goesOn = false
    for (const part of parts) {
      const before = shift
      for (const { kind } of part.lines) shift += kind === 'added' ? 1 : kind === 'removed' ? -1 : 0
      const lines = ignoresSpace ? withoutSpace(part.lines) : part.lines
      if (ignoresSpace && lines.every(({ kind }) => kind === 'same')) {
        onlySpace = true
        goesOn = true
        continue
      }
      const first = lines.find(({ after }) => after !== undefined)
      const left = first?.after === undefined ? 0 : first.after - line
      if (left > 0) items.push({ kind: 'gap', lines: left, from: line, shift: before })
      markDiffering(lines)
      items.push(...lines, ...part.notes)
      const last = lines.findLast(({ after }) => after !== undefined)
      if (last?.after !== undefined) line = last.after + 1
      // Git shows so many lines after a change, if there are that many.
      goesOn = lines.length >= context && lines.slice(-context).every(({ kind }) => kind === 'same')
    }
    const lines = items.filter(isLine)
    if (lines.length === 0 && notes.length === 0) {
      const text = onlySpace
        ? 'Only white space changed.'
        : told && (told.binary || told.not_shown || told.gone)
          ? whyNoLines(told)
          : 'This file is empty.'
      items.push({ kind: 'note', text })
    }
    return {
      path: file.path,
      change: told?.change ?? 'changed',
      items,
      added: lines.filter(({ kind }) => kind === 'added').length,
      removed: lines.filter(({ kind }) => kind === 'removed').length,
      sign: signOf(mine.map(({ type, text }) => type + text)),
      width: widthOf(lines),
      patched: items,
      ...(goesOn && lines.length > 0 && { more: { from: line, shift } }),
      revealed: new Map(),
    }
  })
  const rest = [...known.values()].map((file): File => {
    const items: Item[] = [{ kind: 'note', text: whyNoLines(file) }]
    return {
      path: file.path,
      change: file.change,
      items,
      added: file.added ?? 0,
      removed: file.removed ?? 0,
      sign: signOf([file.change, String(file.added), String(file.removed)]),
      width: 0,
      patched: items,
      revealed: new Map(),
    }
  })
  return [...all, ...rest]
}

/** As many lines of context Git has around a change. */
const context = 3

export const widthOf = (items: readonly Item[]) =>
  items.reduce((most, item) => (isLine(item) ? Math.max(most, item.text.length) : most), 0)

/** From one line to another, by their numbers after the change. */
export type Range = readonly [from: number, to: number]

/** A gap of at most so many lines is shown whole, and of a longer one this many at each end. */
export const shownAtEnds = 20

/** What a press on a gap shows. */
export function rangesOf({ from, lines, isRest }: Gap): Range[] {
  const to = from + lines - 1
  if (isRest || lines <= 2 * shownAtEnds) return [[from, to]]
  return [
    [from, from + shownAtEnds - 1],
    [to - shownAtEnds + 1, to],
  ]
}

/** The text of a file as its lines. */
export function splitLines(text: string) {
  const lines = text.split('\n')
  if (lines.at(-1) === '') lines.pop()
  return lines
}

/** Whether both are read the same. */
export const isSameItems = (a: readonly Item[], b: readonly Item[]) =>
  a.length === b.length &&
  a.every((item, index) => {
    const other = b[index] as Item
    if (item.kind === 'gap')
      return other.kind === 'gap' && item.from === other.from && item.lines === other.lines
    if (item.kind === 'note') return other.kind === 'note' && item.text === other.text
    return (
      isLine(other) &&
      item.kind === other.kind &&
      item.before === other.before &&
      item.after === other.after &&
      item.text === other.text
    )
  })

/** The items of a file with these lines of it shown, from all lines that it has after the change. */
export function unfold(file: File, text: readonly string[], ranges: readonly Range[]): Item[] {
  const { patched, more, revealed } = file
  const after: Item[] =
    more && text.length >= more.from
      ? [{ kind: 'gap', lines: text.length - more.from + 1, ...more }]
      : []
  return [...patched, ...after].flatMap((item) => {
    if (item.kind !== 'gap') return [item]
    const end = item.from + item.lines
    const inside = ranges
      .map(
        ([from, to]) =>
          [Math.max(from, item.from), Math.min(to + 1, end, text.length + 1)] as const,
      )
      .filter(([from, to]) => from < to)
      .sort(([a], [b]) => a - b)
    if (inside.length === 0) return [item]
    const result: Item[] = []
    let next = item.from
    const leave = (to: number, isRest: boolean) => {
      if (to > next)
        result.push({
          kind: 'gap',
          lines: to - next,
          from: next,
          shift: item.shift,
          ...(isRest && { isRest }),
        })
    }
    for (const [from, to] of inside) {
      leave(from, next > item.from)
      for (let number = Math.max(from, next); number < to; number++) {
        let line = revealed.get(number)
        if (!line) {
          const words = text[number - 1] ?? ''
          line = { kind: 'same', text: words, before: number - item.shift, after: number }
          revealed.set(number, line)
        }
        result.push(line)
      }
      next = Math.max(next, to)
    }
    leave(end, false)
    return result
  })
}

/** Whether a file is the one that a person has seen. A short sum is enough for that. */
function signOf(texts: string[]) {
  let sum = 0
  for (const text of texts) {
    for (let index = 0; index < text.length; index++)
      sum = (Math.imul(sum, 31) + text.charCodeAt(index)) | 0
    sum = (Math.imul(sum, 31) + 10) | 0
  }
  return `${texts.length}-${(sum >>> 0).toString(36)}`
}

/** Each run of removed lines with the added ones after it, and where the run begins. */
function* runsOf(lines: Line[]) {
  for (let at = 0; at < lines.length; ) {
    const from = at
    while (lines[at]?.kind === 'removed') at++
    const middle = at
    while (lines[at]?.kind === 'added') at++
    if (at === from) at++
    else yield { from, middle, to: at }
  }
}

/** Beyond this many pairs, lines are only compared with the one at the same place. */
const mostCompared = 250_000

/** Lines that differ only in white space are the same, with the text that they have now. */
function withoutSpace(lines: Line[]) {
  const result: Line[] = []
  let done = 0
  for (const { from, middle, to } of runsOf(lines)) {
    result.push(...lines.slice(done, from))
    done = to
    const removed = lines.slice(from, middle)
    const added = lines.slice(middle, to)
    const [a, b] = [removed, added].map((all) => all.map(({ text }) => text.replace(/\s+/g, '')))
    const pairs = samePlaces(a as string[], b as string[])
    let [left, right] = [0, 0]
    for (const [x, y] of [...pairs, [removed.length, added.length] as const]) {
      result.push(...removed.slice(left, x), ...added.slice(right, y))
      const now = added[y]
      const then = removed[x]
      if (now && then) result.push({ ...now, ...then, text: now.text, kind: 'same' })
      left = x + 1
      right = y + 1
    }
  }
  return [...result, ...lines.slice(done)]
}

/** The longest row of texts that both have in this order, with their places. */
function samePlaces(a: string[], b: string[]): (readonly [number, number])[] {
  if (a.length * b.length > mostCompared)
    return a.flatMap((text, index) => (text === b[index] ? [[index, index] as const] : []))
  const width = b.length + 1
  const lengths = new Uint32Array((a.length + 1) * width)
  const at = (x: number, y: number) => lengths[x * width + y] as number
  for (let x = a.length - 1; x >= 0; x--)
    for (let y = b.length - 1; y >= 0; y--)
      lengths[x * width + y] =
        a[x] === b[y] ? at(x + 1, y + 1) + 1 : Math.max(at(x + 1, y), at(x, y + 1))
  const pairs: (readonly [number, number])[] = []
  for (let x = 0, y = 0; x < a.length && y < b.length; ) {
    if (a[x] === b[y]) pairs.push([x++, y++])
    else if (at(x + 1, y) >= at(x, y + 1)) x++
    else y++
  }
  return pairs
}

/** Beyond this many pairs of lines in one place, which replaced which isn't looked for. */
const mostMatched = 4_000
/** Less than this much the same, and it is another line. */
const alike = 0.5

/** Finds which line replaced which, and marks what differs between the two. */
function markDiffering(lines: Line[]) {
  for (const { from, middle, to } of runsOf(lines)) {
    const removed = lines.slice(from, middle)
    const added = lines.slice(middle, to)
    if (removed.length === 0 || added.length === 0) continue
    for (const [x, y] of mostAlike(removed, added)) {
      const then = removed[x] as Line
      const now = added[y] as Line
      then.now = now
      markWords(then, now)
    }
  }
}

/** The pairs in this order that have most in common together. */
function mostAlike(a: Line[], b: Line[]): (readonly [number, number])[] {
  const [words, others] = [a, b].map((all) =>
    all.map(({ text }) => text.match(/[\p{L}\d_]+/gu) ?? []),
  )
  const same = (x: number, y: number) => share(words?.[x] ?? [], others?.[y] ?? [])
  if (a.length * b.length > mostMatched)
    return a
      .slice(0, b.length)
      .flatMap((_, index) => (same(index, index) >= alike ? [[index, index] as const] : []))
  const width = b.length + 1
  const best = new Float32Array((a.length + 1) * width)
  const at = (x: number, y: number) => best[x * width + y] as number
  const shares = new Float32Array(a.length * b.length)
  for (let x = a.length - 1; x >= 0; x--)
    for (let y = b.length - 1; y >= 0; y--) {
      const one = same(x, y)
      shares[x * b.length + y] = one
      const both = one >= alike ? one + at(x + 1, y + 1) : 0
      best[x * width + y] = Math.max(both, at(x + 1, y), at(x, y + 1))
    }
  const pairs: (readonly [number, number])[] = []
  for (let x = 0, y = 0; x < a.length && y < b.length; ) {
    if (at(x, y) === at(x + 1, y)) x++
    else if (at(x, y) === at(x, y + 1)) y++
    else pairs.push([x++, y++])
  }
  return pairs
}

/** How much of both is in the other one, from 0 to 1. */
function share(a: readonly string[], b: readonly string[]) {
  if (a.length + b.length === 0) return 0
  const left = new Map<string, number>()
  for (const word of a) left.set(word, (left.get(word) ?? 0) + 1)
  let both = 0
  for (const word of b) {
    const more = left.get(word) ?? 0
    if (more === 0) continue
    both++
    left.set(word, more - 1)
  }
  return (2 * both) / (a.length + b.length)
}

function markWords(then: Line, now: Line) {
  const [a, b] = [then.text, now.text]
  const shorter = Math.min(a.length, b.length)
  let begin = 0
  while (begin < shorter && a[begin] === b[begin]) begin++
  let end = 0
  while (end < shorter - begin && a[a.length - 1 - end] === b[b.length - 1 - end]) end++
  // To whole words, which is how a person reads it.
  const isLetter = (text: string, at: number) => /[\p{L}\d_]/u.test(text[at] ?? '')
  while (begin > 0 && isLetter(a, begin - 1)) begin--
  while (end > 0 && isLetter(a, a.length - end)) end--
  // With nearly everything marked, the mark says nothing.
  const same = a.slice(0, begin).trim().length + (end > 0 ? a.slice(-end).trim().length : 0)
  if (same * 4 < Math.min(a.trim().length, b.trim().length)) return
  if (begin < a.length - end) then.differs = [begin, a.length - end]
  if (begin < b.length - end) now.differs = [begin, b.length - end]
}

/** The same beside each other: what was there on the left, and what is there now on the right. */
export function pairsOf(items: Item[]): Pair[] {
  const pairs: Pair[] = []
  for (let at = 0; at < items.length; ) {
    const item = items[at] as Item
    if (item.kind !== 'added' && item.kind !== 'removed') {
      pairs.push(item)
      at++
      continue
    }
    const removed: Line[] = []
    const added: Line[] = []
    // A note about the end of the file can be between the two.
    const notes: Item[] = []
    for (; at < items.length; at++) {
      const one = items[at] as Item
      if (one.kind === 'removed' && added.length === 0) removed.push(one)
      else if (one.kind === 'added') added.push(one)
      else if (one.kind === 'note') notes.push(one)
      else break
    }
    let [left, right] = [0, 0]
    const beside = (x: number, y: number) => {
      while (left < x || right < y)
        pairs.push({
          kind: 'pair',
          left: left < x ? removed[left++] : undefined,
          right: right < y ? added[right++] : undefined,
        })
    }
    for (const [index, { now }] of removed.entries()) {
      if (!now) continue
      const place = added.indexOf(now, right)
      if (place < 0) continue
      beside(index, place)
      pairs.push({ kind: 'pair', left: removed[left++], right: added[right++] })
    }
    beside(removed.length, added.length)
    pairs.push(...notes)
  }
  return pairs
}
