import { visibly } from '../visibly.ts'
import { type Block, type BlockOptions, createBlock } from './block.ts'
import { draw as drawSvg, make, setAttribute, setChildren, setText } from './dom.ts'
import {
  type Arc,
  aroundPath,
  type Edge,
  fromPlan,
  isEnd,
  laneRoom,
  orderStages,
  type PlannedStage,
  routeArcs,
  type Stage,
} from './stage-layout.ts'
import { makePill, type Tones } from './tone.ts'

export type { PlannedStage, Stage } from './stage-layout.ts'

export interface StageVisit {
  stage: string
  state?: string
  outcome?: string | null
  /** What its agent asked leave for and didn't get. */
  refused?: string[]
}

/** What a factory's YAML says, and where a run went. Either can be missing. */
export interface StagesData {
  start?: string | undefined
  /** As in the YAML, or the list of a `flab/factory`'s plan. */
  stages?: Readonly<Record<string, Stage>> | readonly PlannedStage[] | undefined
  /** In the order they happened. */
  visits?: readonly StageVisit[]
}

export interface StagesOptions extends BlockOptions, Tones {
  /** The name of the selected stage. Without a factory, the position of the selected visit. */
  selected?: string | number | null
  /** With this, stages can be selected. `visit` is the position of the visit, or of the last one. */
  onSelect?(stage: string, visit: number | undefined): void
}

/**
 * A factory as a drawing, with the state of a run on it. Without a factory it shows the way that
 * the run took.
 */
