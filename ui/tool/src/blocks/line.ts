import { type Block, type BlockOptions, createBlock, hasNoRows } from './block.ts'
import { draw as drawSvg, make, setAttribute, setText } from './dom.ts'
import { amountOf, type Format, fieldOf, format, scaleFormat, textOf, timeOf } from './format.ts'
import { groupColors } from './groups.ts'
import { type Scale, timeScale, valueScale, writeTime } from './scale.ts'

export interface LineOptions extends BlockOptions, Format {
  /** The field with the time: milliseconds or ISO 8601. `time` if you leave it out. */
  time?: string
  /** The field with the value. `value` if you leave it out. */
  value?: string
  /** The field that says which line a value belongs to. Up to eight lines. */
  group?: string
  /** Draws a line at this value. */
  limit?: number
  /** Pixels. 200 if you leave it out. */
  height?: number
}

interface Point {
  time: number
  value: number | undefined
}

const most = 8

/**
 * Values over time. A value that is missing leaves a gap: `null`, or no row at a time where
 * another line has one.
 */
export function line<Row extends object>(
  place: Element,
  options: LineOptions = {},
): Block<readonly Row[], LineOptions> {
  const body = make('figure')
  const reading = make('p', 'flab-reading flab-small')
  const plot = make('div', 'flab-plot')
  const picture = drawSvg('svg', { role: 'img' })
  const cursor = make('div', 'flab-cursor')
  const pointer = make('div', 'flab-pointer')
  const notes = make('p', 'flab-small flab-quiet')
  // A slider reads one time after another out loud, and works with the arrow keys everywhere.
  pointer.tabIndex = 0
  pointer.setAttribute('role', 'slider')
  plot.append(picture, cursor, pointer)
  body.append(reading, plot, notes)

  const color = groupColors()
  let now = options
  /** How numbers on the scale are written. */
  let scale: Format = options
  let lines = new Map<string, Point[]>()
  let times: number[] = []
  let across: Scale | undefined
  /** The time being read. The last one unless somebody chose another. */
  let at: number | undefined

  function read(rows: readonly Row[]) {
    const byGroup = new Map<string, Map<number, number | undefined>>()
    let lost = 0
    const valueField = now.value ?? 'value'
    scale = scaleFormat(
      rows.map((row) => fieldOf(row, valueField)),
      now,
    )
    for (const row of rows) {
      const time = timeOf(fieldOf(row, now.time ?? 'time'))
      if (time === undefined) {
        lost++
        continue
      }
      const group = now.group ? textOf(row, now.group) || 'Without a name' : ''
      const values = byGroup.get(group) ?? new Map()
      values.set(time, amountOf(fieldOf(row, valueField)))
      byGroup.set(group, values)
    }
    times = [...new Set([...byGroup.values()].flatMap((values) => [...values.keys()]))]
    times.sort((a, b) => a - b)
    const shown = [...byGroup].slice(0, most)
    lines = new Map(
      shown.map(([group, values]) => [
        group,
        times.map((time) => ({ time, value: values.get(time) })),
      ]),
    )
    const said: string[] = []
    // Below the chart, because words on a line would look like a gap in it.
    if (now.limit !== undefined) said.push(`Dashed line: limit ${format(now.limit, scale)}.`)
    if (lost > 0) said.push(`${lost} without a time ${lost === 1 ? "isn't" : "aren't"} shown.`)
    if (byGroup.size > most) said.push(`${byGroup.size - most} more lines aren't shown.`)
    setText(notes, said.join(' '))
    notes.hidden = said.length === 0
    if (times.length === 0) throw new Error(`No row has a time in "${now.time ?? 'time'}".`)
  }

  function paint() {
    const width = plot.clientWidth
    if (width === 0 || times.length === 0) return
    const height = Math.max(80, now.height ?? 200)
    const values = [...lines.values()].flat().flatMap(({ value }) => value ?? [])
    const isDuration = scale.format === 'duration'
    const up = valueScale([...values, now.limit ?? 0], [height - 26, 10], isDuration)
    const ticks = up.ticks.map((value) => ({ value, words: format(value, scale) }))
    const letter = 7
    const labels = Math.max(0, ...ticks.map(({ words }) => words.length)) * letter + 10
    const left = Math.min(labels, width * 0.4)
    const names = now.group ? [...lines.keys()] : []
    const longest = Math.max(0, ...names.map((name) => name.length)) * letter + 26
    const right = names.length ? Math.min(longest, width * 0.32) : 12
    across = timeScale(times[0] as number, times.at(-1) as number, [left, width - right])
    const { place: x } = across

    const parts: SVGElement[] = []
    for (const { value, words } of ticks) {
      const y = up.place(value)
      parts.push(
        drawSvg('line', { class: 'flab-grid', x1: left, x2: width - right, y1: y, y2: y }),
        drawSvg('text', { x: left - 8, y: y + 4, 'text-anchor': 'end' }, words),
      )
    }
    for (const time of across.ticks) {
      const words = writeTime(time, across.step)
      const half = (words.length * letter) / 2
      const middle = Math.max(half, Math.min(width - half, x(time)))
      parts.push(drawSvg('text', { x: middle, y: height - 6, 'text-anchor': 'middle' }, words))
    }
    if (now.limit !== undefined) {
      const y = up.place(now.limit)
      parts.push(
        drawSvg('line', { class: 'flab-limit', x1: left, x2: width - right, y1: y, y2: y }),
      )
    }

    const ends: { name: string; y: number; end: number; x: number }[] = []
    for (const [name, points] of lines) {
      const stroke = now.group ? color(name) : 'var(--flab-measure)'
      let path = ''
      let alone: Point[] = []
      points.forEach((point, index) => {
        if (point.value === undefined) return
        const before = points[index - 1]?.value !== undefined
        const after = points[index + 1]?.value !== undefined
        path += `${before ? 'L' : 'M'}${x(point.time).toFixed(1)} ${up.place(point.value).toFixed(1)}`
        if (!before && !after) alone = [...alone, point]
      })
      parts.push(drawSvg('path', { class: 'flab-line-path', d: path, style: `stroke: ${stroke}` }))
      // A value between two gaps has no line that shows it.
      const last = points.findLast(({ value }) => value !== undefined)
      for (const point of new Set([...alone, ...(last ? [last] : [])])) {
        const y = up.place(point.value as number)
        parts.push(drawSvg('circle', { cx: x(point.time), cy: y, r: 4, style: `fill: ${stroke}` }))
      }
      if (last && now.group) {
        const y = up.place(last.value as number)
        ends.push({ name, y, end: y, x: x(last.time) })
      }
    }
    parts.push(...nameLines(ends, width - right, right, height - 26))

    setAttribute(picture, 'viewBox', `0 0 ${width} ${height}`)
    setAttribute(picture, 'width', String(width))
    setAttribute(picture, 'height', String(height))
    setAttribute(picture, 'aria-label', describe())
    picture.replaceChildren(...parts)
    pointer.style.height = `${height}px`
    reading.style.minHeight = ''
    cursor.style.height = `${height - 26}px`
    mark()
  }

  /** The name of each line at its end, moved apart where they would overlap. */
  function nameLines(
    ends: { name: string; y: number; end: number; x: number }[],
    start: number,
    room: number,
    bottom: number,
  ) {
    const gap = 17
    ends.sort((a, b) => a.y - b.y)
    ends.forEach((end, index) => {
      end.y = Math.max(end.y, (ends[index - 1]?.y ?? -gap) + gap, 10)
    })
    for (let index = ends.length - 1; index >= 0; index--) {
      const end = ends[index] as (typeof ends)[0]
      end.y = Math.min(end.y, (ends[index + 1]?.y ?? bottom + gap) - gap)
    }
    const letters = Math.max(3, Math.floor((room - 22) / 7))
    return ends.flatMap(({ name, y, end, x }) => [
      drawSvg('path', {
        class: 'flab-leader',
        d: `M${x + 5} ${end}L${start + 6} ${y}h8`,
        style: `stroke: ${color(name)}`,
      }),
      drawSvg(
        'text',
        { class: 'flab-line-name', x: start + 18, y: y + 4 },
        name.length > letters ? `${name.slice(0, letters - 1)}…` : name,
      ),
    ])
  }

  /** What the picture says, for people who can't see it. */
  function describe() {
    const parts = [...lines].map(([name, points]) => {
      const known = points.filter(({ value }) => value !== undefined)
      const values = known.map(({ value }) => value as number)
      const last = known.at(-1)
      const gaps = points.length - known.length
      const words = last
        ? `lowest ${format(
            values.reduce((a, b) => Math.min(a, b)),
            scale,
          )}, highest ${format(
            values.reduce((a, b) => Math.max(a, b)),
            scale,
          )}, last ${format(last.value, scale)}`
        : 'no known values'
      return `${name ? `${name}: ` : ''}${words}${gaps ? `, ${gaps} unknown` : ''}`
    })
    const limit = now.limit === undefined ? '' : ` Limit ${format(now.limit, scale)}.`
    const from = format(times[0], { format: 'date' })
    const to = format(times.at(-1), { format: 'date' })
    return `${now.label ?? 'Line chart'}, ${from === to ? from : `${from} to ${to}`}. ${parts.join('. ')}.${limit}`
  }

  /** Shows the values at the chosen time. */
  function mark() {
    if (!across) return
    let index = at === undefined ? times.length - 1 : times.indexOf(at)
    if (index < 0) index = times.length - 1
    const time = times[index] as number
    const hasHours = (across.step ?? 0) < 86_400_000
    const when = format(time, { format: hasHours ? 'time' : 'date' })
    const values = [...lines].map(([name, points]) => {
      const words = format(points[index]?.value, scale)
      return name ? `${name} ${words}` : words
    })
    const words = `${when}: ${values.join(', ')}`
    setText(reading, words)
    // Shorter words at another time must not move the chart under the pointer.
    reading.style.minHeight = `${reading.offsetHeight}px`
    pointer.setAttribute('aria-label', `${now.label ?? 'Line chart'}, one time after another`)
    pointer.setAttribute('aria-valuemin', '1')
    pointer.setAttribute('aria-valuemax', String(times.length))
    pointer.setAttribute('aria-valuenow', String(index + 1))
    pointer.setAttribute('aria-valuetext', words)
    cursor.hidden = at === undefined
    cursor.style.transform = `translateX(${across.place(time)}px)`
  }

  function choose(index: number) {
    at = times[Math.max(0, Math.min(times.length - 1, index))]
    mark()
  }

  pointer.addEventListener('pointermove', (event) => {
    if (!across) return
    const x = event.clientX - plot.getBoundingClientRect().left
    let nearest = 0
    times.forEach((time, index) => {
      const distance = (time: number) => Math.abs((across as Scale).place(time) - x)
      if (distance(time) < distance(times[nearest] as number)) nearest = index
    })
    choose(nearest)
  })
  pointer.addEventListener('pointerleave', () => {
    if (document.activeElement === pointer) return
    at = undefined
    mark()
  })
  pointer.addEventListener('blur', () => {
    at = undefined
    mark()
  })
  pointer.addEventListener('keydown', (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return
    const index = at === undefined ? times.length - 1 : times.indexOf(at)
    const page = Math.max(2, Math.round(times.length / 10))
    const next = {
      ArrowLeft: index - 1,
      ArrowDown: index - 1,
      ArrowRight: index + 1,
      ArrowUp: index + 1,
      PageDown: index - page,
      PageUp: index + page,
      Home: 0,
      End: times.length - 1,
    }[event.key]
    if (next === undefined) return
    event.preventDefault()
    choose(next)
  })
  const resized = new ResizeObserver(paint)
  resized.observe(plot)

  return createBlock<readonly Row[], LineOptions>(place, 'line', style, options, {
    body,
    isEmpty: hasNoRows,
    draw(rows, options) {
      now = options
      read(rows)
      paint()
    },
    remove: () => resized.disconnect(),
  })
}

const style = `
.flab-line .flab-plot { position: relative; }
.flab-line svg { display: block; overflow: visible; }
.flab-line text { fill: var(--flab-text-quiet); font: 12px var(--flab-type-text); font-variant-numeric: tabular-nums; }
.flab-line .flab-line-name { fill: var(--flab-text); font-size: 13px; }
.flab-line .flab-grid { stroke: var(--flab-line); }
.flab-line .flab-limit { stroke: var(--flab-text-quiet); stroke-width: 1.5; stroke-dasharray: 6 4; }
.flab-line .flab-line-path { fill: none; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
.flab-line .flab-leader { fill: none; stroke-width: 1.5; }
.flab-line circle { stroke: var(--flab-panel); stroke-width: 2; paint-order: stroke; }
.flab-line .flab-pointer { position: absolute; inset: 0 0 auto; touch-action: pan-y; }
.flab-line .flab-cursor { position: absolute; top: 0; left: 0; width: 1px; background: var(--flab-text-quiet); }
.flab-line .flab-reading { min-height: 1.5em; padding-bottom: 6px; font-variant-numeric: tabular-nums; }
`
