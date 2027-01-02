import { type Open, type Piece, type Syntax, syntaxOf } from '@forkline/flab-tool/syntax'
import { visibly } from '@forkline/flab-tool/visibly'
import { type File, type Item, isLine, type Line, numberOf, type Pair, pairsOf } from './files.ts'
import { make, setText } from './make.ts'

/** How a person wants to read a change. */
export interface Look {
  columns: 1 | 2
  wraps: boolean
  ignoresSpace: boolean
}

/** Where a word was found in the text of a line. */
export interface Hit {
  file: string
  line: Line
  from: number
  to: number
}

export const rowHeight = 20
/** How many rows are drawn together. */
const together = 80

export const signs = { same: '', added: '+', removed: '−' } as const
export const count = (value: number) => value.toLocaleString('en')

/** `+12 −3`, and nothing for a side without any. */
export function setCounts(place: Element, { added, removed }: { added: number; removed: number }) {
  const parts = [
    ['added', added] as const,
    // U+2212, which is as wide as the plus.
    ['removed', removed] as const,
  ].filter(([, lines]) => lines > 0)
  const words = parts.map(([kind, lines]) => `${signs[kind]}${count(lines)}`).join(' ')
  if (place.textContent === words) return
  place.replaceChildren(
    ...parts.flatMap(([kind, lines], index) => [
      ...(index > 0 ? [' '] : []),
      make('span', kind, `${signs[kind]}${count(lines)}`),
    ]),
  )
}

const chevron =
  '<svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>'

const changes = { added: 'new', changed: '', removed: 'removed' } as const

/** The cells of one that has a place for each side. */
type Row = Item | Pair

/** What a file needs from the page around it. */
interface Given {
  /** Tells when a part of it comes near. */
  near: IntersectionObserver
  /** How many characters fit in a line. */
  fits: number
  hitsIn(line: Line): { from: number; to: number; isCurrent: boolean }[]
  /** What stands below a line, such as a comment. */
  below(line: Line): Iterable<HTMLElement>
  /** Whether a comment is on the line, or is about to be. */
  isMarked(line: Line): boolean
  onFold(): void
  onSeen(): void
}

const added = { same: '', added: 'added ', removed: 'removed ' } as const

/** One file: its head, which stays in view, and its lines, which are drawn when they come near. */
export class FileView {
  readonly element = make('section', 'file')
  readonly #fold = make('button', 'fold')
  readonly #seen = make('input')
  readonly #body = make('div', 'lines')
  readonly #rows: Row[]
  readonly #chunks: HTMLElement[] = []
  readonly #syntax: Syntax | undefined
  #pieces: Map<Line, Piece[]> | undefined
  #places: Map<Line, number> | undefined

  readonly file: File
  readonly look: Look
  readonly #given: Given