export function stages(
  place: Element,
  options: StagesOptions = {},
): Block<StagesData, StagesOptions> {
  const body = make('div', 'flab-canvas')
  const lines = drawSvg('svg', { 'aria-hidden': 'true' })
  const list = make('ol')
  body.append(lines, list)
  // What a stage wasn't allowed. A pill has no room for it, and its box can be a button.
  const below = make('div', 'flab-refusals')
  const whole = make('div')
  whole.append(body, below)
  const refusals = new Map<string, HTMLDetailsElement>()
  let now = options
  let data: StagesData = {}
  let items = new Map<string, HTMLLIElement>()
  let selected = options.selected ?? undefined

  /** The element for one stage or visit. The same one every time, so that it keeps the focus. */
  function itemFor(key: string, selectable: boolean, next: Map<string, HTMLLIElement>) {
    const tag = selectable ? 'BUTTON' : 'DIV'
    let item = items.get(key)
    if (item?.firstElementChild?.tagName !== tag) {
      item = make('li')
      const box = make(selectable ? 'button' : 'div', 'flab-stage')
      if (box instanceof HTMLButtonElement) box.type = 'button'
      item.append(box)
    }
    next.set(key, item)
    return { item, box: item.firstElementChild as HTMLElement }
  }

  function finish(next: Map<string, HTMLLIElement>) {
    items = next
    setChildren(list, [...items.values()])
  }

  /** One line per stage that opens to what was refused. An open one stays open. */
  function paintRefusals(of: [stage: string, refused: string[]][]) {
    const next = of.map(([stage, refused]) => {
      let item = refusals.get(stage)
      if (!item) {
        item = make('details', 'flab-small')
        item.append(make('summary'), make('ul'))
        refusals.set(stage, item)
      }
      const [summary, words] = item.children as unknown as [HTMLElement, HTMLElement]
      setText(summary, `${refused.length} refused in ${visibly(stage)}`)
      // The same elements while nothing changes, so that selected text stays selected.
      while (words.childElementCount > refused.length) words.lastElementChild?.remove()
      refused.forEach((one, index) => {
        const line = words.children[index] ?? words.appendChild(make('li'))
        setText(line, visibly(one))
      })
      return item
    })
    setChildren(below, next)
  }

  function choose(key: string | number, stage: string, visit: number | undefined) {
    selected = key
    paint()
    now.onSelect?.(stage, visit)
  }

  /** The way that a run took, one visit after another. */
  function paintPath(visits: readonly StageVisit[]) {
    body.dataset.shape = 'path'
    body.style.height = ''
    lines.replaceChildren()
    paintRefusals([])
    const next = new Map<string, HTMLLIElement>()
    const counts = new Map<string, number>()
    visits.forEach((visit, index) => {
      const count = (counts.get(visit.stage) ?? 0) + 1
      counts.set(visit.stage, count)
      const { item, box } = itemFor(`visit ${index}`, now.onSelect !== undefined, next)
      item.removeAttribute('style')
      box.className = 'flab-stage'
      delete box.dataset.tone
      box.replaceChildren(
        make('span', 'flab-name', count > 1 ? `${visit.stage} (${count})` : visit.stage),
        ' ',
        makePill(visit.outcome ?? visit.state ?? 'unknown', now.tones),
      )
      setAttribute(box, 'aria-current', index === selected ? 'step' : undefined)
      box.onclick = now.onSelect ? () => choose(index, visit.stage, index) : null
    })
    finish(next)
  }

  function paintFactory(factory: Readonly<Record<string, Stage>>, visits: readonly StageVisit[]) {
    const { names, edges } = orderStages(factory, data.start)
    for (const { stage } of visits) if (!names.includes(stage)) names.push(stage)
    const width = body.clientWidth
    if (width === 0) return
    const taken = takenEdges(names, edges, visits)
    const reached = visits.length > 0 ? endOf(names, edges, visits) : undefined
    const ran = visits.length > 0
    const limits = limitsOf(factory, names, edges)

    const wide = acrossLayout(names, edges, width)
    const shape = wide ?? downLayout(names, edges, factory, width, ran, limits)
    body.dataset.shape = wide ? 'across' : 'down'
    body.dataset.tight = String(!wide && (shape.boxes[0]?.width ?? 0) < tight)
    body.style.height = `${shape.height}px`

    const next = new Map<string, HTMLLIElement>()
    const refusedIn: [string, string[]][] = []
    names.forEach((name, index) => {
      const spot = shape.boxes[index] as Box
      const last = visits.findLastIndex((visit) => visit.stage === name)
      const { item, box } = itemFor(name, now.onSelect !== undefined && !isEnd(name), next)
      item.style.transform = `translate(${spot.x}px, ${spot.y}px)`
      item.style.width = `${spot.width}px`
      item.style.height = `${spot.height}px`
      setAttribute(box, 'aria-current', name === selected ? 'step' : undefined)
      if (isEnd(name)) {
        box.className = 'flab-stage flab-stop'
        const tone = name === 'done' ? 'good' : 'bad'
        box.dataset.tone = ran && reached !== name ? 'quiet' : tone
        box.replaceChildren(name)
        return
      }
      const visit = visits[last]
      const active = last >= 0 && last === visits.length - 1 && visit?.outcome == null
      box.className = 'flab-stage'
      box.dataset.tone = active ? 'running' : 'quiet'
      const known = Object.hasOwn(factory, name)
      const stage = known ? factory[name] : undefined
      const pills = make('span', 'flab-pills')
      const times = visits.filter((visit) => visit.stage === name).length
      const limit = limits.get(index)
      if (visit) {
        pills.append(makePill(visit.outcome ?? visit.state ?? 'unknown', now.tones))
        if (limit !== undefined || times > 1) {
          const words = limit === undefined ? `${times} visits` : `${times} of ${limit} visits`
          pills.append(make('span', 'flab-quiet flab-small', words))
        }
        if (visit.refused?.length) {
          pills.append(makePill(`${visit.refused.length} refused`, {}))
          refusedIn.push([name, visit.refused])
        }
      } else if (ran) pills.append(make('span', 'flab-quiet flab-small', 'Not reached'))
      else {
        if (stage?.ask !== undefined)
          pills.append(makePill('Asks you', { 'Asks you': 'attention' }))
        const checks = stage?.checks ?? []
        const shown = checks.length > 2 ? checks.slice(0, 1) : checks
        for (const check of shown) pills.append(makePill(check, { [check]: 'quiet' }))
        if (checks.length > shown.length) {
          const more = makePill(`+${checks.length - 1} checks`)
          more.title = checks.slice(1).join(', ')
          pills.append(more)
        }
        if (limit !== undefined) {
          pills.append(make('span', 'flab-quiet flab-small', `Up to ${limit} visits`))
        }
      }
      const who = make('span', 'flab-who', known ? whoOf(stage) : 'Not in this factory')
      who.title = who.textContent
      // What a person is asked is read, and not only known by its beginning.
      who.toggleAttribute('data-ask', stage?.ask !== undefined && !stage.worker && !stage.run)
      const title = make('span', 'flab-name', name)
      title.title = name
      const ways = edges.filter(({ from }) => from === index)
      const words = make('span', 'flab-hidden-words')
      const said = ways.map((edge) => `${sayWay(edge, names, limits)}.`)
      words.textContent = ` ${said.join(' ')}`
      box.replaceChildren(title, ' ', who, ' ', pills, words)
      if (!wide) {
        for (const edge of ways.filter(({ to }) => to !== index + 1)) {
          const way = make('span', 'flab-way', sayWay(edge, names, limits))
          way.dataset.back = String(edge.to <= index)
          way.setAttribute('aria-hidden', 'true')
          box.append(way)
        }
      }
      box.onclick = now.onSelect ? () => choose(name, name, last < 0 ? undefined : last) : null
    })
    finish(next)
    paintRefusals(refusedIn)

    setAttribute(lines, 'width', String(width))
    setAttribute(lines, 'height', String(shape.height))
    // The way that the run took lies on top.
    const paths = shape.paths.toSorted(
      (a, b) => Number(taken.has(a.edge)) - Number(taken.has(b.edge)),
    )
    lines.replaceChildren(
      ...paths.flatMap(({ edge, line, tip, label }) => {
        const group = drawSvg('g', { class: 'flab-edge' })
        group.dataset.back = String(edge.to <= edge.from)
        if (ran) group.dataset.taken = String(taken.has(edge))
        group.append(drawSvg('path', { d: line }), drawSvg('path', { class: 'flab-tip', d: tip }))
        if (label) {
          const { x, y, anchor, room } = label
          const words = edge.outcomes.join(', ')
          const letters = Math.max(3, Math.floor(room / letter))
          const cut = words.length > letters ? `${words.slice(0, letters - 1)}…` : words
          group.append(drawSvg('text', { x, y, 'text-anchor': anchor }, cut))
        }
        return group
      }),
    )
  }

  function paint() {
    setAttribute(list, 'aria-label', now.label ?? 'Stages')
    const visits = data.visits ?? []
    const factory = factoryOf(data)
    if (factory) paintFactory(factory, visits)
    else paintPath(visits)
  }

  const resized = new ResizeObserver(() => {
    if (body.dataset.shape !== 'path' && !whole.hidden) paint()
  })
  resized.observe(body)

  return createBlock<StagesData, StagesOptions>(place, 'stages', style, options, {
    body: whole,
    isEmpty: (data) => data === null || (!factoryOf(data) && !data.visits?.length),
    changed(changes) {
      if ('selected' in changes) selected = changes.selected ?? undefined
    },
    draw(next, options) {
      data = next
      now = options
      paint()
    },
    remove: () => resized.disconnect(),
  })
}

