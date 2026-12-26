import { type Block, type BlockOptions, createBlock, hasNoRows } from './block.ts'
import { make, setAttribute, setChildren, setText } from './dom.ts'
import { amountOf, type Format, fieldOf, format, keysOf, scaleFormat, textOf } from './format.ts'
import { groupColors } from './groups.ts'

export interface BarsOptions<Row = object> extends BlockOptions, Format {
  /** The field with the name of a bar. `name` if you leave it out. */
  name?: string
  /** The field with its value. `value` if you leave it out. */
  value?: string
  /** A field with a limit, or one number for all. A bar then shows its share of the limit. */
  limit?: string | number
  /** The field that decides the colour. */
  group?: string
  /** A field with a few more words, such as what isn't known. */
  note?: string
  /** The field that tells rows apart. The name if you leave it out. */
  id?: string
  selected?: string | null
  onSelect?(row: Row): void
}

interface Bar {
  element: HTMLLIElement
  main: HTMLElement
  name: HTMLElement
  value: HTMLElement
  track: HTMLElement
  fill: HTMLElement
  note: HTMLElement
}

/** Values by group, or each value as a share of a limit. */
export function bars<Row extends object>(
  place: Element,
  options: BarsOptions<Row> = {},
): Block<readonly Row[], BarsOptions<Row>> {
  const body = make('ul')
  const color = groupColors()
  let all = new Map<string, Bar>()
  let selected = options.selected ?? undefined

  function makeBar(selectable: boolean): Bar {
    const element = make('li')
    const main = make(selectable ? 'button' : 'div', 'flab-bar')
    if (main instanceof HTMLButtonElement) main.type = 'button'
    const name = make('span', 'flab-name')
    const value = make('span', 'flab-amount')
    const track = make('span', 'flab-track')
    const fill = make('span', 'flab-fill')
    const note = make('small', 'flab-quiet flab-more')
    track.append(fill)
    main.append(name, track, value, note)
    element.append(main)
    return { element, main, name, value, track, fill, note }
  }

  const mark = () => {
    for (const [key, { main }] of all) {
      setAttribute(main, 'aria-current', key === selected ? 'true' : undefined)
    }
  }

  return createBlock<readonly Row[], BarsOptions<Row>>(place, 'bars', style, options, {
    body,
    isEmpty: hasNoRows,
    changed(changes) {
      if ('selected' in changes) selected = changes.selected ?? undefined
    },
    draw(rows, now) {
      setAttribute(body, 'aria-label', now.label)
      const nameField = now.name ?? 'name'
      const values = rows.map((row) => fieldOf(row, now.value ?? 'value'))
      const amounts = values.map(amountOf)
      // Shares of a limit have no unit, so there the currency only counts within a row.
      if (now.limit === undefined) scaleFormat(values, now)
      const known = amounts.filter((amount) => amount !== undefined)
      const least = known.reduce((a, b) => Math.min(a, b), 0)
      const most = known.reduce((a, b) => Math.max(a, b), 0)
      const keys = keysOf(rows, now.id ?? nameField)
      const next = new Map<string, Bar>()

      rows.forEach((row, index) => {
        const selectable = now.onSelect !== undefined
        const key = keys[index] as string
        const old = all.get(key)
        const bar =
          old && old.main instanceof HTMLButtonElement === selectable ? old : makeBar(selectable)
        next.set(key, bar)
        const amount = amounts[index]
        const written = format(fieldOf(row, now.value ?? 'value'), now)
        const notes = [now.group && textOf(row, now.group), textOf(row, now.note)]
        setText(bar.name, textOf(row, nameField) || 'Without a name')

        // From where to where, as shares of the whole width.
        let start = 0
        let end = 0
        let over = false
        if (now.limit !== undefined) {
          const limit =
            typeof now.limit === 'number' ? now.limit : amountOf(fieldOf(row, now.limit))
          const allowed = typeof now.limit === 'number' ? now.limit : fieldOf(row, now.limit)
          const scale = scaleFormat([values[index], allowed], now)
          const share = limit && limit > 0 && amount !== undefined ? amount / limit : undefined
          setText(bar.value, format(share, { format: 'percent' }))
          notes.push(
            amount === undefined
              ? `limit ${format(allowed, scale)}`
              : `${written} of ${format(allowed, scale)}`,
          )
          over = share !== undefined && share > 1
          if (over) notes.push('over the limit')
          end = Math.max(0, Math.min(1, share ?? 0))
        } else {
          setText(bar.value, written)
          if (amount !== undefined && most > least) {
            // In units of the largest, so that no difference is too large a number.
            const unit = Math.max(-least, most)
            const share = (value: number) =>
              (value / unit - least / unit) / (most / unit - least / unit)
            start = share(Math.min(0, amount))
            end = share(Math.max(0, amount))
          }
        }
        bar.value.classList.toggle('flab-quiet', amount === undefined)
        bar.fill.style.marginLeft = `${start * 100}%`
        bar.fill.style.width = `${(end - start) * 100}%`
        bar.fill.classList.toggle('flab-some', end > start)
        bar.fill.style.background = over
          ? 'var(--flab-attention-text)'
          : now.group
            ? color(textOf(row, now.group))
            : 'var(--flab-measure)'
        const more = notes.filter(Boolean).join(', ')
        setText(bar.note, more)
        bar.note.hidden = !more
        bar.main.onclick = selectable
          ? () => {
              selected = key
              mark()
              now.onSelect?.(row)
            }
          : null
      })
      all = next
      setChildren(
        body,
        [...all.values()].map(({ element }) => element),
      )
      mark()
    },
  })
}

const style = `
.flab-bars ul { display: grid; grid-template-columns: fit-content(40%) minmax(40px, 1fr) auto; column-gap: 12px; }
.flab-bars li, .flab-bars .flab-bar { display: grid; grid-column: 1 / -1; grid-template-columns: subgrid; }
.flab-bars .flab-bar { align-items: center; min-height: 34px; padding: 4px 0; line-height: 1.35; }
.flab-bars .flab-name { unicode-bidi: isolate; }
.flab-bars .flab-amount { text-align: right; font-variant-numeric: tabular-nums; }
.flab-bars .flab-more { grid-column: 1 / -1; font-size: var(--flab-type-size-small); }
.flab-bars .flab-track { height: 11px; overflow: hidden; border-radius: min(6px, var(--flab-shape-item) + 2px); background: var(--flab-quiet); }
.flab-bars .flab-fill { display: block; height: 100%; border-radius: inherit; }
/* A tiny value is still more than nothing. */
.flab-bars .flab-some { min-width: 3px; }
.flab-bars button.flab-bar { width: calc(100% + 20px); min-height: 44px; margin: 0 -10px; padding: 4px 10px; border-radius: var(--flab-shape-item); }
.flab-bars button.flab-bar:hover .flab-name { text-decoration: underline; }
.flab-bars button.flab-bar[aria-current] { background: var(--flab-selected-fill); }
.flab-bars button.flab-bar[aria-current] .flab-track { box-shadow: 0 0 0 1px var(--flab-line); }
`
