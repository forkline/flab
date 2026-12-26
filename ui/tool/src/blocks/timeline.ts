import { type Block, type BlockOptions, createBlock, hasNoRows } from './block.ts'
import { make, setAttribute, setChildren, setText } from './dom.ts'
import { fieldOf, format, keysOf, textOf, timeOf } from './format.ts'
import { timeScale, writeTime } from './scale.ts'
import { setPill, type Tones, toneOf } from './tone.ts'

export interface TimelineOptions<Row = object> extends BlockOptions, Tones {
  /** The field with the name. `title` if you leave it out. */
  title?: string
  /** The field with the start: milliseconds or ISO 8601. `start` if you leave it out. */
  start?: string
  /**
   * The field with the end. `end` if you leave it out. Without an end, something that is running or
   * waiting goes on until now, and anything else is a moment.
   */
  end?: string
  /** The field with the state. `state` if you leave it out. */
  state?: string
  /** The field that tells rows apart. */
  id?: string
  /** What counts as now. The time of the last update if you leave it out. */
  now?: number | string
  selected?: string | null
  onSelect?(row: Row): void
}

interface Item {
  element: HTMLLIElement
  main: HTMLElement
  title: HTMLElement
  state: HTMLElement
  times: HTMLElement
  mark: HTMLElement
}

/** Things with a start, an end and a state, on one axis. */
export function timeline<Row extends object>(
  place: Element,
  options: TimelineOptions<Row> = {},
): Block<readonly Row[], TimelineOptions<Row>> {
  const body = make('div', 'flab-times')
  const rowList = make('ul')
  const grid = make('div', 'flab-lines')
  const axis = make('div', 'flab-axis')
  grid.setAttribute('aria-hidden', 'true')
  axis.setAttribute('aria-hidden', 'true')
  body.append(grid, rowList, axis)
  let items = new Map<string, Item>()
  let selected = options.selected ?? undefined
  let from = 0
  let to = 0

  function makeItem(selectable: boolean): Item {
    const element = make('li')
    const main = make(selectable ? 'button' : 'div', 'flab-span')
    if (main instanceof HTMLButtonElement) main.type = 'button'
    const words = make('span', 'flab-naming')
    const title = make('span', 'flab-title')
    const state = make('span', 'flab-pill')
    const times = make('small', 'flab-quiet')
    const track = make('span', 'flab-track')
    const mark = make('span')
    track.append(mark)
    words.append(title, state, times)
    main.append(words, track)
    element.append(main)
    return { element, main, title, state, times, mark }
  }

  function paintAxis() {
    const width = axis.clientWidth
    if (width === 0) return
    const { ticks, step, place } = timeScale(from, to, [0, width])
    axis.replaceChildren(
      ...ticks.map((time) => {
        const word = make('span', '', writeTime(time, step))
        // Near an edge the words stay inside.
        const x = place(time)
        word.style.left = `${x}px`
        word.style.translate = x < 24 ? '0' : x > width - 24 ? '-100%' : '-50%'
        return word
      }),
    )
    grid.replaceChildren(
      ...ticks.map((time) => {
        const line = make('span')
        line.style.left = `${place(time)}px`
        return line
      }),
    )
  }

  const markSelected = () => {
    for (const [key, { main }] of items) {
      setAttribute(main, 'aria-current', key === selected ? 'true' : undefined)
    }
  }
  const resized = new ResizeObserver(paintAxis)
  resized.observe(axis)

  return createBlock<readonly Row[], TimelineOptions<Row>>(place, 'timeline', style, options, {
    body,
    isEmpty: hasNoRows,
    changed(changes) {
      if ('selected' in changes) selected = changes.selected ?? undefined
    },
    draw(rows, options) {
      setAttribute(rowList, 'aria-label', options.label)
      const now = timeOf(options.now) ?? Date.now()
      const spans = rows.map((row) => {
        const state = textOf(row, options.state ?? 'state')
        const start = timeOf(fieldOf(row, options.start ?? 'start'))
        const end = timeOf(fieldOf(row, options.end ?? 'end'))
        const open = end === undefined && /running|attention/.test(toneOf(state, options.tones))
        if (start === undefined) return { state, open }
        return { state, start, end: Math.max(start, end ?? (open ? now : start)), open }
      })
      const known = spans.flatMap(({ start, end }) => (start === undefined ? [] : [start, end]))
      from = known.reduce((a: number, b) => Math.min(a, b as number), Number.POSITIVE_INFINITY)
      to = known.reduce((a: number, b) => Math.max(a, b as number), Number.NEGATIVE_INFINITY)
      const share = (time: number) => (to > from ? ((time - from) / (to - from)) * 100 : 0)

      const keys = keysOf(rows, options.id)
      const next = new Map<string, Item>()
      rows.forEach((row, index) => {
        const key = keys[index] as string
        const selectable = options.onSelect !== undefined
        const old = items.get(key)
        const item =
          old && old.main instanceof HTMLButtonElement === selectable ? old : makeItem(selectable)
        next.set(key, item)
        const { state, start, end, open } = spans[index] as (typeof spans)[0]
        setText(item.title, textOf(row, options.title ?? 'title') || 'Without a title')
        setPill(item.state, state, options.tones)
        item.state.hidden = !state
        const isMoment = !open && end === start
        setText(item.times, start === undefined ? 'Start unknown' : sayTimes(start, end, open))
        item.mark.hidden = start === undefined
        item.mark.className = isMoment ? 'flab-moment' : ''
        item.mark.dataset.tone = toneOf(state, options.tones)
        item.mark.dataset.open = String(open)
        item.mark.style.left = `${share(start ?? from)}%`
        item.mark.style.width = isMoment ? '' : `${share(end ?? from) - share(start ?? from)}%`
        item.main.onclick = selectable
          ? () => {
              selected = key
              markSelected()
              options.onSelect?.(row)
            }
          : null
      })
      items = next
      setChildren(
        rowList,
        [...items.values()].map(({ element }) => element),
      )
      markSelected()
      axis.hidden = grid.hidden = known.length === 0
      if (known.length) paintAxis()
    },
    remove: () => resized.disconnect(),
  })
}