/** The stages by name, however they were given. Nothing if there are none. */
function factoryOf({ stages }: StagesData) {
  if (!stages) return
  const factory = Array.isArray(stages)
    ? fromPlan(stages as readonly PlannedStage[])
    : (stages as Readonly<Record<string, Stage>>)
  return Object.keys(factory).length > 0 ? factory : undefined
}

/** How often each stage may run that work can come back to, by its place. */
function limitsOf(factory: Readonly<Record<string, Stage>>, names: string[], edges: Edge[]) {
  const limits = new Map<number, number>()
  for (const { from, to } of edges) {
    const name = names[to] as string
    const limit = Object.hasOwn(factory, name) ? factory[name]?.limits?.visits : undefined
    if (to <= from && limit !== undefined) limits.set(to, limit)
  }
  return limits
}

/** Who does the work of a stage. */
function whoOf(stage: Stage | undefined) {
  if (stage?.worker) return stage.worker
  if (stage?.foreman) {
    const workers = stage.workers?.length ? `, with ${stage.workers.join(' and ')}` : ''
    return `${stage.foreman}, foreman${workers}`
  }
  if (stage?.run) return `Runs ${stage.run}`
  if (stage?.ask !== undefined) return stage.ask
  return stage?.worker === undefined && stage?.checks?.length ? 'Without an agent' : 'Nobody yet'
}

