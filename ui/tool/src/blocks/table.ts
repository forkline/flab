import { type Block, type BlockOptions, createBlock, hasNoRows } from './block.ts'
import { make, newId, setAttribute, setChildren, setText } from './dom.ts'
import { amountOf, type Format, fieldOf, format, keysOf, once, timeOf, unknown } from './format.ts'
import { titleOf } from './names.ts'
import { setPill, type Tones } from './tone.ts'
import { virtualRows } from './virtual.ts'

export interface Column extends Format, Tones {
  /** A field of the row, such as `status` or `metadata.name`. */
  field: string
  /** The words above the column. The field's name if you leave it out. */
  title?: string
  /** Shows the value as a state: a word with a colour. */
  state?: boolean
}

export interface TableOptions<Row = object> extends BlockOptions {
  /** Which fields to show, in this order. A name alone is enough. */
  columns: readonly (string | Column)[]
  /** The field that tells rows apart. */
  id?: string
  /** The field to sort by at first, with a `-` in front for the largest first. */
  sort?: string
  /** The id of the selected row. */
  selected?: string | null
  /**
   * Keeps the first column in place while the rest scrolls sideways, lets text take two lines, and
   * shows that there is more to the side. For a narrow place.
   */
  keepFirst?: boolean
  /** With this, rows can be selected. */
  onSelect?(row: Row): void
}

const rowHeight = 44
const collator = once(() => new Intl.Collator('en', { numeric: true, sensitivity: 'base' }))

