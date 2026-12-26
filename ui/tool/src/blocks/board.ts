import { fits, type Where } from '../query.ts'
import { type Block, type BlockOptions, createBlock, hasNoRows } from './block.ts'
import { make, move, newId, setAttribute, setChildren, setText } from './dom.ts'
import { format, keysOf, once, textOf, unknown } from './format.ts'
import { checkActions, type Drawn, drawItem, type Item, type ItemOptions } from './item.ts'
import { toneOf } from './tone.ts'

export interface BoardOptions<Row = object> extends BlockOptions, ItemOptions<Row> {
  /**
   * The field that says in which column a card is, `state` if you leave it out. Or lines of your
   * own: the first one that fits a card counts, lines with the same title are one column, and one
   * without `where` takes the rest.
   */
  columns?: string | readonly ColumnRule[]
  /**
   * The columns that are always there, in this order. Any other value gets a column after them, so
   * no card is lost.
   */
  order?: readonly string[]
}

export interface ColumnRule {
  title: string
  /** What the fields of a row have to be, as in a query. */
  where?: Where
}

/** The column of the rows that no line fits, if none takes the rest. */
const other = 'Other'

const isObject = (value: unknown) =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

/** Which column of the lines a row is in, and those that are always there. */
function byRules(rules: readonly ColumnRule[]) {
  // A tool that isn't typed can pass anything, and a column must not be called "undefined".
  const isLine = (rule: ColumnRule) =>
    isObject(rule) && typeof rule.title === 'string' && rule.title.trim() !== ''
  if (!Array.isArray(rules) || rules.length === 0 || !rules.every(isLine)) {
    throw new Error(
      'Its columns come from a field, or from a list of lines that each have a title.',
    )
  }
  if (rules.some(({ where }) => where !== undefined && !isObject(where))) {
    throw new Error('The `where` of a column says what fields have to be, as in a query.')
  }
  const moment = { now: Date.now(), timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone }
  const lines = rules.map(({ title, where }) => ({ title, fits: fits(where, moment) }))
  return {
    titles: lines.map(({ title }) => title),
    of: (row: unknown) => lines.find((line) => line.fits(row))?.title ?? other,
  }
}

interface Column {
  element: HTMLElement
  name: HTMLElement
  count: HTMLElement
  cards: HTMLUListElement
  /** How many cards there are that aren't drawn. */
  more: HTMLElement
  /** Shows this column when there is only room for one. */
  tab: HTMLButtonElement
  tabName: HTMLElement
  tabCount: HTMLElement
  /** The keys of the cards that are drawn. */
  keys: string[]
  /** The card that Tab goes to. The arrow keys go to the others. */
  current: string | undefined
}

/** The rest is only counted. Nobody reads that many, and drawing them makes every update slower. */
const most = 100

const collator = once(() => new Intl.Collator('en', { numeric: true }))

