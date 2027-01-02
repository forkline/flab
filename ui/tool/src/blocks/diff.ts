import { colours, languageOfFile, type Piece } from '../syntax.ts'
import { visibly } from '../visibly.ts'
import { type Block, type BlockOptions, createBlock } from './block.ts'
import { colouredLine } from './code.ts'
import { make, setChildren, setText } from './dom.ts'
import { type Diff, parseDiff, type Row } from './parse-diff.ts'
import { virtualRows } from './virtual.ts'

export { hunksOf, patchOf } from './patch.ts'

export interface DiffOptions extends BlockOptions {
  /** Without the list of files, such as for a change to one file. */
  files?: boolean
  /**
   * For a short diff, such as one of many on a page: it is as high as its lines, and all of them stay
   * there. So the browser's own search finds them, and nothing is drawn while a person scrolls. A diff
   * of more than 200 lines scrolls anyway.
   */
  short?: boolean
  /**
   * For what a person has to agree to: no line is cut and no row is left for later, however long it
   * is. So it is `short` at any length.
   */
  whole?: boolean
}

export interface DiffBlock extends Block<string, DiffOptions> {
  /** Goes a number of files forward, or back if it's negative. The keys `n` and `p` do the same. */
  goTo(files: number): void
}

const rowHeight = 20
const mostInShort = 200
const count = (value: number) => value.toLocaleString('en')