/** Rows and columns, with sorting and a selection. Made for thousands of rows. */
export function table<Row extends object>(
  place: Element,
  options: TableOptions<Row>,
): Block<readonly Row[], TableOptions<Row>> {
  const id = newId()
  const body = make('div', 'flab-scrolls')
  const scroller = make('div', 'flab-scroller')
  const head = make('div', 'flab-head')
  scroller.tabIndex = 0
  head.setAttribute('role', 'row')
  head.setAttribute('aria-rowindex', '1')

  let columns: Column[] = []
  let source: readonly Row[] = []
  let rows: readonly Row[] = []
  let keys: string[] = []
  let sort = readSort(options.sort)
  let selected = options.selected ?? undefined
  /** The row that the arrow keys are on. */
  let active: string | undefined
  let widths: number[] = []
  let onSelect = options.onSelect
  let keepFirst = options.keepFirst === true

  const virtual = virtualRows({ scroller, rowHeight, draw: drawRow })
  virtual.element.setAttribute('role', 'rowgroup')
  scroller.append(head, virtual.element)
  body.append(scroller)

  function drawRow(index: number, old?: HTMLElement) {
    const element = old ?? make('div', 'flab-row')
    const row = rows[index] as Row
    const key = keys[index]
    if (element.children.length !== columns.length) {
      element.replaceChildren(
        ...columns.map((_, at) => {
          const cell = make('div', 'flab-cell')
          cell.append(make('span'))
          cell.setAttribute('role', at === 0 ? 'rowheader' : onSelect ? 'gridcell' : 'cell')
          return cell
        }),
      )
    }
    columns.forEach((column, at) => {
      const cell = element.children[at] as HTMLElement
      const words = cell.firstElementChild as HTMLElement
      const text = format(fieldOf(row, column.field), column)
      if (column.state) {
        words.className = 'flab-pill'
        setPill(words, text, column.tones)
      } else {
        words.className = text === unknown ? 'flab-quiet' : ''
        words.removeAttribute('data-tone')
        setText(words, text)
      }
      // The rest of a value that is cut off.
      setAttribute(cell, 'title', text.length > 12 ? text : undefined)
      cell.classList.toggle('flab-end', isNumber(column))
    })
    element.id = `${id}-${index}`
    element.dataset.index = String(index)
    element.setAttribute('role', 'row')
    element.setAttribute('aria-rowindex', String(index + 2))
    setAttribute(element, 'aria-selected', onSelect ? String(key === selected) : undefined)
    element.classList.toggle('flab-active', key === active)
    return element
  }

  const numeric = new Set<string>()
  const isNumber = (column: Column) => !column.state && numeric.has(column.field)

  /** By field, so that a press isn't lost when new data arrives during it. */
  const headCells = new Map<string, HTMLElement>()

  function drawHead() {
    const cells = columns.map((column) => {
      let cell = headCells.get(column.field)
      if (!cell) {
        cell = make('div', 'flab-cell')
        const added = make('button')
        added.type = 'button'
        added.dataset.field = column.field
        cell.append(added)
        headCells.set(column.field, cell)
      }
      const button = cell.firstElementChild as HTMLButtonElement
      setText(button, column.title ?? titleOf(column.field))
      button.onclick = () => {
        const down = sort?.field === column.field ? sort.down : undefined
        // Smallest first, largest first, and then the order of the data again.
        sort = down === true ? undefined : { field: column.field, down: down === false }
        arrange()
        virtual.update(rows.length)
        virtual.setTop(0)
        markSort()
        markActive()
      }
      cell.setAttribute('role', 'columnheader')
      cell.classList.toggle('flab-end', isNumber(column))
      return cell
    })
    setChildren(head, cells)
    markSort()
  }

  function markSort() {
    columns.forEach((column, at) => {
      const sorted = sort?.field === column.field ? sort : undefined
      setAttribute(
        head.children[at] as Element,
        'aria-sort',
        sorted && (sorted.down ? 'descending' : 'ascending'),
      )
    })
  }

  /** Puts the rows in order. Unknown values come last, whichever way it is sorted. */
  function arrange() {
    const sourceKeys = keysOf(source, options.id)
    if (!sort) {
      rows = source
      keys = sourceKeys
      return
    }
    const { field, down } = sort
    const column = columns.find((column) => column.field === field)
    const dated = ['date', 'time', 'age'].includes(column?.format ?? '')
    const entries = source.map((row, index) => {
      const value = fieldOf(row, field)
      const number = dated ? timeOf(value) : amountOf(value)
      const missing = value === undefined || value === null || value === ''
      return { index, number, missing, text: number === undefined ? format(value, column) : '' }
    })
    entries.sort((a, b) => {
      if (a.missing || b.missing) return Number(a.missing) - Number(b.missing) || a.index - b.index
      const order =
        a.number !== undefined && b.number !== undefined
          ? a.number - b.number
          : a.number !== undefined || b.number !== undefined
            ? Number(a.number === undefined) - Number(b.number === undefined)
            : collator().compare(a.text, b.text)
      return (down ? -order : order) || a.index - b.index
    })
    rows = entries.map(({ index }) => source[index] as Row)
    keys = entries.map(({ index }) => sourceKeys[index] as string)
  }

  /** Columns get room for what is in them, judged by the first thousand rows. */
  function measure() {
    const sample = source.slice(0, 1_000)
    numeric.clear()
    widths = columns.map((column, at) => {
      const title = column.title ?? titleOf(column.field)
      let longest = title.length + 2
      let numbers = 0
      let others = 0
      for (const row of sample) {
        const value = fieldOf(row, column.field)
        const text = format(value, column)
        longest = Math.max(longest, Math.min(48, text.length))
        if (value === undefined || value === null) continue
        if (typeof value !== 'string' && amountOf(value) !== undefined) numbers++
        else others++
      }
      if (numbers > 0 && others === 0) numeric.add(column.field)
      // Never narrower than before, so that an update doesn't move the columns back and forth.
      return Math.max(longest, widths[at] ?? 0)
    })
    const least = columns.map((column, at) => {
      const width = widths[at] as number
      // A state has room around its word.
      if (column.state) return width + 3
      return isNumber(column) ? width : Math.min(width, 16)
    })
    // A first column that stays must leave room for the others.
    const rooms = least.map((width, at) =>
      keepFirst && at === 0 ? `min(${room(width)}, 40cqw)` : room(width),
    )
    const tracks = rooms.map((room, at) => `minmax(${room}, ${widths[at]}fr)`)
    scroller.style.setProperty('--flab-columns', tracks.join(' '))
    scroller.style.setProperty('--flab-least', `calc(${rooms.join(' + ') || '0px'})`)
  }

  const indexOf = (key: string | undefined) => (key === undefined ? -1 : keys.indexOf(key))

  function markActive() {
    const index = indexOf(active)
    const drawn = onSelect && index >= 0 && virtual.isDrawn(index)
    setAttribute(scroller, 'aria-activedescendant', drawn ? `${id}-${index}` : undefined)
  }

  function choose(index: number) {
    const row = rows[index]
    if (!onSelect || !row) return
    active = keys[index]
    selected = active
    virtual.update(rows.length)
    markActive()
    onSelect(row)
  }

  /** The row that the press began on. Rows stay in their places while others move into them. */
  let pressed: string | undefined
  const rowOf = (event: Event) => (event.target as Element).closest<HTMLElement>('.flab-row')
  scroller.addEventListener('pointerdown', (event) => {
    pressed = keys[Number(rowOf(event)?.dataset.index)]
  })
  scroller.addEventListener('click', (event) => {
    const row = rowOf(event)
    // Somebody who selects text to copy it doesn't mean the row.
    if (!row || getSelection()?.isCollapsed === false) return
    const index = Number(row.dataset.index)
    // Another row came under the pointer before it was let go.
    if (event.detail > 0 && keys[index] !== pressed) return
    choose(index)
  })
  scroller.addEventListener('scroll', markActive, { passive: true })
  function markSides() {
    const { scrollLeft, clientWidth, scrollWidth } = scroller
    body.toggleAttribute('data-more', keepFirst && scrollLeft + clientWidth < scrollWidth - 1)
    body.toggleAttribute('data-scrolled', keepFirst && scrollLeft > 0)
  }
  scroller.addEventListener('scroll', markSides, { passive: true })
  const sized = new ResizeObserver(markSides)
  sized.observe(scroller)
  sized.observe(virtual.element)
  scroller.addEventListener('focus', () => {
    if (!onSelect || indexOf(active) >= 0) return
    const index = indexOf(selected)
    active = keys[index >= 0 ? index : virtual.firstVisible()]
    virtual.update(rows.length)
    markActive()
  })
  scroller.addEventListener('keydown', (event) => {
    if (!onSelect || event.target !== scroller) return
    if (event.ctrlKey || event.metaKey || event.altKey) return
    const page = Math.max(1, Math.floor(scroller.clientHeight / rowHeight) - 2)
    const now = indexOf(active)
    const next = {
      ArrowDown: now + 1,
      ArrowUp: now - 1,
      PageDown: now + page,
      PageUp: now - page,
      Home: 0,
      End: rows.length - 1,
    }[event.key]
    if (next !== undefined) {
      event.preventDefault()
      const index = Math.max(0, Math.min(rows.length - 1, next))
      active = keys[index]
      virtual.scrollTo(index, 'nearest')
      virtual.update(rows.length)
      markActive()
    } else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      choose(now)
    }
  })

  function setColumns(next: TableOptions<Row>['columns']) {
    columns = next.map((column) => (typeof column === 'string' ? { field: column } : column))
    widths = []
  }
  setColumns(options.columns)

  return createBlock<readonly Row[], TableOptions<Row>>(place, 'table', style, options, {
    body,
    scrollers: [scroller],
    isEmpty: hasNoRows,
    changed(changes) {
      if (changes.columns) setColumns(changes.columns)
      if ('selected' in changes) selected = changes.selected ?? undefined
      if ('sort' in changes) sort = readSort(changes.sort)
      if ('id' in changes) options = { ...options, id: changes.id }
      if ('onSelect' in changes) onSelect = changes.onSelect
      if ('keepFirst' in changes) keepFirst = changes.keepFirst === true
    },
    draw(data, { label }) {
      // In the order of the data, new rows above don't move what you're reading. In a sorted table
      // rows move by themselves, so there only the scroll position stays.
      const index = virtual.firstVisible()
      const anchor = !sort && index > 0 ? keys[index] : undefined
      const offset = scroller.scrollTop - index * rowHeight
      source = data
      measure()
      arrange()
      scroller.setAttribute('role', onSelect ? 'grid' : 'table')
      scroller.setAttribute('aria-rowcount', String(rows.length + 1))
      setAttribute(scroller, 'aria-label', label ?? 'Table')
      drawHead()
      virtual.update(rows.length)
      const moved = indexOf(anchor)
      if (moved >= 0 && moved !== index) virtual.setTop(moved * rowHeight + offset)
      markActive()
      body.classList.toggle('flab-keeps', keepFirst)
      markSides()
    },
    remove() {
      sized.disconnect()
      virtual.remove()
    },
  })
}