/** Things in columns, such as work by its state, with a count for each column. */
export function board<Row extends object>(
  place: Element,
  options: BoardOptions<Row> = {},
): Block<readonly Row[], BoardOptions<Row>> {
  const body = make('div', 'flab-scrolls')
  const tabs = make('div', 'flab-tabs')
  tabs.setAttribute('role', 'group')
  tabs.setAttribute('aria-label', 'Columns')
  const scroller = make('div', 'flab-scroller')
  body.append(tabs, scroller)

  let columns = new Map<string, Column>()
  let items = new Map<string, Item>()
  let selected = options.selected ?? undefined
  /** The column to see when there is only room for one. */
  let shown: string | undefined

  function makeColumn(value: string): Column {
    const element = make('div', 'flab-column')
    const head = make('h3')
    head.id = newId()
    const name = make('span', 'flab-name')
    const count = make('span', 'flab-pill')
    head.append(name, ' ', count)
    const cards = make('ul')
    cards.setAttribute('aria-labelledby', head.id)
    const more = make('p', 'flab-quiet flab-small')
    element.append(head, cards, more)
    const tab = make('button')
    tab.type = 'button'
    const tabName = make('span', 'flab-name')
    const tabCount = make('span', 'flab-pill')
    tab.append(tabName, ' ', tabCount)
    tab.onclick = () => {
      if (shown === value) return
      shown = value
      mark()
      scroller.scrollTo(0, 0)
    }
    return {
      element,
      name,
      count,
      cards,
      more,
      tab,
      tabName,
      tabCount,
      keys: [],
      current: undefined,
    }
  }

  const columnOf = (key: string | undefined) =>
    key === undefined ? undefined : [...columns].find(([, { keys }]) => keys.includes(key))?.[0]

  /** Where there is more of the row of names, its edge fades. */
  function markSides() {
    const { scrollLeft, clientWidth, scrollWidth } = tabs
    tabs.toggleAttribute('data-before', scrollLeft > 1)
    tabs.toggleAttribute('data-more', scrollLeft + clientWidth < scrollWidth - 1)
  }

  /** The column whose name was brought into sight. News don't move the row back to it. */
  let revealed: string | undefined
  function reveal() {
    const tab = columns.get(shown ?? '')?.tab
    // Without a width there is one row only where there is room for one column.
    if (!tab || !tabs.clientWidth) return
    revealed = shown
    const left = tab.offsetLeft - tabs.offsetLeft
    // Far enough from the edge that fades.
    const from = Math.min(tabs.scrollLeft, left - 32)
    tabs.scrollLeft = Math.max(from, left + tab.offsetWidth + 32 - tabs.clientWidth)
    markSides()
  }
  /** The column to see was chosen anew, and wasn't brought into sight yet. */
  let isUnseen = false
  /** Where columns are side by side, empty ones before it can push it out of sight. */
  function see() {
    const element = columns.get(shown ?? '')?.element
    if (!isUnseen || !element || !scroller.clientWidth) return
    isUnseen = false
    const left = element.offsetLeft
    const right = left + element.offsetWidth
    if (right > scroller.scrollLeft + scroller.clientWidth)
      scroller.scrollLeft = Math.min(left, right - scroller.clientWidth)
  }
  new ResizeObserver(see).observe(scroller)
  tabs.addEventListener('scroll', markSides, { passive: true })
  new ResizeObserver(() => {
    reveal()
    markSides()
  }).observe(tabs)

  function mark() {
    for (const [value, column] of columns) {
      const { element, tab, keys } = column
      element.classList.toggle('flab-shown', value === shown)
      setAttribute(tab, 'aria-pressed', String(value === shown))
      if (column.current === undefined || !keys.includes(column.current)) {
        column.current = keys.find((key) => key === selected) ?? keys[0]
      }
      for (const key of keys) {
        const { main, buttons } = items.get(key) as Item
        setAttribute(main, 'aria-current', key === selected ? 'true' : undefined)
        for (const target of [main, ...buttons.children]) {
          setAttribute(target, 'tabindex', key === column.current ? '0' : '-1')
        }
      }
    }
    if (shown !== revealed) reveal()
    markSides()
  }

  function goTo(key: string) {
    shown = columnOf(key) ?? shown
    const column = columns.get(shown ?? '')
    if (column) column.current = key
    mark()
    items.get(key)?.main.focus()
  }

  scroller.addEventListener('focusin', ({ target }) => {
    const key = keyAt(target)
    const value = columnOf(key)
    const column = columns.get(value ?? '')
    if (!column || (column.current === key && shown === value)) return
    column.current = key
    shown = value
    mark()
  })

  const keyAt = (target: EventTarget | null) =>
    [...items].find(([, { element }]) => element.contains(target as Node))?.[0]

  scroller.addEventListener('keydown', (event) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    const key = keyAt(event.target)
    const column = columnOf(key)
    if (key === undefined || column === undefined) return
    const { keys } = columns.get(column) as Column
    const at = keys.indexOf(key)
    const beside = (step: number) => {
      const filled = [...columns.keys()].filter((name) => columns.get(name)?.keys.length)
      const next = columns.get(filled[filled.indexOf(column) + step] ?? '')?.keys
      return next?.[Math.min(at, next.length - 1)]
    }
    const steps: Record<string, () => string | undefined> = {
      ArrowDown: () => keys[at + 1],
      ArrowUp: () => keys[at - 1],
      ArrowRight: () => beside(1),
      ArrowLeft: () => beside(-1),
      Home: () => keys[0],
      End: () => keys.at(-1),
    }
    const step = Object.hasOwn(steps, event.key) ? steps[event.key] : undefined
    if (!step) return
    // At the edge, the page shouldn't scroll away from the card either.
    event.preventDefault()
    const next = step()
    if (next !== undefined) goTo(next)
  })

  return createBlock<readonly Row[], BoardOptions<Row>>(place, 'board', style, options, {
    body,
    scrollers: [scroller],
    isEmpty: hasNoRows,
    changed(changes) {
      if ('selected' in changes) selected = changes.selected ?? undefined
    },
    draw(rows, now) {
      checkActions(now)
      const field = now.columns ?? 'state'
      const rules = typeof field === 'string' ? undefined : byRules(field)
      if (now.order && !Array.isArray(now.order)) throw new Error('The order is a list of values.')
      setAttribute(scroller, 'role', now.label ? 'group' : undefined)
      setAttribute(scroller, 'aria-label', now.label)

      const keys = keysOf(rows, now.id)
      const inColumn = new Map<string, [key: string, row: Row][]>()
      for (const value of rules?.titles ?? now.order ?? []) inColumn.set(String(value), [])
      const others = new Map<string, [key: string, row: Row][]>()
      rows.forEach((row, index) => {
        const value = rules ? rules.of(row) : textOf(row, field as string) || unknown
        const cards = inColumn.get(value) ?? others.get(value) ?? []
        if (cards.length === 0 && !inColumn.has(value)) others.set(value, cards)
        cards.push([keys[index] as string, row])
      })
      // By name and not by who comes first, so that they don't change places with every update.
      const names = [...others.keys()].sort(
        (a, b) => Number(a === unknown) - Number(b === unknown) || collator().compare(a, b),
      )
      for (const name of names) inColumn.set(name, others.get(name) ?? [])

      const focused = keyAt(document.activeElement)
      const wasIn = columnOf(focused)
      const wasAt = columns.get(wasIn ?? '')?.keys.indexOf(focused ?? '') ?? 0
      const focusedOn = document.activeElement
      const nextColumns = new Map<string, Column>()
      const nextItems = new Map<string, Item>()
      // In the column's own name it would only be said twice.
      const drawn = now.state === undefined && field === 'state' ? { ...now, state: '' } : now
      let mainShown = false
      for (const [value, cards] of inColumn) {
        const column = columns.get(value) ?? makeColumn(value)
        nextColumns.set(value, column)
        setText(column.name, value)
        setText(column.tabName, value)
        for (const count of [column.count, column.tabCount]) {
          setText(count, format(cards.length))
          setAttribute(count, 'data-tone', cards.length > 0 ? toneOf(value, now.tones) : 'quiet')
        }
        const left = cards.length - most
        const more = left > 0 ? `And ${format(left)} more. These are the first ${most}.` : ''
        setText(column.more, cards.length > 0 ? more : 'Nothing here.')
        column.more.hidden = !column.more.textContent
        const visible = cards.slice(0, most)
        column.keys = visible.map(([key]) => key)
        for (const [key, row] of visible) {
          const select = () => {
            selected = key
            mark()
            now.onSelect?.(row)
          }
          const old = items.get(key)
          const { item, hasMain }: Drawn = drawItem(old, row, drawn, !mainShown, select, true)
          mainShown ||= hasMain
          nextItems.set(key, item)
        }
      }

      const elementsOf = (part: 'element' | 'tab') =>
        [...nextColumns.values()].map((column) => column[part])
      // New columns first, so that a card can move into one without leaving the page. That keeps
      // its focus.
      scroller.append(...elementsOf('element').filter((element) => !element.isConnected))
      const cardsOf = ({ keys }: Column) => keys.map((key) => (nextItems.get(key) as Item).element)
      for (const column of nextColumns.values()) {
        for (const card of cardsOf(column)) {
          if (card.isConnected && card.parentElement !== column.cards)
            move(column.cards, card, null)
        }
      }
      for (const column of nextColumns.values()) setChildren(column.cards, cardsOf(column))
      setChildren(scroller, elementsOf('element'))
      setChildren(tabs, elementsOf('tab'))
      columns = nextColumns
      items = nextItems

      if (focused !== undefined && items.has(focused)) shown = columnOf(focused)
      if (shown === undefined || !columns.has(shown)) {
        const filled = [...columns].find(([, { keys }]) => keys.length > 0)?.[0]
        shown = columnOf(selected) ?? filled
        isUnseen = shown !== undefined
      }
      mark()
      // After the block, which starts its scrollers at the left when it was empty or loading.
      queueMicrotask(see)
      if (focused === undefined || document.activeElement === focusedOn) return
      // The card with the keyboard is gone. Go on at the one that took its place.
      const near = columns.get(wasIn ?? '') ?? columns.get(shown ?? '')
      const next = items.has(focused) ? focused : near?.keys[Math.min(wasAt, near.keys.length - 1)]
      if (next !== undefined) goTo(next)
      else tabs.querySelector<HTMLElement>('[aria-pressed=true]')?.focus()
    },
  })
}

