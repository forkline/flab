/**
 * A plan in an answer. Steps that only lead to the next one are a numbered list. With a branch or a
 * way back they are boxes, with lines that say where each leads.
 */
import { draw, make, setAttribute } from '../blocks/dom.ts'
import { aroundPath, type Edge, laneRoom, routeArcs } from '../blocks/stage-layout.ts'
import { makePill } from '../blocks/tone.ts'
import type { PlanRow } from './read.ts'
import { coded } from './words.ts'

const isInARow = (rows: readonly PlanRow[]) =>
  rows.every(
    ({ next }, index) =>
      next.length === (index + 1 < rows.length ? 1 : 0) && (next[0] ?? index + 1) === index + 1,
  )

/** The name, the note and the state of one step. */
function step({ title, note, state }: PlanRow) {
  const line = make('div', 'flab-step')
  line.append(coded(make('span', 'flab-name'), title))
  if (note) line.append(' ', coded(make('span', 'flab-quiet'), note))
  if (state) line.append(' ', makePill(state))
  return line
}

export function plan(place: HTMLElement, label: string, rows: readonly PlanRow[]) {
  const list = make('ol')
  list.setAttribute('aria-label', label.replaceAll('`', ''))
  const items = rows.map((row) => {
    const item = make('li')
    item.append(step(row))
    return item
  })
  list.append(...items)
  if (isInARow(rows)) {
    list.className = 'flab-steps'
    place.append(list)
    return
  }

  const edges: Edge[] = rows.flatMap(({ next }, from) =>
    next.map((to) => ({ from, to, outcomes: [] })),
  )
  rows.forEach(({ next }, index) => {
    const words = ways(rows, next, index)
    if (words) items[index]?.append(words)
  })
  const flow = make('div', 'flab-flow')
  const lines = draw('svg', { 'aria-hidden': 'true' })
  flow.append(lines, list)
  place.append(flow)

  const arcs = routeArcs(edges, 'back', true)
  const lanes = (side: 'skip' | 'back') =>
    Math.max(0, ...arcs.filter((arc) => arc.side === side).map((arc) => arc.lane + 1))

  function paint() {
    const width = flow.clientWidth
    if (width === 0) return
    const { lane, most } = laneRoom(width, lanes('skip'), lanes('back'))
    const left = most.skip ? most.skip * lane + 10 : 0
    const right = most.back ? most.back * lane + 10 : 0
    list.style.margin = `0 ${right}px 0 ${left}px`
    const spots = items.map((item) => ({
      top: item.offsetTop,
      height: item.offsetHeight,
      left: item.offsetLeft,
      right: item.offsetLeft + item.offsetWidth,
    }))
    const paths = edges
      .filter(({ from, to }) => to === from + 1)
      .map((edge) => {
        const [a, b] = [spots[edge.from], spots[edge.to]] as [Spot, Spot]
        const x = a.left + 24
        const end = b.top - 1
        return {
          back: false,
          line: `M${x} ${a.top + a.height}V${end}`,
          tip: `M${x - 5} ${end - 6}l5 6l5 -6`,
        }
      })
    for (const arc of arcs) {
      // Without a lane of its own it isn't drawn, and the words in the box say it.
      if (arc.lane >= most[arc.side]) continue
      const [a, b] = [spots[arc.edge.from], spots[arc.edge.to]] as [Spot, Spot]
      const sideOf = (spot: Spot) => (arc.side === 'skip' ? spot.left : spot.right)
      paths.push({
        back: arc.side === 'back',
        ...aroundPath(
          arc,
          { y: a.top + a.height * arc.leaves, edge: sideOf(a) },
          { y: b.top + b.height * arc.arrives, edge: sideOf(b) },
          sideOf(a),
          lane,
        ),
      })
    }
    setAttribute(lines, 'width', String(width))
    setAttribute(lines, 'height', String(flow.clientHeight))
    lines.replaceChildren(
      ...paths.map(({ back, line, tip }) => {
        const group = draw('g', back ? { class: 'flab-back' } : {})
        group.append(draw('path', { d: line }), draw('path', { class: 'flab-tip', d: tip }))
        return group
      }),
    )
  }
  interface Spot {
    top: number
    height: number
    left: number
    right: number
  }
  // Also when it gets its place, and when a title takes another line.
  const resized = new ResizeObserver(paint)
  resized.observe(flow)
  resized.observe(list)
}

/** Where a step leads, if that isn't only to the one below it. */
function ways(rows: readonly PlanRow[], next: readonly number[], index: number) {
  const isLast = index === rows.length - 1
  if (next.length === 1 && next[0] === index + 1) return
  if (next.length === 0)
    return isLast ? undefined : make('div', 'flab-unseen', 'Nothing comes next.')
  const back = next.length === 1 && (next[0] as number) < index
  const element = make('div', 'flab-way', back ? 'Back to ' : 'Then ')
  element.dataset.back = String(back)
  next.forEach((to, at) => {
    if (at) element.append(at === next.length - 1 ? ' and ' : ', ')
    coded(element, rows[to]?.title ?? '')
  })
  return element
}

export const planStyle = `
/* The block takes the marks of its lists away, and a plan in a row is a numbered one. */
.flab-answered .flab-block ol.flab-steps { margin: 0; padding: 0 0 0 1.7em; list-style: decimal; }
.flab-answered ol.flab-steps li { margin: 0; padding: 3px 0; }
.flab-answered ol.flab-steps li::marker { color: var(--flab-text-quiet); }
.flab-answered .flab-step { display: flex; flex-wrap: wrap; align-items: baseline; column-gap: 8px; min-width: 0; overflow-wrap: anywhere; }
.flab-answered .flab-step > span { min-width: 0; unicode-bidi: isolate; }
.flab-answered .flab-step .flab-pill { margin-left: auto; }
.flab-answered .flab-flow { position: relative; }
.flab-answered .flab-flow svg { position: absolute; top: 0; left: 0; pointer-events: none; }
.flab-answered .flab-flow ol { display: grid; gap: 14px; margin: 0; padding: 0; list-style: none; }
.flab-answered .flab-flow li { margin: 0; padding: 5px 10px; border: 1px solid var(--flab-line); border-radius: var(--flab-shape-item); }
.flab-answered .flab-flow .flab-name { font-weight: 600; }
.flab-answered .flab-way { color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); overflow-wrap: anywhere; }
.flab-answered .flab-way[data-back=true] { color: var(--flab-attention-text); }
.flab-answered .flab-unseen { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
.flab-answered .flab-flow path { fill: none; stroke: var(--flab-text-quiet); stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; }
.flab-answered .flab-flow .flab-back { --flab-back: var(--flab-attention-text); }
.flab-answered .flab-flow .flab-back path { stroke: var(--flab-back); }
.flab-answered .flab-flow .flab-back path:not(.flab-tip) { stroke-dasharray: 5 5; }
`
