import { type Block, type BlockOptions, createBlock, hasNoRows } from './block.ts'
import { make, setAttribute, setChildren, setText } from './dom.ts'
import { keysOf } from './format.ts'
import { checkActions, drawItem, focusCard, type Item, type ItemOptions } from './item.ts'

export type { ListAction } from './item.ts'

export interface ListOptions<Row = object> extends BlockOptions, ItemOptions<Row> {
  /** Shows only so many rows at first, and a button for the others. */
  first?: number
}

/** One line and a quiet second line, with a state and up to two actions. */
export function list<Row extends object>(
  place: Element,
  options: ListOptions<Row> = {},
): Block<readonly Row[], ListOptions<Row>> {
  const body = make('div')
  const all = make('ul')
  const others = make('button', 'flab-button flab-others')
  others.type = 'button'
  /** The person wanted to see the others too. */
  let isOpen = false
  let items = new Map<string, Item>()
  let selected = options.selected ?? undefined

  function mark() {
    for (const [key, { main }] of items) {
      setAttribute(main, 'aria-current', key === selected ? 'true' : undefined)
    }
  }

  body.append(all, others)
  const block = createBlock<readonly Row[], ListOptions<Row>>(place, 'list', style, options, {
    body,
    isEmpty: hasNoRows,
    changed(changes) {
      if ('selected' in changes) selected = changes.selected ?? undefined
    },
    draw(given, now) {
      checkActions(now)
      setAttribute(all, 'aria-label', now.label)
      const left = isOpen ? 0 : given.length - (now.first ?? given.length)
      // One more row takes no more room than the button.
      const rows = left > 1 ? given.slice(0, now.first) : given
      others.hidden = left <= 1
      setText(others, `Show ${left} more`)
      all.classList.toggle('flab-columns', rows.length <= MOST_IN_COLUMNS)
      const keys = keysOf(rows, now.id)
      const places = [...items.keys()]
      const place = places.findIndex((key) =>
        items.get(key)?.element.contains(document.activeElement),
      )
      const next = new Map<string, Item>()
      let mainShown = false

      rows.forEach((row, index) => {
        const key = keys[index] as string
        const { item, hasMain } = drawItem(items.get(key), row, now, !mainShown, () => {
          selected = key
          mark()
          now.onSelect?.(row)
        })
        mainShown ||= hasMain
        next.set(key, item)
      })

      items = next
      setChildren(
        all,
        [...items.values()].map(({ element }) => element),
      )
      mark()
      // The row with the keyboard is gone. Go on at the one that took its place.
      if (place >= 0 && !items.has(places[place] as string)) {
        const near = [...items.values()][Math.min(place, items.size - 1)]
        if (near) focusCard(near)
      }
    },
  })
  others.onclick = () => {
    const at = all.children.length
    isOpen = true
    block.change({})
    // The button is gone, so go on at the first row that it brought.
    const next = all.children[at]
    const main = next?.querySelector<HTMLElement>('.flab-item')
    if (main) focusCard({ main })
  }
  return block
}

/**
 * Up to here the buttons of all rows stand in one column. A longer list keeps each row’s buttons after
 * its text, so that the rows out of sight are left undrawn: laying them out together takes about three
 * times as long for hundreds of rows.
 */
const MOST_IN_COLUMNS = 100

const style = `
.flab-list li { display: flex; align-items: center; gap: 8px; margin: 0 -10px; content-visibility: auto; contain-intrinsic-height: auto 56px; }
.flab-list li + li::before {
  position: absolute; top: 0; right: 10px; left: 10px; border-top: 1px solid var(--flab-line); content: '';
}
.flab-list li { position: relative; }
.flab-list .flab-item {
  display: grid; flex: 1; grid-template-columns: minmax(0, 1fr) auto; align-content: center; gap: 0 12px;
  min-width: 0; max-width: var(--flab-reading-width, 70ch); min-height: 44px; padding: 6px 10px; border-radius: var(--flab-shape-item); line-height: 1.35;
}
.flab-list .flab-title { grid-column: 1; font-weight: 600; unicode-bidi: isolate; }
.flab-list .flab-note { grid-column: 1; color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); unicode-bidi: isolate; }
.flab-list .flab-pill { grid-row: 1 / span 2; grid-column: 2; align-self: center; max-width: 180px; }
.flab-list .flab-actions { display: flex; flex-wrap: wrap; gap: 8px; padding: 6px 10px 6px 0; }
.flab-list .flab-quiet-actions .flab-actions button { padding: 0 10px; background: none; color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); }
.flab-list .flab-others { margin-top: 8px; }
.flab-list button.flab-item:hover { background: var(--flab-quiet); }
.flab-list button.flab-item[aria-current] { background: var(--flab-selected-fill); box-shadow: inset 0 0 0 1px var(--flab-selected-text); }
/* The buttons of all rows stand in one column, right after the widest text. A row that is a subgrid
   has to be drawn with the others, so these lists leave none undrawn. Long lists don’t do this. */
@container (width >= 480px) {
  .flab-list ul.flab-columns:has(.flab-actions:not([hidden])) { display: grid; grid-template-columns: fit-content(var(--flab-reading-width, 70ch)) auto minmax(0, 1fr); }
  .flab-list ul.flab-columns:has(.flab-actions:not([hidden])) > li { display: grid; grid-column: 1 / -1; grid-template-columns: subgrid; content-visibility: visible; }
}
.flab-list li:has([aria-current])::before, .flab-list li:has([aria-current]) + li::before { border-color: transparent; }
/* Without room next to the words, the state becomes a coloured word below them. */
@container (width < 290px) {
  .flab-list .flab-item { grid-template-columns: minmax(0, 1fr); }
  .flab-list .flab-pill {
    grid-row: auto; grid-column: 1; justify-self: start; max-width: 100%; padding: 0; overflow: visible; background: none; white-space: normal;
    font-size: var(--flab-type-size-small); font-weight: 400; line-height: 1.35;
  }
}
@container (width < 480px) {
  .flab-list li:has(.flab-actions:not([hidden])) { flex-direction: column; align-items: stretch; gap: 0; }
  .flab-list .flab-actions { padding: 0 10px 8px; }
  .flab-list .flab-quiet-actions .flab-actions { padding: 0 0 2px; }
}
`