function sayTimes(start: number, end: number | undefined, open: boolean) {
  const from = format(start, { format: 'time' })
  if (end === undefined || (end === start && !open)) return from
  const long = format(Math.round((end - start) / 1_000), { format: 'duration' })
  if (open) return `Since ${from}, ${long}`
  const until = format(end, { format: 'time' })
  const sameDay = from.split(',')[0] === until.split(',')[0]
  return `${from} to ${sameDay ? until.split(', ')[1] : until}, ${long}`
}

const style = `
.flab-timeline { --flab-names: 42%; }
.flab-timeline .flab-times { position: relative; }
.flab-timeline li { position: relative; margin: 0 -10px; content-visibility: auto; contain-intrinsic-height: auto 56px; }
.flab-timeline .flab-span { display: flex; align-items: center; width: 100%; min-height: 50px; padding: 5px 10px; border-radius: var(--flab-shape-item); line-height: 1.35; }
.flab-timeline .flab-naming { display: flex; flex: 0 0 var(--flab-names); flex-wrap: wrap; align-items: center; gap: 2px 8px; padding: 0 14px 0 0; }
.flab-timeline .flab-title { font-weight: 600; unicode-bidi: isolate; }
.flab-timeline small { width: 100%; font-size: var(--flab-type-size-small); }
.flab-timeline .flab-track { position: relative; flex: 1; height: 11px; }
.flab-timeline .flab-track span { position: absolute; top: 0; height: 100%; min-width: 4px; border-radius: min(6px, var(--flab-shape-item) + 2px); background: var(--flab-text-quiet); }
.flab-timeline [data-tone=good] { --flab-tone: var(--flab-good-text); }
.flab-timeline [data-tone=attention] { --flab-tone: var(--flab-attention-text); }
.flab-timeline [data-tone=bad] { --flab-tone: var(--flab-bad-text); }
.flab-timeline [data-tone=running] { --flab-tone: var(--flab-selected-text); }
.flab-timeline .flab-track span[data-tone]:not([data-tone=quiet]) { background: var(--flab-tone); }
/* Something that isn't over has no end yet, so its bar has none either. */
.flab-timeline .flab-track span[data-open=true] { border-top-right-radius: 0; border-bottom-right-radius: 0; }
.flab-timeline .flab-track .flab-moment { width: 11px; min-width: 0; border-radius: 50%; translate: -50%; }
.flab-timeline .flab-lines { position: absolute; inset: 0 0 24px var(--flab-names); }
.flab-timeline .flab-lines span { position: absolute; top: 0; bottom: 0; border-left: 1px solid var(--flab-line); }
.flab-timeline .flab-axis { position: relative; height: 24px; margin-left: var(--flab-names); color: var(--flab-text-quiet); font-size: 12px; font-variant-numeric: tabular-nums; }
.flab-timeline .flab-axis span { position: absolute; top: 5px; white-space: nowrap; }
.flab-timeline button:hover .flab-title { text-decoration: underline; }
.flab-timeline [aria-current] { background: var(--flab-selected-fill); }
@container (width < 520px) {
  .flab-timeline .flab-times { --flab-names: 0%; }
  .flab-timeline .flab-lines { display: none; }
  .flab-timeline .flab-span { flex-direction: column; align-items: stretch; gap: 6px; }
  .flab-timeline .flab-naming { flex: none; padding: 0; }
  .flab-timeline .flab-track { flex: none; background: var(--flab-quiet); border-radius: 6px; }
}
`