  constructor(file: File, look: Look, given: Given) {
    this.file = file
    this.look = look
    this.#given = given
    this.#rows = look.columns === 2 ? pairsOf(file.items) : file.items
    this.#syntax = syntaxOf(file.path)
    const path = make('h2')
    const slash = file.path.lastIndexOf('/') + 1
    path.title = file.path
    path.append(
      make('span', 'quiet folder', visibly(file.path.slice(0, slash))),
      make('span', 'name', visibly(file.path.slice(slash))),
    )
    this.#fold.type = 'button'
    this.#fold.innerHTML = chevron
    this.#fold.setAttribute('aria-expanded', 'true')
    this.#fold.append(path)
    this.#fold.onclick = given.onFold
    const head = make('header')
    head.append(this.#fold)
    if (changes[file.change]) head.append(make('span', 'small quiet', changes[file.change]))
    const counts = make('span', 'counts small')
    setCounts(counts, file)
    const seen = make('label', 'seen small')
    this.#seen.type = 'checkbox'
    this.#seen.setAttribute('aria-label', `Seen: ${visibly(file.path)}`)
    this.#seen.onchange = given.onSeen
    seen.append(this.#seen, 'Seen')
    head.append(counts, seen)
    this.element.append(head, this.#body)
    this.element.setAttribute('aria-label', visibly(file.path))
    this.#body.classList.toggle('two', look.columns === 2)
    this.#body.classList.toggle('wraps', look.wraps)
    if (!look.wraps) this.#body.style.setProperty('--width', `${file.width + 2}ch`)
    for (let from = 0; from < this.#rows.length; from += together) {
      const chunk = make('div', 'part')
      chunk.style.height = `${this.#guess(from)}px`
      chunk.dataset.from = String(from)
      this.#chunks.push(chunk)
      parts.set(chunk, this)
      given.near.observe(chunk)
    }
    this.#body.append(...this.#chunks)
  }

  get isFolded() {
    return this.#body.hidden === true
  }

  set isFolded(folded: boolean) {
    this.#body.hidden = folded
    this.#fold.setAttribute('aria-expanded', String(!folded))
  }

  set isSeen(seen: boolean) {
    this.#seen.checked = seen
    this.element.classList.toggle('is-seen', seen)
  }

  get head() {
    return this.#fold
  }

  /** About how high the rows from here are, until they are drawn. */
  #guess(from: number) {
    const rows = this.#rows.slice(from, from + together)
    if (!this.look.wraps) return rows.length * rowHeight
    const fits = this.look.columns === 2 ? this.#given.fits / 2 : this.#given.fits
    const lines = ({ text }: Line) => Math.max(1, Math.ceil(text.length / Math.max(10, fits)))
    return (
      rowHeight *
      rows.reduce((sum, row) => {
        if (row.kind === 'pair')
          return sum + Math.max(...[row.left, row.right].map((one) => (one ? lines(one) : 1)))
        return sum + (isLine(row) ? lines(row) : 1)
      }, 0)
    )
  }

  /** Draws what belongs in this part. Gives back how much higher it is than it was. */
  draw(chunk: HTMLElement) {
    if (chunk.childElementCount > 0) return 0
    const before = chunk.offsetHeight
    const from = Number(chunk.dataset.from)
    const rows = this.#rows.slice(from, from + together)
    chunk.append(...rows.map((row, index) => this.#row(row, from + index)))
    chunk.style.height = ''
    this.#given.near.unobserve(chunk)
    return chunk.offsetHeight - before
  }

  /** The row of a line, which is drawn if it isn't yet. */
  rowOf(line: Line, draws: true): HTMLElement
  rowOf(line: Line, draws?: boolean): HTMLElement | undefined
  rowOf(line: Line, draws = false) {
    const index = this.#indexOf(line)
    const chunk = this.#chunks[Math.floor(index / together)]
    if (!chunk) return
    if (draws) this.draw(chunk)
    return chunk.children[index % together] as HTMLElement | undefined
  }

  /** Draws a line again, if it is there. */
  again(line: Line) {
    const index = this.#indexOf(line)
    const row = this.rowOf(line)
    row?.replaceWith(this.#row(this.#rows[index] as Row, index))
  }

  /** The line that is at a row, and for two of them the one that is there now. */
  lineAt(row: Element, side: 'before' | 'after' = 'after'): Line | undefined {
    const one = this.#rows[Number((row as HTMLElement).dataset.row)]
    if (!one) return
    if (one.kind === 'pair') return side === 'after' ? (one.right ?? one.left) : one.left
    return isLine(one) ? one : undefined
  }

  /** The line that the keyboard goes to first. */
  #stop: Line | undefined

  /** The keyboard goes on from here. */
  set stop(line: Line) {
    const before = this.#stop
    this.#stop = line
    for (const one of [before, line])
      for (const number of (one && this.rowOf(one)?.querySelectorAll('button.number')) ?? [])
        (number as HTMLElement).tabIndex = one === line ? 0 : -1
  }

  /** The next row with a line, which is drawn if it isn't yet. */
  rowNextTo(row: Element, by: 1 | -1): HTMLElement | undefined {
    for (
      let index = Number((row as HTMLElement).dataset.row) + by;
      index >= 0 && index < this.#rows.length;
      index += by
    ) {
      const one = this.#rows[index] as Row
      if (one.kind === 'gap' || one.kind === 'note') continue
      const chunk = this.#chunks[Math.floor(index / together)] as HTMLElement
      this.draw(chunk)
      return chunk.children[index % together] as HTMLElement
    }
  }

  /** The line with this number, or the next one that is there. */
  lineOf({ side, number }: { side: 'before' | 'after'; number: number }) {
    return this.file.items.find(
      (item): item is Line => isLine(item) && (item[side] ?? -1) >= number,
    )
  }

  #indexOf(line: Line) {
    this.#places ??= new Map(
      this.#rows.flatMap((row, index) =>
        row.kind === 'pair'
          ? [row.left, row.right].flatMap((one) => (one ? [[one, index] as const] : []))
          : isLine(row)
            ? [[row, index] as const]
            : [],
      ),
    )
    return this.#places.get(line) ?? -1
  }

  #row(row: Row, index: number) {
    const element = this.#draw(row)
    const lines = row.kind === 'pair' ? [row.left, row.right] : isLine(row) ? [row] : []
    for (const line of new Set(lines)) if (line) element.append(...this.#given.below(line))
    element.dataset.row = String(index)
    return element
  }

  #draw(row: Row) {
    if (row.kind === 'gap') {
      const words = `${count(row.lines)} ${row.lines === 1 ? 'line' : 'lines'} as before`
      return make('div', 'gap small quiet', words)
    }
    if (row.kind === 'note') return make('div', 'note small quiet', row.text)
    if (row.kind === 'pair') {
      const element = make('div', 'row')
      element.append(...this.#cells(row.left, 'before'), ...this.#cells(row.right, 'after'))
      return element
    }
    const element = make('div', `row ${row.kind}`)
    if (this.look.columns === 2)
      element.append(...this.#cells(row, 'before'), ...this.#cells(row, 'after'))
    else element.append(...this.#cells(row, 'after'))
    return element
  }

  #cells(line: Line | undefined, side: 'before' | 'after') {
    if (!line) return [make('span', 'number none'), make('span', 'code none')]
    const at = String(line[side] ?? numberOf(line))
    const number = make('button', `number ${line.kind}`, at)
    number.type = 'button'
    number.dataset.side = side
    number.setAttribute('aria-label', `Comment on ${added[line.kind]}line ${at}`)
    this.#stop ??= line
    number.tabIndex = this.#stop === line ? 0 : -1
    const code = this.#code(line)
    if (this.#given.isMarked(line)) for (const one of [number, code]) one.classList.add('marked')
    return [number, code]
  }

  #code(line: Line) {
    const code = make('span', `code ${line.kind}`)
    const text = visibly(line.text)
    const hits = this.#given.hitsIn(line)
    // A character that Flab writes out moves the others, so these places would be wrong.
    const differs = text === line.text ? line.differs : undefined
    code.append(...drawn(text, this.#coloured().get(line) ?? [], differs, hits))
    return code
  }

  /** What each line is made of. What is open at the end of one goes on in the next, on each side. */
  #coloured() {
    if (this.#pieces) return this.#pieces
    this.#pieces = new Map()
    const syntax = this.#syntax
    if (!syntax) return this.#pieces
    let before: Open | undefined
    let after: Open | undefined
    for (const item of this.file.items) {
      if (!isLine(item)) {
        before = after = undefined
        continue
      }
      const { pieces, open } = syntax.read(
        visibly(item.text),
        item.kind === 'removed' ? before : after,
      )
      this.#pieces.set(item, pieces)
      if (item.kind !== 'added') before = open
      if (item.kind !== 'removed') after = open
    }
    return this.#pieces
  }
}

/** Whose part of the page this is. */
export const parts = new WeakMap<Element, FileView>()

/** One line with its colours, with what differs in it and with what was searched. */
function* drawn(
  text: string,
  pieces: readonly Piece[],
  differs: readonly [number, number] | undefined,
  hits: readonly { from: number; to: number; isCurrent: boolean }[],
) {
  const ends = new Set([0, text.length, ...(differs ?? [])])
  for (const { from, to } of [...pieces, ...hits]) ends.add(from).add(to)
  const places = [...ends].sort((a, b) => a - b)
  let piece = 0
  for (let index = 0; index < places.length - 1; index++) {
    const from = places[index] as number
    const to = places[index + 1] as number
    while ((pieces[piece]?.to ?? Number.POSITIVE_INFINITY) <= from) piece++
    const part = pieces[piece]
    const hit = hits.find((one) => one.from <= from && from < one.to)
    const names = [
      part && part.from <= from && (part.part === 'number' ? 'number-in-code' : part.part),
      differs && differs[0] <= from && from < differs[1] && 'differs',
      hit && (hit.isCurrent ? 'hit current' : 'hit'),
    ].filter(Boolean)
    const words = text.slice(from, to)
    yield names.length > 0 ? make(hit ? 'mark' : 'span', names.join(' '), words) : words
  }
}

export { setText }