/** Files with added and removed lines, from the output of `git diff`. */
export function diff(place: Element, options: DiffOptions = {}): DiffBlock {
  const body = make('div', 'flab-scrolls flab-files')
  const nav = make('nav')
  const total = make('p', 'flab-small')
  const files = make('ul')
  const keys = make('p', 'flab-small flab-keys')
  const scroller = make('div', 'flab-scroller scroller')
  nav.setAttribute('aria-label', 'Changed files')
  scroller.tabIndex = 0
  scroller.setAttribute('role', 'region')
  keys.append(make('kbd', '', 'n'), ' next file, ', make('kbd', '', 'p'), ' previous')
  nav.append(total, files, keys)

  let source: string | undefined
  let diff: Diff = { rows: [], files: [], width: 0 }
  let piecesOf = coloursOf([])
  let current = -1
  /** With all rows, if it is short. */
  const all = make('div', 'flab-rows')

  const virtual = virtualRows({
    scroller,
    rowHeight,
    draw: (index, old) => old ?? drawRow(diff.rows[index] as Row, piecesOf(index)),
  })
  scroller.append(virtual.element)
  body.append(nav, scroller)

  /** The last file that begins at or above the top of the visible part. */
  function mark() {
    const top = Math.ceil(scroller.scrollTop / rowHeight)
    const next = diff.files.findLastIndex((file) => file.row <= top)
    if (next === current) return
    files.children[current]?.firstElementChild?.removeAttribute('aria-current')
    files.children[next]?.firstElementChild?.setAttribute('aria-current', 'true')
    current = next
  }

  function show(index: number) {
    const file = diff.files[index]
    if (!file) return
    virtual.scrollTo(file.row, 'top')
    // The scroll event comes a frame later, too late for the next key press.
    mark()
  }

  function goTo(steps: number) {
    show(current + steps)
    const { offsetTop = 0, offsetHeight = 0 } = (files.children[current] as HTMLElement) ?? {}
    const top = offsetTop - files.offsetTop
    if (top < files.scrollTop) files.scrollTop = top
    const below = top + offsetHeight - files.clientHeight
    if (below > files.scrollTop) files.scrollTop = below
  }

  /** By path, so that a button never turns into the one of another file. */
  let fileItems = new Map<string, HTMLLIElement>()

  function listFiles() {
    const [added, removed] = [make('span', 'added'), make('span', 'removed')]
    added.textContent = `+${count(diff.files.reduce((sum, file) => sum + file.added, 0))}`
    removed.textContent = `−${count(diff.files.reduce((sum, file) => sum + file.removed, 0))}`
    total.replaceChildren(
      `${count(diff.files.length)} ${diff.files.length === 1 ? 'file' : 'files'} `,
      added,
      ' ',
      removed,
    )
    const next = new Map<string, HTMLLIElement>()
    diff.files.forEach((file, index) => {
      let key = file.path
      // A patch of several commits can have a file more than once.
      while (next.has(key)) key += '\n'
      let item = fileItems.get(key)
      if (!item) {
        item = make('li')
        const added = make('button')
        const path = make('span', 'flab-path')
        path.append(make('bdi', '', visibly(file.path)))
        added.type = 'button'
        added.title = file.path
        added.append(path, make('span', 'added'), make('span', 'removed'))
        item.append(added)
      }
      const button = item.firstElementChild as HTMLButtonElement
      const [, plus, minus] = button.children as unknown as [Element, Element, Element]
      setText(plus, `+${file.added}`)
      setText(minus, `−${file.removed}`)
      button.onclick = () => show(index)
      next.set(key, item)
    })
    fileItems = next
    // It is marked anew.
    for (const item of next.values()) item.firstElementChild?.removeAttribute('aria-current')
    setChildren(files, [...next.values()])
    current = -1
  }

  scroller.addEventListener('scroll', mark, { passive: true })
  body.addEventListener('keydown', (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return
    if (event.key !== 'n' && event.key !== 'p') return
    event.preventDefault()
    goTo(event.key === 'n' ? 1 : -1)
  })

  const block = createBlock<string, DiffOptions>(place, 'diff', style, options, {
    body,
    scrollers: [scroller],
    isEmpty: (patch) => patch === null || patch.trim() === '',
    changed: ({ short, whole }) => {
      if (short !== undefined || whole !== undefined) source = undefined
    },
    draw(patch, { label, files: hasList = true, short, whole }) {
      scroller.setAttribute('aria-label', label ?? 'Diff')
      nav.hidden = !hasList
      if (patch === source) return
      const before = diff.files[current]
      const offset = scroller.scrollTop - (before?.row ?? 0) * rowHeight
      const focused = files.contains(document.activeElement) ? document.activeElement : null
      source = patch
      diff = parseDiff(patch, whole)
      if (diff.files.length === 0) throw new Error("It isn't the output of git diff.")
      piecesOf = coloursOf(diff.rows)
      listFiles()
      const isShort = whole === true || (short === true && diff.rows.length <= mostInShort)
      body.classList.toggle('short', isShort)
      if (isShort) {
        // Nothing to scroll to, so there is nothing for the keyboard here.
        scroller.removeAttribute('tabindex')
        all.replaceChildren(...diff.rows.map((row, index) => drawShort(row, piecesOf(index))))
        scroller.replaceChildren(all)
        return
      }
      if (!virtual.element.isConnected) {
        scroller.tabIndex = 0
        scroller.replaceChildren(virtual.element)
      }
      virtual.element.style.minWidth = `calc(${diff.width}ch + 120px)`
      // Everything is drawn again, because a row can hold another line now.
      virtual.update(0)
      virtual.update(diff.rows.length)
      // Stay at the same file when files before it grew.
      const same = before && diff.files.find(({ path }) => path === before.path)
      if (same) virtual.setTop(same.row * rowHeight + offset)
      mark()
      // Its file is gone. Never to another one, so that `Enter` doesn't show something else.
      if (focused && !focused.isConnected) scroller.focus({ preventScroll: true })
    },
    remove: virtual.remove,
  })
  return { ...block, goTo }
}

/** The pieces of each row that have a colour. Nothing is read before it is asked for. */
function coloursOf(rows: readonly Row[]): (index: number) => readonly Piece[] {
  const all = new Map<number, () => readonly Piece[]>()
  let path = ''
  let first = 0
  let lines: Parameters<typeof colours>[0][number][] = []
  const end = () => {
    const language = lines.length > 0 && languageOfFile(path)
    if (language) {
      const read = colours(lines, language)
      const from = first
      for (let index = 0; index < lines.length; index++) all.set(from + index, () => read(index))
    }
    lines = []
  }
  rows.forEach(({ type, text }, index) => {
    if (type === 'same' || type === 'added' || type === 'removed') {
      if (lines.length === 0) first = index
      lines.push({ kind: type, text: visibly(text) })
      return
    }
    end()
    if (type === 'file') path = text
  })
  end()
  return (index) => all.get(index)?.() ?? []
}

/** What a line says, with its colours. */
function words(text: string, pieces: readonly Piece[]) {
  const element = make('span', 'text')
  element.append(...colouredLine(visibly(text), pieces))
  return element
}

