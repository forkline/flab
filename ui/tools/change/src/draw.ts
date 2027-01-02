import { colouredLine } from '@forkline/flab-tool/code'
import { colours, languageOfFile, type Piece } from '@forkline/flab-tool/syntax'
import { visibly } from '@forkline/flab-tool/visibly'
import {
  type File,
  type Gap,
  type Item,
  isLine,
  type Line,
  numberOf,
  type Pair,
  pairsOf,
  widthOf,
} from './files.ts'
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
  /** Somebody wants the lines of a gap. */
  onOpen(view: FileView, gap: Gap, button: HTMLButtonElement): void
  /** The last lines are drawn, and the file may have more. */
  onEnd(view: FileView): void
}

const added = { same: '', added: 'added ', removed: 'removed ' } as const

/** One file: its head, which stays in view, and its lines, which are drawn when they come near. */
export class FileView {
  readonly element = make('section', 'file')
  readonly #fold = make('button', 'fold')
  readonly #seen = make('input')
  readonly #body = make('div', 'lines')
  #rows: Row[]
  readonly #chunks: HTMLElement[] = []
  #pieces: Map<Line, () => readonly Piece[]> | undefined
  #places: Map<Line, number> | undefined

  /** The same one after it was read anew. */
  file: File
  readonly look: Look
  readonly #given: Given

  constructor(file: File, look: Look, given: Given) {
    this.file = file
    this.look = look
    this.#given = given
    this.#rows = this.#rowsOf(file.items)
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
    this.#setWidth()
    for (let from = 0; from < this.#rows.length; from += together) this.#addPart(from)
  }

  #rowsOf(items: Item[]): Row[] {
    return this.look.columns === 2 ? pairsOf(items) : items
  }

  #setWidth() {
    if (!this.look.wraps)
      this.#body.style.setProperty('--width', `${widthOf(this.file.items) + 2}ch`)
  }

  #addPart(from: number) {
    const chunk = make('div', 'part')
    chunk.style.height = `${this.#guess(from)}px`
    chunk.dataset.from = String(from)
    this.#chunks.push(chunk)
    this.#body.append(chunk)
    parts.set(chunk, this)
    this.#given.near.observe(chunk)
    return chunk
  }

  #fill(chunk: HTMLElement, from: number) {
    const first = Number(chunk.dataset.from)
    const rows = this.#rows.slice(from, first + together)
    chunk.append(...rows.map((row, index) => this.#row(row, from + index)))
    chunk.style.height = ''
    this.#given.near.unobserve(chunk)
    if (first + together >= this.#rows.length) this.#given.onEnd(this)
  }

  /** Says again that the last lines are drawn, for a file that was read anew. */
  seenEnd() {
    if (this.#chunks.at(-1)?.childElementCount) this.#given.onEnd(this)
  }

  /** Takes over what the file has now. The rows above the first that differs stay as they are. */
  show(items: Item[]) {
    const old = this.#rows
    this.file.items = items
    this.#rows = this.#rowsOf(items)
    this.#places = undefined
    this.#pieces = undefined
    this.#setWidth()
    let same = 0
    while (same < old.length && isSameRow(old[same] as Row, this.#rows[same])) same++
    const drawn = this.#chunks.map((chunk) => chunk.childElementCount > 0)
    const first = Math.floor(same / together)
    // Nothing is measured until all are there, or the page would scroll by itself.
    for (const chunk of this.#chunks.splice(first + 1)) {
      this.#given.near.unobserve(chunk)
      chunk.remove()
    }
    for (let from = first * together; from < this.#rows.length; from += together) {
      const index = from / together
      const chunk = this.#chunks[index] ?? this.#addPart(from)
      if (index === first && drawn[index]) {
        while (chunk.childElementCount > same - from) chunk.lastElementChild?.remove()
        this.#fill(chunk, same)
        continue
      }
      // What was pressed is drawn, and what was before.
      if (index === first || drawn[index]) this.#fill(chunk, from)
      else chunk.style.height = `${this.#guess(from)}px`
    }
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
    this.#fill(chunk, Number(chunk.dataset.from))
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
      if (!this.file.whole) return make('div', 'gap small quiet', words)
      const button = make('button', 'gap small quiet', words)
      button.type = 'button'
      button.title = 'Show them'
      button.dataset.from = String(row.from)
      button.onclick = () => this.#given.onOpen(this, row, button)
      return button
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
    const marks = differs ? [{ from: differs[0], to: differs[1], name: 'differs' }] : []
    const found = hits.map(({ isCurrent, ...hit }) => ({
      ...hit,
      name: isCurrent ? 'hit current' : 'hit',
    }))
    code.append(...colouredLine(text, this.#coloured().get(line)?.() ?? [], marks, found))
    return code
  }

  /** What each line is made of, which is read when somebody asks for it. */
  #coloured() {
    if (this.#pieces) return this.#pieces
    const all = new Map<Line, () => readonly Piece[]>()
    this.#pieces = all
    const language = languageOfFile(this.file.path)
    if (!language) return all
    let lines: Line[] = []
    const end = () => {
      const read = colours(
        lines.map(({ kind, text }) => ({ kind, text: visibly(text) })),
        language,
      )
      for (const [index, line] of lines.entries()) all.set(line, () => read(index))
      lines = []
    }
    for (const item of this.file.items) {
      if (isLine(item)) lines.push(item)
      else end()
    }
    end()
    return all
  }
}

function isSameRow(a: Row, b: Row | undefined) {
  if (a.kind === 'pair') return b?.kind === 'pair' && a.left === b.left && a.right === b.right
  if (a.kind === 'gap') return b?.kind === 'gap' && a.from === b.from && a.lines === b.lines
  return a === b
}

/** Whose part of the page this is. */
export const parts = new WeakMap<Element, FileView>()

export { setText }