function sayWay({ from, to, outcomes }: Edge, names: string[], limits?: Map<number, number>) {
  const limit = to <= from ? limits?.get(to) : undefined
  const back = to === from ? 'again' : to < from ? `back to ${names[to]}` : `on to ${names[to]}`
  const way = limit === undefined ? back : `${back}, up to ${limit} visits`
  return outcomes.length
    ? `${outcomes.join(' or ')}: ${way}`
    : way.charAt(0).toUpperCase() + way.slice(1)
}

function edgeOf(names: string[], edges: Edge[], { stage, outcome }: StageVisit) {
  const from = names.indexOf(stage)
  const ways = edges.filter((edge) => edge.from === from)
  if (outcome == null) return
  return (
    ways.find(({ outcomes }) => outcomes.includes(outcome)) ??
    (ways.length === 1 ? ways[0] : undefined)
  )
}

function takenEdges(names: string[], edges: Edge[], visits: readonly StageVisit[]) {
  return new Set(visits.flatMap((visit) => edgeOf(names, edges, visit) ?? []))
}

/** `done` or `stopped`, if the last visit led there. */
function endOf(names: string[], edges: Edge[], visits: readonly StageVisit[]) {
  const last = visits.at(-1)
  const to = last && edgeOf(names, edges, last)?.to
  const name = to === undefined ? undefined : names[to]
  return name !== undefined && isEnd(name) ? name : undefined
}

interface Box {
  x: number
  y: number
  width: number
  height: number
}
interface Path {
  edge: Edge
  line: string
  tip: string
  label?: { x: number; y: number; anchor: 'start' | 'middle'; room: number }
}
interface Shape {
  height: number
  boxes: Box[]
  paths: Path[]
}

/** About as wide as one letter of a label. */
const letter = 7.4
const stopWidth = 78
/** Boxes narrower than this have no room for a state next to the name. */
const tight = 210
const round = 14