const style = `
/* Room for the outline of the name that has the keyboard. */
.flab-board .flab-tabs { display: none; flex: none; gap: 6px; margin: -4px -4px 6px; padding: 4px; overflow-x: auto; scrollbar-width: none; }
.flab-board .flab-tabs[data-before] { mask-image: linear-gradient(to right, transparent, #000 32px); }
.flab-board .flab-tabs[data-more] { mask-image: linear-gradient(to left, transparent, #000 32px); }
.flab-board .flab-tabs[data-before][data-more] { mask-image: linear-gradient(to right, transparent, #000 32px, #000 calc(100% - 32px), transparent); }
.flab-board .flab-tabs button {
  display: flex; flex: none; align-items: center; gap: 8px; max-width: 240px; min-height: 44px; padding: 4px 14px; white-space: nowrap;
  border-radius: var(--flab-shape-button); background: var(--flab-quiet);
}
.flab-board .flab-tabs button[aria-pressed=true] { background: var(--flab-selected-fill); color: var(--flab-selected-text); }
.flab-board .flab-tabs .flab-pill { background: var(--flab-panel); }
/* The names stay above the cards while they scroll. */
.flab-board .flab-scroller { display: flex; gap: 0 14px; scroll-padding-top: 48px; }
.flab-board .flab-column { flex: 1 0 200px; min-width: 0; }
/* Next to one with cards, an empty column takes only the room of its name. */
@container (width >= 480px) {
  .flab-board .flab-scroller:has(li) .flab-column:not(:has(li)) { flex: none; max-width: 200px; }
}
.flab-board h3 {
  position: sticky; z-index: 1; top: 0; display: flex; align-items: center; gap: 8px; min-height: 40px; margin: 0; padding: 4px 0;
  background: var(--flab-panel); font: inherit; font-weight: 600; line-height: 1.35;
}
.flab-board .flab-name { min-width: 0; unicode-bidi: isolate; }
.flab-board .flab-tabs .flab-name { overflow: hidden; text-overflow: ellipsis; }
.flab-board .flab-name::first-letter { text-transform: uppercase; }
.flab-board :is(h3, button) > .flab-pill { flex: none; padding: 1px 9px; }
.flab-board li { margin-bottom: 8px; border: 1px solid var(--flab-line); border-radius: max(var(--flab-shape-item), 4px); }
.flab-board li:has(> [aria-current]) { border-color: var(--flab-selected-text); background: var(--flab-selected-fill); }
.flab-board .flab-item {
  display: flex; flex-direction: column; align-items: flex-start; justify-content: center; gap: 3px;
  width: 100%; min-height: 44px; padding: 9px 12px; border-radius: inherit; line-height: 1.35;
}
.flab-board button.flab-item:not([aria-current]):hover { background: var(--flab-quiet); }
.flab-board .flab-title { font-weight: 600; unicode-bidi: isolate; }
.flab-board .flab-note { color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); unicode-bidi: isolate; }
.flab-board [aria-current] .flab-note { color: inherit; }
.flab-board .flab-item .flab-pill { margin-top: 3px; border-radius: min(var(--flab-shape-label), 12px); white-space: normal; }
.flab-board .flab-actions { display: flex; flex-wrap: wrap; gap: 8px; padding: 0 12px 10px; }
.flab-board .flab-quiet-actions .flab-actions { row-gap: 0; margin-top: -9px; padding: 0 0 2px; }
.flab-board .flab-quiet-actions .flab-actions button { padding: 0 12px; background: none; color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); }
/* The state and the button share a line, if there is room. */
.flab-board li:has(> .flab-pill:not([hidden])) { display: flex; flex-wrap: wrap; align-items: center; }
.flab-board li > .flab-item:has(~ .flab-pill) { flex: 0 0 100%; }
.flab-board li > .flab-pill { margin-left: 12px; border-radius: min(var(--flab-shape-label), 12px); }
.flab-board li:has(> .flab-pill) .flab-actions { margin: -6px 0 0 auto; padding: 0; }
.flab-board .flab-column > p { padding: 4px 0 10px; }
/* Too narrow for two: one column, and the names of all of them above. */
@container (width < 480px) {
  .flab-board .flab-tabs { display: flex; }
  .flab-board .flab-scroller { display: block; }
  .flab-board .flab-column:not(.flab-shown), .flab-board h3 { display: none; }
}
`