function drawRow({ type, text, before, after }: Row, pieces: readonly Piece[]) {
  // The run viewer's tests and its benchmark look for `row`, `file`, `text` and `scroller`.
  const row = make('div', `row ${type}`)
  row.append(
    make('span', 'flab-line-number', before === undefined ? '' : String(before)),
    make('span', 'flab-line-number', after === undefined ? '' : String(after)),
    words(text, pieces),
  )
  return row
}

/** With one number and as few boxes as possible, because a page can have many of these. */
function drawShort({ type, text, before, after }: Row, pieces: readonly Piece[]) {
  const row = make('div', `row ${type}`)
  const number = make('span', 'flab-line-number', String(after ?? before ?? ''))
  row.append(number, words(text, pieces))
  return row
}

const style = `
.flab-diff .flab-files { flex-direction: row; gap: 12px; }
.flab-diff nav { display: flex; flex: 0 0 250px; flex-direction: column; min-width: 0; font-size: var(--flab-type-size-small); }
.flab-diff nav p { padding: 6px 10px; color: var(--flab-text-quiet); }
.flab-diff kbd { color: var(--flab-text); font-family: var(--flab-type-code); font-size: var(--flab-type-size-code); }
.flab-diff ul { flex: 1; overflow-y: auto; border-block: 1px solid var(--flab-line); }
/* Skips layout for files that are scrolled out of view. */
.flab-diff li { content-visibility: auto; contain-intrinsic-height: 30px; }
.flab-diff li button {
  display: flex; align-items: center; gap: 6px; width: 100%; min-height: 30px; padding: 0 10px;
  border-radius: min(8px, var(--flab-shape-item));
}
.flab-diff li button:hover { background: var(--flab-quiet); }
.flab-diff li button[aria-current] { background: var(--flab-selected-fill); }
/* Cuts the start of a long path instead of the file name. */
.flab-diff .flab-path { flex: 1; overflow: hidden; direction: rtl; text-align: left; text-overflow: ellipsis; white-space: nowrap; }
.flab-diff nav .added { color: var(--flab-added-text); }
.flab-diff nav .removed { color: var(--flab-removed-text); }
.flab-diff .flab-scroller {
  flex: 1; border-radius: var(--flab-shape-item); background: var(--flab-code);
  font: var(--flab-type-size-code) / ${rowHeight}px var(--flab-type-code); font-variant-ligatures: none; overflow-wrap: normal;
}
.flab-diff .flab-rows { contain: strict; }
.flab-diff .row { display: flex; height: ${rowHeight}px; margin: 0; padding: 0; white-space: pre; }
.flab-diff .row > * { font: inherit; }
.flab-diff .flab-line-number { flex: 0 0 48px; padding-right: 8px; color: var(--flab-text-quiet); text-align: right; -webkit-user-select: none; user-select: none; }
.flab-diff .text::before { display: inline-block; width: 2ch; content: ''; }
.flab-diff .row.added { background: var(--flab-added-fill); }
.flab-diff .row.added .flab-line-number, .flab-diff .row.added .text::before { color: var(--flab-added-text); }
.flab-diff .row.added .text::before { content: '+'; }
.flab-diff .row.removed { background: var(--flab-removed-fill); }
.flab-diff .row.removed .flab-line-number, .flab-diff .row.removed .text::before { color: var(--flab-removed-text); }
.flab-diff .row.removed .text::before { content: '−'; }
.flab-diff .row.file { background: var(--flab-quiet); font-weight: 600; }
.flab-diff .row:is(.hunk, .note) { color: var(--flab-text-quiet); }
/* A long line goes on below, because nobody sees that a small box scrolls sideways. */
.flab-diff .short .flab-scroller { max-height: none; overflow: visible; }
.flab-diff .short .flab-rows { contain: none; }
.flab-diff .short .row {
  display: block; height: auto; padding-left: calc(44px + 2ch); text-indent: calc(-44px - 2ch);
  overflow-wrap: anywhere; white-space: pre-wrap;
}
.flab-diff .short .flab-line-number { display: inline-block; width: 44px; text-indent: 0; }
.flab-diff .short .text::before { display: inline; content: '  '; }
.flab-diff .short .row.added .text::before { content: '+ '; }
.flab-diff .short .row.removed .text::before { content: '− '; }
@container (width < 600px) {
  .flab-diff nav { display: none; }
  .flab-diff .flab-line-number:first-child { display: none; }
  .flab-diff .short .flab-line-number { display: inline-block; }
}
`