/** From left to right, or undefined if there isn't enough room for that. */
function acrossLayout(names: string[], edges: Edge[], width: number): Shape | undefined {
  const lane = 37
  const boxHeight = 120
  const stops = names.filter(isEnd).length
  const boxes = names.length - stops
  const straight = (at: number) => edges.find(({ from, to }) => from === at && to === at + 1)
  // Between two stages there is room for the words on the line.
  const gaps = names.slice(1).map((_, at) => {
    const words = straight(at)?.outcomes.join(', ').length ?? 0
    return Math.min(150, Math.max(36, words * letter + 34))
  })
  const free = width - 4 - gaps.reduce((a, b) => a + b, 0) - stops * stopWidth
  if (free < boxes * 150) return
  const boxWidth = Math.min(212, free / Math.max(1, boxes))
  const extra = Math.min(40, (free - boxes * boxWidth) / Math.max(1, gaps.length))

  const arcs = routeArcs(edges, 'skip')
  const lanes = (side: Arc['side']) =>
    Math.max(0, ...arcs.filter((arc) => arc.side === side).map((arc) => arc.lane + 1))
  const top = lanes('skip') * lane + (lanes('skip') ? 14 : 2)
  const height = top + boxHeight + lanes('back') * lane + (lanes('back') ? 14 : 2)
  let x = 2
  const spots = names.map((name, at) => {
    const stop = isEnd(name)
    const spot = {
      x,
      y: stop ? top + boxHeight / 2 - 22 : top,
      width: stop ? stopWidth : boxWidth,
      height: stop ? 44 : boxHeight,
    }
    x += spot.width + (gaps[at] ?? 0) + extra
    return spot
  })
  const paths: Path[] = []
  for (const edge of edges) {
    const [a, b] = [spots[edge.from] as Box, spots[edge.to] as Box]
    if (edge.to !== edge.from + 1) continue
    const y = top + boxHeight / 2
    const [start, end] = [a.x + a.width, b.x - 2]
    paths.push({
      edge,
      line: `M${start} ${y}H${end}`,
      tip: `M${end - 7} ${y - 6}l7 6l-7 6`,
      label: { x: (start + end) / 2 - 2, y: y - 9, anchor: 'middle', room: end - start },
    })
  }
  for (const { edge, side, lane: at, leaves, arrives } of arcs) {
    const [a, b] = [spots[edge.from] as Box, spots[edge.to] as Box]
    const up = side === 'skip'
    const direction = up ? -1 : 1
    const y0 = up ? a.y : a.y + a.height
    const y1 = (up ? b.y : b.y + b.height) + 2 * direction
    const y = (up ? top : top + boxHeight) + direction * ((at + 1) * lane - 7)
    const [x0, x1] = [a.x + a.width * leaves, b.x + b.width * arrives]
    const turn = x1 < x0 ? -1 : 1
    const r = Math.min(round, Math.abs(x1 - x0) / 2)
    paths.push({
      edge,
      line:
        `M${x0} ${y0}V${y - direction * r}Q${x0} ${y} ${x0 + turn * r} ${y}` +
        `H${x1 - turn * r}Q${x1} ${y} ${x1} ${y - direction * r}V${y1}`,
      tip: `M${x1 - 6} ${y1 + direction * 7}l6 ${-direction * 7}l6 ${direction * 7}`,
      label: {
        x: (x0 + x1) / 2,
        y: y + 4,
        anchor: 'middle',
        room: Math.max(60, Math.abs(x1 - x0) - 20),
      },
    })
  }
  return { height, boxes: spots, paths }
}

/** One stage below the other. The lines that go around them run next to them. */
function downLayout(
  names: string[],
  edges: Edge[],
  factory: Readonly<Record<string, Stage>>,
  width: number,
  ran: boolean,
  limits: Map<number, number>,
): Shape {
  const gap = 34
  const arcs = routeArcs(edges, 'back', true)
  const lanes = (side: Arc['side']) =>
    Math.max(0, ...arcs.filter((arc) => arc.side === side).map((arc) => arc.lane + 1))
  const { lane, most } = laneRoom(width, lanes('skip'), lanes('back'))
  const left = most.skip ? most.skip * lane + 10 : 2
  const right = most.back ? most.back * lane + 10 : 2
  const boxWidth = Math.min(420, width - left - right)
  let y = 2
  const spots = names.map((name, at) => {
    const ways = edges.filter(({ from, to }) => from === at && to !== at + 1)
    // Long words need a second line.
    const wayLines = ways.reduce(
      (sum, edge) =>
        sum + Math.ceil((sayWay(edge, names, limits).length * letter) / (boxWidth - 32)),
      0,
    )
    const stop = isEnd(name) && !Object.hasOwn(factory, name)
    const stage = Object.hasOwn(factory, name) ? factory[name] : undefined
    // The state of a run, or what is checked and asked, one below the other or in rows.
    const pills = ran
      ? 2
      : Math.min(2, stage?.checks?.length ?? 0) +
        Number(stage?.ask !== undefined) +
        Number(limits.has(at))
    const below = boxWidth < tight ? Math.ceil(pills / 2) * 28 : 0
    const beside = boxWidth < tight ? 0 : pills * 23 + 12
    const spot = {
      x: left,
      y,
      width: stop ? stopWidth : boxWidth,
      height: stop ? 44 : Math.max(64, beside) + wayLines * 20 + below,
    }
    y += spot.height + gap
    return spot
  })
  const paths: Path[] = []
  for (const edge of edges) {
    const [a, b] = [spots[edge.from] as Box, spots[edge.to] as Box]
    if (edge.to !== edge.from + 1) continue
    const x = left + stopWidth / 2
    const [start, end] = [a.y + a.height, b.y - 2]
    paths.push({
      edge,
      line: `M${x} ${start}V${end}`,
      tip: `M${x - 6} ${end - 7}l6 7l6 -7`,
      label: { x: x + 12, y: (start + end) / 2 + 4, anchor: 'start', room: boxWidth - 60 },
    })
  }
  for (const arc of arcs) {
    // Without a lane of its own it isn't drawn, and the words in the box say it.
    if (arc.lane >= most[arc.side]) continue
    const [a, b] = [spots[arc.edge.from] as Box, spots[arc.edge.to] as Box]
    const sideOf = (box: Box) => (arc.side === 'skip' ? box.x : box.x + box.width)
    paths.push({
      edge: arc.edge,
      ...aroundPath(
        arc,
        { y: a.y + a.height * arc.leaves, edge: sideOf(a) },
        { y: b.y + b.height * arc.arrives, edge: sideOf(b) },
        arc.side === 'skip' ? left : left + boxWidth,
        lane,
      ),
    })
  }
  return { height: y - gap + 2, boxes: spots, paths }
}