const readSort = (sort: string | undefined) =>
  sort ? { field: sort.replace(/^-/, ''), down: sort.startsWith('-') } : undefined

const room = (letters: number) => `calc(${letters}ch + 28px)`

const style = `
.flab-table .flab-scroller { font-variant-numeric: tabular-nums; }
.flab-table :is(.flab-head, .flab-row) {
  display: grid; grid-template-columns: var(--flab-columns); width: 100%; min-width: var(--flab-least);
}
.flab-table .flab-head {
  position: sticky; z-index: 1; top: 0; border-bottom: 1px solid var(--flab-line); background: var(--flab-panel);
}
.flab-table .flab-rows { min-width: var(--flab-least); contain: strict; }
.flab-table .flab-row { height: ${rowHeight}px; border-bottom: 1px solid var(--flab-line); }
.flab-table .flab-row:last-child { border-color: transparent; }
.flab-table .flab-cell { align-content: center; min-width: 0; padding: 0 14px; }
.flab-table .flab-cell > span { display: block; overflow: hidden; text-overflow: ellipsis; unicode-bidi: isolate; white-space: nowrap; }
.flab-table .flab-cell > .flab-pill { display: inline-block; }
.flab-table .flab-row > .flab-cell:first-child { font-weight: 600; }
.flab-table .flab-end { text-align: right; }
.flab-table .flab-head button {
  width: calc(100% + 16px); min-height: 44px; margin: 0 -8px; padding: 0 8px; overflow: hidden;
  color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); font-weight: 600;
  text-overflow: ellipsis; white-space: nowrap;
}
.flab-table .flab-head button:hover { color: var(--flab-text); }
.flab-table [aria-sort=ascending] button::after { content: ' ↑' / ''; }
.flab-table [aria-sort=descending] button::after { content: ' ↓' / ''; }
.flab-table [role=grid] .flab-row:hover { background: var(--flab-quiet); }
.flab-table [role=grid] .flab-row[aria-selected=true] { background: var(--flab-selected-fill); }
.flab-table [role=grid]:focus-visible .flab-active { outline: 2px solid var(--flab-selected-text); outline-offset: -2px; }
.flab-table [role=grid]:focus-visible { outline-color: var(--flab-line); }
.flab-table .flab-keeps { position: relative; }
.flab-table .flab-keeps .flab-cell > span {
  display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-height: 1.3; white-space: normal;
}
.flab-table .flab-keeps .flab-cell > .flab-pill { display: inline-block; white-space: nowrap; }
.flab-table .flab-keeps .flab-cell:first-child { position: sticky; z-index: 1; left: 0; align-self: stretch; background: var(--flab-panel); }
.flab-table .flab-keeps[data-scrolled] .flab-cell:first-child { border-right: 1px solid var(--flab-line); }
.flab-table .flab-keeps[data-more]::after {
  content: '›' / ''; position: absolute; z-index: 2; top: 0; right: 0; bottom: 1.6em; display: flex; align-items: flex-start;
  justify-content: flex-end; width: 24px; padding-top: 10px; color: var(--flab-text); font-weight: 700; pointer-events: none;
  background: linear-gradient(to right, transparent, var(--flab-panel) 90%);
}
.flab-table .flab-keeps[data-more]::before {
  content: 'More to the side →' / ''; order: 1; height: 1.6em; color: var(--flab-text-quiet);
  font-size: var(--flab-type-size-small); line-height: 1.6em; text-align: right;
}
`