const style = `
.flab-stages .flab-canvas { position: relative; }
.flab-stages svg { position: absolute; inset: 0; pointer-events: none; }
.flab-stages .flab-stage { position: relative; }
.flab-stages .flab-refusals { color: var(--flab-text-quiet); }
.flab-stages .flab-refusals details { margin: 0; }
.flab-stages .flab-refusals summary { width: fit-content; min-height: 24px; margin-top: 4px; padding: 0 6px; cursor: default; }
.flab-stages .flab-refusals li { padding: 2px 0 2px 16px; color: var(--flab-text); white-space: pre-wrap; }
@media (pointer: coarse) { .flab-stages .flab-refusals summary { min-height: 44px; line-height: 44px; } }

/* The way of a run. */
.flab-stages [data-shape=path] svg { display: none; }
.flab-stages [data-shape=path] ol { display: flex; flex-wrap: wrap; gap: 6px 0; }
.flab-stages [data-shape=path] li { display: flex; align-items: center; min-width: 0; }
.flab-stages [data-shape=path] li:not(:last-child)::after { margin: 0 8px; color: var(--flab-text-quiet); content: '→' / ''; }
.flab-stages [data-shape=path] .flab-stage {
  display: flex; align-items: center; justify-content: space-between; gap: 8px; min-width: 0; min-height: 44px;
  padding: 0 10px 0 14px; border-radius: var(--flab-shape-button); background: var(--flab-quiet); font-weight: 600;
}
.flab-stages [data-shape=path] .flab-stage[aria-current] { background: var(--flab-selected-fill); color: var(--flab-selected-text); }
.flab-stages [data-shape=path] button:hover { box-shadow: inset 0 0 0 1px var(--flab-text-quiet); }
@container (width < 600px) {
  .flab-stages [data-shape=path] ol { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 155px), 1fr)); gap: 6px; }
  .flab-stages [data-shape=path] li:not(:last-child)::after { content: none; }
  .flab-stages [data-shape=path] .flab-stage { flex: 1; gap: 4px; padding: 0 8px 0 12px; }
  .flab-stages [data-shape=path] .flab-pill { padding: 1px 8px; }
}

/* The drawing. */
.flab-stages :is([data-shape=across], [data-shape=down]) li { position: absolute; top: 0; left: 0; }
.flab-stages :is([data-shape=across], [data-shape=down]) .flab-stage {
  display: flex; flex-direction: column; align-items: start; gap: 3px; width: 100%; height: 100%; padding: 12px 15px;
  overflow: hidden; border: 1.5px solid var(--flab-line); border-radius: var(--flab-shape-item); background: var(--flab-panel);
  line-height: 1.35; text-align: left;
}
.flab-stages [data-shape] button.flab-stage:hover { border-color: var(--flab-text-quiet); }
.flab-stages :is([data-shape=across], [data-shape=down]) .flab-stage[data-tone=running] { border: 2px solid var(--flab-selected-text); }
.flab-stages :is([data-shape=across], [data-shape=down]) .flab-stage[aria-current] { border-color: var(--flab-selected-text); background: var(--flab-selected-fill); }
.flab-stages li .flab-name { max-width: 100%; overflow: hidden; font-weight: 600; text-overflow: ellipsis; unicode-bidi: isolate; white-space: nowrap; }
.flab-stages :is([data-shape=across], [data-shape=down]) .flab-name::first-letter { text-transform: uppercase; }
.flab-stages :is([data-shape=across], [data-shape=down]) .flab-name { display: block; font-size: 1.07em; }
.flab-stages .flab-who { max-width: 100%; overflow: hidden; color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); text-overflow: ellipsis; white-space: nowrap; }
.flab-stages [data-shape=across] .flab-who[data-ask] { display: -webkit-box; flex: none; overflow: hidden; white-space: normal; -webkit-box-orient: vertical; -webkit-line-clamp: 2; }
.flab-stages .flab-pills { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 6px; max-width: 100%; margin-top: auto; overflow: hidden; white-space: nowrap; }
.flab-stages [data-shape=down] .flab-stage { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-content: center; gap: 0 10px; padding: 6px 15px; }
.flab-stages [data-shape=down] :is(.flab-name, .flab-who) { grid-column: 1; }
.flab-stages [data-shape=down] .flab-pills { grid-row: 1 / span 2; grid-column: 2; flex-direction: column; align-items: end; gap: 2px; margin: 0; }
.flab-stages [data-tight=true] .flab-pills { grid-row: auto; grid-column: 1 / -1; flex-flow: row wrap; justify-self: start; margin: 3px 0 2px; }
.flab-stages .flab-way { grid-column: 1 / -1; font-size: var(--flab-type-size-small); line-height: 20px; }
.flab-stages .flab-way[data-back=true] { color: var(--flab-attention-text); }
.flab-stages :is([data-shape=across], [data-shape=down]) .flab-stop {
  display: grid; grid-template-columns: auto; align-content: center; justify-content: center; padding: 0; border: 0; border-radius: 22px; font-weight: 700; text-transform: capitalize;
}
.flab-stages .flab-stop[data-tone=good] { background: var(--flab-good-fill); color: var(--flab-good-text); }
.flab-stages .flab-stop[data-tone=bad] { background: var(--flab-bad-fill); color: var(--flab-bad-text); }
.flab-stages .flab-stop[data-tone=quiet] { background: var(--flab-quiet); color: var(--flab-text-quiet); }
.flab-stages .flab-edge { --flab-stroke: var(--flab-text); }
.flab-stages .flab-edge[data-back=true] { --flab-stroke: var(--flab-attention-text); }
.flab-stages .flab-edge[data-taken=false] { --flab-stroke: var(--flab-text-quiet); }
.flab-stages .flab-edge path { fill: none; stroke: var(--flab-stroke); stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
.flab-stages .flab-edge[data-taken=false] path { stroke-width: 1; }
.flab-stages .flab-edge[data-taken=true] path { stroke-width: 2.5; }
/* A line back to an earlier stage. */
.flab-stages .flab-edge[data-back=true] path:not(.flab-tip) { stroke-dasharray: 5 5; }
.flab-stages .flab-edge text {
  fill: var(--flab-stroke); font: 600 13px var(--flab-type-text);
  paint-order: stroke; stroke: var(--flab-panel); stroke-width: 8px; stroke-linejoin: round;
}
.flab-stages .flab-edge[data-taken=false] text { font-weight: 400; }
`
