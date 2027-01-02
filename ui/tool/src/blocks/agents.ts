/**
 * The map of agents: who works, who asks you, what went wrong, and who belongs to whom. It's a
 * tree, and it is one for a screen reader too.
 */

import { visibly } from '../visibly.ts'
import {
  cutWidth,
  type Life,
  lifeOf,
  type Scale,
  sayCut,
  sayLife,
  sayTime,
  scaleOf,
  ticksOf,
} from './agents-time.ts'
import {
  type AgentNode,
  type AgentRow,
  type AgentRowState,
  countAgents,
  counted,
  countedAgents,
  countedWords,
  howMany,
  keyOf,
  type Line,
  lineage,
  linesOf,
  mainOf,
  saidOfStop,
  tally,
  treeOf,
} from './agents-tree.ts'
import { type Block, type BlockOptions, createBlock } from './block.ts'
import { draw, make, setAttribute, setChildren, setText } from './dom.ts'
import { calm, format } from './format.ts'

export {
  type AgentCounts,
  type AgentKind,
  type AgentRef,
  type AgentRow,
  type AgentRowState,
  type AgentSpan,
  countAgents,
  countWords,
  keyOf,
  lineage,
  saidOfStop,
} from './agents-tree.ts'

export interface AgentsOptions extends BlockOptions {
  /** The selected agent: `connection/id` of its `ref`, or its `id` in a list without refs. */
  selected?: string | null
  /** With this, agents can be selected. */
  onSelect?(agent: AgentRow): void
  /** The same agents as a tree, or as lanes over time. `tree` if you leave it out. */
  look?: 'tree' | 'time'
  /** The person chose the other look. */
  onLook?(look: 'tree' | 'time'): void
  /** Whether this one gets a "Stop", which is said with its name, such as "Stop Look at the tests". */
  canStop?(agent: AgentRow): boolean
  /** The person pressed the "Stop" of this one. */
  onStop?(agent: AgentRow): void
  /** The place that the whole list is about, such as `Forkline`. It isn't said again at each. */
  of?: string
}

const states: Record<AgentRowState, string> = {
  queued: 'Queued',
  starting: 'Starting',
  working: 'Working',
  waiting: 'Waiting',
  asking: 'Asks you',
  done: 'Done',
  failed: 'Failed',
  stopped: 'Stopped',
  unknown: 'Unknown',
}

const stateOf = ({ state }: AgentRow): AgentRowState =>
  Object.hasOwn(states, state) ? state : 'unknown'

/** Time still passes for these. */
const live = new Set<AgentRowState>(['queued', 'starting', 'working', 'waiting', 'asking'])

/** News older than this say when they are from. */
const late = 60_000

const timeOf = (value: AgentRow['started']) => {
  if (value === undefined || value === null) return undefined
  const time = typeof value === 'number' ? value : Date.parse(value)
  return Number.isNaN(time) ? undefined : time
}

const titleOf = ({ title, role }: AgentRow) => visibly(title || role || 'Untitled agent')

const inside = (text: string) => visibly(text.length > 300 ? `${text.slice(0, 300)}…` : text)

/** Three dots, for a line that stands for several agents. It isn't one, and has no state. */
function several() {
  const svg = draw('svg', { viewBox: '0 0 20 20', 'aria-hidden': 'true', class: 'flab-mark' })
  svg.dataset.state = 'several'
  svg.append(...[5, 10, 15].map((cx) => draw('circle', { cx, cy: 10, r: 1.6 })))
  return svg
}

type Shape = 'round' | 'diamond' | 'cloud'

/** An agent is round, what belongs to a run is a diamond, and what is elsewhere is a cloud. */
const shapeOf = ({ place, kind }: AgentRow): Shape =>
  place ? 'cloud' : kind && kind !== 'agent' ? 'diamond' : 'round'

/** "pull request #7 open", from what the other side says. */
function pullRequests({ reports }: AgentRow) {
  const all = (reports ?? []).filter(({ what }) => what === 'pull_request')
  const [first] = all
  if (!first) return ''
  const number = first.url?.match(/\/pull\/(\d+)$/)?.[1]
  const words = ['pull request', number && `#${number}`, first.state && inside(first.state)]
  const more = all.length > 1 ? ` and ${all.length - 1} more` : ''
  return words.filter(Boolean).join(' ') + more
}

const cloudPath = 'M5.3 15.8h9.4a3.7 3.7 0 0 0 .5-7.4a5.3 5.3 0 0 0-10.2-.8a4.1 4.1 0 0 0 .3 8.2z'

/** A shape for each state, so that the colour is never needed, and one for where it belongs. */
function mark(state: AgentRowState, shape: Shape = 'round') {
  const svg = draw('svg', { viewBox: '0 0 20 20', 'aria-hidden': 'true', class: 'flab-mark' })
  svg.dataset.state = state
  svg.dataset.shape = shape
  const circle = (r: number, name: string) => {
    // A cloud as small as a dot would be a dot, so only what goes around is one.
    if (shape === 'cloud' && r >= 7) return draw('path', { d: cloudPath, class: name })
    if (shape !== 'diamond') return draw('circle', { cx: 10, cy: 10, r, class: name })
    const half = r * 0.86
    return draw('rect', {
      x: 10 - half,
      y: 10 - half,
      width: half * 2,
      height: half * 2,
      rx: r * 0.24,
      transform: 'rotate(45 10 10)',
      class: name,
    })
  }
  const path = (d: string, name: string) => draw('path', { d, class: name })
  const shapes: Record<AgentRowState, () => SVGElement[]> = {
    queued: () => [circle(7, 'ring dots')],
    starting: () => [circle(7, 'ring dashes'), circle(2.5, 'fill')],
    working: () => [
      circle(8, 'halo'),
      ...(shape === 'cloud' ? [circle(7.5, 'ring')] : []),
      circle(shape === 'cloud' ? 3 : 4.5, 'fill'),
    ],
    waiting: () => [circle(7.5, 'ring'), path('M8 7v6M12 7v6', 'stroke')],
    asking: () => [circle(9, 'fill'), path('M10 5.5v5.5M10 14.4v.1', 'on')],
    done: () => [circle(7.5, 'ring faint'), path('M6.6 10.3l2.3 2.3l4.5-4.7', 'stroke')],
    failed: () => [circle(9, 'fill'), path('M7 7l6 6M13 7l-6 6', 'on')],
    stopped: () => [circle(7.5, 'ring'), draw('rect', { x: 7, y: 7, width: 6, height: 6, rx: 1 })],
    unknown: () => [
      circle(7.5, 'ring dashes'),
      path('M8 8.2a2 2 0 1 1 2.6 1.9c-.5.2-.6.6-.6 1.1M10 13.9v.1', 'stroke'),
    ],
  }
  svg.append(...shapes[state]())
  return svg
}

interface Row {
  element: HTMLLIElement
  guides: HTMLElement
  mark: SVGElement | undefined
  kind: HTMLElement
  place: HTMLElement
  heard: HTMLElement
  name: HTMLElement
  by: HTMLElement
  track: HTMLElement
  when: HTMLElement
  away: HTMLElement
  fold: HTMLElement
  second: HTMLElement
  where: HTMLElement
  raw: HTMLElement
  folded: HTMLElement
  end: HTMLElement
  state: HTMLElement
  time: HTMLElement
  /** Only at one that can be stopped. */
  stop?: HTMLButtonElement
  /** What was drawn last, so that only a change of state shows as one. */
  was?: AgentRowState | 'several'
}

function makeRow(): Row {
  const element = make('li', 'flab-agent')
  element.setAttribute('role', 'treeitem')
  const guides = make('span', 'flab-guides')
  guides.setAttribute('aria-hidden', 'true')
  const words = make('span', 'flab-words')
  const head = make('span', 'flab-head')
  const name = make('span', 'flab-name')
  const by = make('span', 'flab-hidden-words')
  const away = make('span', 'flab-elsewhere')
  // Its cloud says it to who can see.
  away.append(make('span', 'flab-hidden-words', 'Elsewhere: '))
  const fold = make('span', 'flab-fold')
  fold.setAttribute('aria-hidden', 'true')
  const kind = make('span', 'flab-kind')
  const place = make('span', 'flab-place')
  head.append(away, name, kind, place, by)
  const track = make('span', 'flab-track')
  track.setAttribute('aria-hidden', 'true')
  const when = make('span', 'flab-when')
  const second = make('span', 'flab-second')
  const where = make('span', 'flab-where')
  const folded = make('span', 'flab-inside')
  const raw = make('span', 'flab-where flab-raw')
  words.append(head, second, where, raw, folded)
  const end = make('span', 'flab-end')
  const state = make('span', 'flab-state')
  const time = make('span', 'flab-time')
  const heard = make('span', 'flab-heard')
  end.append(state, ' ', time, heard)
  element.append(guides, words, track, end, fold, when)
  const mark = undefined
  const parts = { element, guides, mark, kind, name, by, away, fold, second, where, raw, folded }
  return { ...parts, place, heard, track, when, end, state, time }
}

/**
 * The word that tells a run from an agent, also for who can't see its shape. It stands after the
 * name, and is heard apart from it: a run named "Run tests" is "Run tests, a run". A stage says
 * whose stage it is, after that.
 */
function paintKind(element: HTMLElement, kind: string) {
  const word = kind === 'run' ? 'run' : ''
  if (element.textContent === (word && `, a ${word}`)) return
  element.replaceChildren(...(word ? [make('span', 'flab-hidden-words', ', a '), word] : []))
}

/** What a lane shows: what was recorded, and how it ended. */
function paintTrack(
  row: Row,
  lanes: { life: Life; run: boolean; away: boolean }[],
  scale: Scale,
  ended: string,
  across: HTMLElement[],
) {
  const parts: HTMLElement[] = []
  const bar = (name: string, from: number, to?: number) => {
    const part = make('span', `flab-bar flab-${name}`)
    part.style.left = scale.at(from)
    if (to !== undefined) part.style.width = `calc(${scale.at(to)} - ${scale.at(from)})`
    parts.push(part)
    return part
  }
  const alone = lanes.length === 1
  for (const { life, run, away } of lanes) {
    const { start, end } = life
    if (start === undefined) continue
    // It was there from its start to its end, also where nothing more is known.
    const last = Math.max(end ?? start, ...life.spans.map(({ to }) => to))
    if (alone) bar('life', start, last).dataset.run = String(run)
    for (const span of life.spans) {
      const part = bar(span.state === 'there' ? 'working' : span.state, span.from, span.to)
      part.dataset.open = String(span.open)
      part.dataset.run = String(run)
      part.dataset.away = String(away)
      part.dataset.shared = String(!alone)
      // Only that it was there, and not that it worked.
      part.dataset.there = String(span.state === 'there')
    }
    if (!alone) continue
    bar('start', start)
    // Since it was last heard of, nobody here knows.
    if (life.open && life.heard !== undefined) bar('unheard', last, scale.to)
    if (!life.open) bar('stop', last).dataset.state = ended
  }
  if (parts.length === 0) parts.push(make('span', 'flab-untimed', 'Time unknown'))
  row.track.replaceChildren(...parts, ...across)
}

/** The lines from each agent to those that it started. */
function paintGuides(row: Row, { depth, goesOn, open, shared }: Line) {
  const key = `${depth} ${goesOn.join()} ${open === true && !(shared && !open)}`
  if (row.guides.dataset.key === key) return
  row.guides.dataset.key = key
  const guide = (column: number, kind: string) => {
    const line = make('span', `flab-guide flab-${kind}`)
    line.style.setProperty('--column', String(column))
    return line
  }
  const all = goesOn.slice(0, -1).flatMap((on, column) => (on ? [guide(column, 'through')] : []))
  if (depth > 0) {
    all.push(guide(depth - 1, 'elbow'))
    if (goesOn[depth - 1]) all.push(guide(depth - 1, 'after'))
  }
  if (open) all.push(guide(depth, 'stub'))
  row.guides.replaceChildren(...all)
}

export function agents(
  place: Element,
  options: AgentsOptions = {},
): Block<readonly AgentRow[], AgentsOptions> {
  const body = make('div', 'flab-scrolls')
  const counts = make('div', 'flab-counts')
  counts.setAttribute('role', 'group')
  counts.setAttribute('aria-label', 'Counts')
  const total = make('span', 'flab-total')
  const looks = make('span', 'flab-looks')
  looks.setAttribute('role', 'group')
  looks.setAttribute('aria-label', 'Look')
  const lookButtons = (['tree', 'time'] as const).map((name) => {
    const button = make('button', 'flab-look')
    button.type = 'button'
    button.append(make('span', 'flab-chip', name === 'tree' ? 'Tree' : 'Time'))
    button.onclick = () => turn(name)
    looks.append(button)
    return { name, button }
  })
  const tree = make('ul', 'flab-scroller')
  tree.setAttribute('role', 'tree')
  const axis = make('div', 'flab-axis')
  axis.setAttribute('aria-hidden', 'true')
  const legend = make('div', 'flab-legend')
  legend.setAttribute('aria-hidden', 'true')
  const header = make('div', 'flab-header')
  header.append(counts, looks)
  const key = make('button', 'flab-key-toggle', 'Legend')
  key.type = 'button'
  key.setAttribute('aria-expanded', 'false')
  key.onclick = () => {
    const open = key.getAttribute('aria-expanded') !== 'true'
    key.setAttribute('aria-expanded', String(open))
  }
  body.append(header, axis, tree, key, legend)

  let now = options
  let data: readonly AgentRow[] = []
  let lines: Line[] = []
  let selected = options.selected ?? null
  let look = options.look ?? 'tree'
  let scale: Scale | undefined
  let lives = new Map<AgentRow, Life>()
  /** What lies over every lane, made once and copied into each. */
  let overAll: HTMLElement[] = []
  /** The width of the lanes that the axis was drawn for. */
  let drawn = 0
  /** The line that the keyboard is on. */
  let current: string | undefined
  const chosen = new Map<string, boolean>()
  const rows = new Map<string, Row>()
  const countButtons = new Map<string, HTMLButtonElement>()
  let timer: ReturnType<typeof setInterval> | undefined

  function paintTime(row: Row, agent: AgentRow) {
    const state = stateOf(agent)
    const started = timeOf(agent.started)
    const heard = agent.place ? timeOf(agent.seen) : undefined
    const ended = timeOf(agent.ended) ?? (live.has(state) ? (heard ?? Date.now()) : undefined)
    const words: string[] = []
    if (started !== undefined && ended !== undefined) {
      const seconds = Math.max(0, Math.round((ended - started) / 1000))
      words.push(format(calm(seconds), { format: 'duration' }))
    }
    // Over time there is only room for how long.
    if (agent.cost && look === 'tree') words.push(format(agent.cost, { format: 'money' }))
    setText(row.time, words.join(' · '))
  }

  /** The second line: what it does or asks, or why it ended. */
  function saidBy(agent: AgentRow) {
    if (agent.kind === 'group') return 'Which were started here isn’t known'
    const state = stateOf(agent)
    // One that asks says its question first, and nothing is lost: it isn't asked while it stops.
    if (agent.stop && state !== 'asking') return inside(saidOfStop(agent.stop))
    const words = {
      queued: agent.doing,
      starting: agent.doing,
      working: agent.doing,
      waiting: agent.waits_for
        ? `Waits for ${agent.waits_for} agent${agent.waits_for > 1 ? 's' : ''}`
        : undefined,
      asking: agent.asks ?? agent.doing,
      done: undefined,
      failed: agent.why,
      stopped: agent.why,
      unknown: agent.why ?? 'Flab didn’t note how it ended',
    }[state]
    if (!words) return ''
    // Quoted, so that what an agent asks can't be taken for Flab's own words.
    return state === 'asking' ? `“${inside(words)}”` : inside(words)
  }

  /** The other side's own word, if it isn't the one that Flab says. */
  function rawWord(agent: AgentRow) {
    const { word } = agent
    if (!word || word.toLowerCase() === states[stateOf(agent)].toLowerCase()) return ''
    return `“${inside(word)}” there`
  }

  function paintStop(row: Row, agent: AgentRow | undefined) {
    const has = !!agent && !!now.onStop && now.canStop?.(agent) === true
    if (!has) {
      // The keyboard stays on the line.
      if (row.stop && row.stop === focused()) row.element.focus()
      row.stop?.remove()
      row.stop = undefined
      return
    }
    if (!row.stop) {
      row.stop = make('button', 'flab-stop-agent', 'Stop')
      row.stop.type = 'button'
      row.element.insertBefore(row.stop, row.fold)
    }
    setAttribute(row.stop, 'aria-label', `Stop ${titleOf(agent)}`)
  }

  const focused = () => (tree.getRootNode() as Document | ShadowRoot).activeElement

  /** For one that is elsewhere: where, and since when there is no news. */
  function paintWhere(row: Row, line: Line, agent: AgentRow) {
    const words: string[] = []
    const above = line.node?.parent?.agent.place ?? null
    // Its name stands after the agent's, once for all that are below it there.
    // A group has the name of its place.
    const named =
      agent.place && agent.place !== above && agent.place !== now.of && agent.kind !== 'group'
    setText(row.place, named ? inside(agent.place ?? '') : '')
    const main = mainOf(data)
    if (agent.place && !line.parent && main && main !== agent && agent.kind !== 'group')
      words.push('Who started it isn’t known')
    const made = agent.place ? pullRequests(agent) : ''
    if (made) words.push(`${visibly(agent.place ?? '')} says: ${made}`)
    const raw = rawWord(agent)
    // Where Flab has no word of its own, the other side's is all there is.
    const isKnown = !agent.place || stateOf(agent) !== 'unknown'
    if (raw && !isKnown) words.push(raw)
    setText(row.raw, raw && isKnown ? raw : '')
    // What works on this computer is heard when it says something, however long that takes.
    const seen = agent.place ? timeOf(agent.seen) : undefined
    const stale = seen !== undefined && Date.now() - seen > late
    // Fresh news say nothing about their age.
    const news = stale
    let heard = ''
    if (news) {
      const since = Math.round((Date.now() - seen) / 1000)
      // How long ago somebody was heard doesn't need seconds.
      const ago = format(since < 60 ? since : Math.round(since / 60) * 60, { format: 'duration' })
      words.push(`${words.length ? 'last' : 'Last'} seen ${ago} ago`)
      heard = `seen ${ago} ago`
    }
    setText(row.heard, heard)
    setText(row.where, words.join(' · '))
    row.element.dataset.stale = String(stale)
  }

  function paintFolded(element: HTMLElement, hidden: AgentNode[]) {
    if (hidden.length === 0) {
      element.replaceChildren()
      delete element.dataset.key
      return
    }
    const found = tally(hidden.map((node) => node.agent))
    const key = `${hidden.length} ${JSON.stringify(found)}`
    if (element.dataset.key === key) return
    element.dataset.key = key
    const parts: (Node | string)[] = [make('span', '', `${hidden.length} folded`)]
    for (const {
      count,
      states: [state],
      words,
    } of counted) {
      const n = found[count]
      if (n === 0 || state === undefined) continue
      const part = make('span', 'flab-part')
      part.dataset.state = state
      part.append(mark(state), words(n))
      parts.push(' · ', part)
    }
    element.replaceChildren(...parts)
  }

  function paintRow(line: Line) {
    let row = rows.get(line.key)
    if (!row) {
      row = makeRow()
      rows.set(line.key, row)
    }
    const { element } = row
    element.dataset.key = line.key
    element.style.setProperty('--depth', String(line.depth))
    setAttribute(element, 'aria-level', String(line.depth + 1))
    setAttribute(element, 'aria-posinset', String(line.position))
    setAttribute(element, 'aria-setsize', String(line.size))
    setAttribute(element, 'aria-expanded', line.open === undefined ? undefined : String(line.open))
    const agent = line.node?.agent
    const state = agent ? stateOf(agent) : 'several'
    setAttribute(
      element,
      'aria-selected',
      agent && now.onSelect ? String(keyOf(agent) === selected) : undefined,
    )
    element.dataset.state = state
    element.dataset.top = String(line.depth === 0)
    element.dataset.shared = String(!agent)
    paintGuides(row, line)
    const kind = agent?.kind ?? 'agent'
    element.dataset.kind = kind
    const shape = agent ? shapeOf(agent) : 'round'
    if (kind === 'group') {
      if (!row.mark) {
        row.mark = draw('svg', { viewBox: '0 0 20 20', 'aria-hidden': 'true', class: 'flab-mark' })
        row.mark.append(draw('path', { d: cloudPath, class: 'ring' }))
        element.insertBefore(row.mark, element.children[1] ?? null)
      }
    } else if (
      !row.mark ||
      row.mark.dataset.state !== state ||
      (agent && row.mark.dataset.shape !== shape)
    ) {
      const next = state === 'several' ? several() : mark(state, shape)
      if (row.mark) row.mark.replaceWith(next)
      else element.insertBefore(next, element.children[1] ?? null)
      row.mark = next
    }
    if (row.was && row.was !== state) {
      // Starts again if it changed again while it showed.
      element.classList.remove('flab-changed')
      void element.offsetWidth
      element.classList.add('flab-changed')
    }
    row.was = state
    const count = line.shared?.length ?? 0
    setText(row.name, agent ? titleOf(agent) : `${count} finished agents`)
    row.away.hidden = !agent?.place
    paintKind(row.kind, kind)
    row.name.title = row.name.textContent ?? ''
    const above = line.node?.parent
    const by = above && agent ? lineage(agent, titleOf(above.agent)) : ''
    setText(row.by, by && `, ${by.charAt(0).toLowerCase()}${by.slice(1)}`)
    row.fold.hidden = line.open === undefined
    const second = agent ? saidBy(agent) : ''
    setText(row.second, second)
    row.second.title = second
    if (agent) paintWhere(row, line, agent)
    else {
      setText(row.where, '')
      setText(row.raw, '')
      setText(row.place, '')
      setText(row.heard, '')
      element.dataset.stale = 'false'
    }
    paintFolded(row.folded, agent ? line.hidden : [])
    // A group has no state of its own: what is in it has.
    setText(row.state, state === 'several' || kind === 'group' ? '' : states[state])
    if (agent) paintTime(row, agent)
    else setText(row.time, '')
    // With nothing below the name, the time stands next to the state, and the line stays low.
    // A run has its word before the name, so the time goes below the state.
    const low = !second && !row.where.textContent && line.hidden.length === 0
    element.dataset.low = String(low && kind !== 'run')
    paintLane(row, line)
    paintStop(row, agent)
    return element
  }

  function paintLane(row: Row, line: Line) {
    const agent = line.node?.agent
    if (look !== 'time' || !scale) {
      row.track.replaceChildren()
      row.when.replaceChildren()
      return
    }
    const of = agent ? [agent] : (line.shared ?? []).map((node) => node.agent)
    const all = of.flatMap((one) => {
      const life = lives.get(one)
      return life ? [{ life, run: one.kind === 'run', away: !!one.place }] : []
    })
    const copies = overAll.map((part) => part.cloneNode() as HTMLElement)
    paintTrack(row, all, scale, agent ? stateOf(agent) : 'done', copies)
    const life = agent && lives.get(agent)
    const said = agent && ['asking', 'failed'].includes(stateOf(agent)) ? saidBy(agent) : ''
    const lived = agent && life ? sayLife(agent, life, Date.now()) : ''
    const words = [lived, agent?.place ? rawWord(agent) : ''].filter(Boolean).join(' · ')
    const key = `${said}\n${words}`
    if (row.when.dataset.key === key) return
    row.when.dataset.key = key
    row.when.replaceChildren(
      ...(said ? [make('span', 'flab-said', said), ' '] : []),
      make('span', '', words),
    )
  }

  /** The one axis of all lanes, from all agents, also those that are folded away. */
  function measure() {
    const now = Date.now()
    lives = new Map(data.map((agent) => [agent, lifeOf(agent, now)]))
    const all = data.map((agent) => ({ agent, life: lives.get(agent) as Life }))
    scale = look === 'time' ? scaleOf(all, now) : undefined
  }

  /** The words of the axis, with where it is cut and when something asked you. */
  function paintAxis() {
    axis.hidden = legend.hidden = key.hidden = !scale
    const track = tree.querySelector<HTMLElement>('.flab-track')
    if (!scale || !track) return
    const box = body.getBoundingClientRect()
    const at = track.getBoundingClientRect()
    drawn = at.width
    if (!drawn) return
    axis.style.marginLeft = `${at.left - box.left}px`
    axis.style.width = `${drawn}px`
    const now = Date.now()
    const word = (name: string, x: number, words: string) => {
      const element = make('span', name, words)
      element.style.left = `${x}px`
      return element
    }
    const cuts = scale.cuts.map((cut) => ({
      x: (scale as Scale).px(cut.from, drawn) + cutWidth / 2,
      words: sayCut(cut),
    }))
    const open = data.some((agent) => live.has(stateOf(agent)))
    const end = word('flab-now', drawn, open ? 'now' : sayTime(scale.to, now))
    const ticks = ticksOf(scale, drawn, now).filter(
      ({ x, after }) => x < drawn - 44 && (after || cuts.every((cut) => Math.abs(cut.x - x) > 38)),
    )
    const words = ticks.map(({ x, words, after }) =>
      word(after ? 'flab-tick flab-after-cut' : 'flab-tick', x, words),
    )
    // A short line has no round time on it, and then its start says when it is.
    if (words.length === 0)
      words.push(word('flab-tick flab-after-cut', 0, sayTime(scale.from, now)))
    words.push(...cuts.map((cut) => word('flab-cut-words', cut.x, cut.words)), end)
    // Every time that something asked you, in one place.
    for (const life of lives.values()) {
      for (const span of life.spans) {
        if (span.state !== 'asking') continue
        const x = scale.px(span.from, drawn)
        const element = word('flab-asked-once', x, '')
        element.style.width = `${Math.max(3, scale.px(span.to, drawn) - x)}px`
        words.push(element)
      }
    }
    axis.replaceChildren(...words)
  }

  /** What lies over every lane: the cuts, and the times of the chosen one. */
  function across() {
    const parts: HTMLElement[] = []
    if (!scale) return parts
    const part = (name: string, from: number, to?: number) => {
      const element = make('span', name)
      element.style.left = (scale as Scale).at(from)
      if (to !== undefined) {
        element.style.width = `calc(${(scale as Scale).at(to)} - ${(scale as Scale).at(from)})`
      }
      parts.push(element)
    }
    const agent = data.find((one) => keyOf(one) === selected)
    // What went on while the chosen one waited for you.
    for (const span of (agent && lives.get(agent))?.spans ?? []) {
      if (span.state === 'asking') part('flab-held', span.from, span.to)
    }
    for (const cut of scale.cuts) part('flab-cut', cut.from, cut.to)
    return parts
  }

  const resized = new ResizeObserver(() => {
    const width = tree.querySelector('.flab-track')?.getBoundingClientRect().width
    if (width !== drawn) paintAxis()
  })
  resized.observe(body)

  /** What is drawn on the lanes, in words. */
  function paintLegend() {
    const drawn = (which: string) => tree.querySelector(`.flab-track > ${which}`) !== null
    // A run's bar is an outline, and one of folded lines is faint.
    const plain = '.flab-working[data-run=false][data-away=false][data-shared=false]'
    const bars: [kind: string, open: boolean, words: string, there: string][] = [
      ['working', true, 'Works now', 'Still going'],
      ['working', false, 'Worked', 'From start to end'],
    ]
    const keys = bars.flatMap(([kind, open, words, there]) => {
      const these = `${plain}[data-open=${open}]`
      if (!drawn(these)) return []
      // The same bar mustn't claim more where only the start and the end are known.
      return [{ kind, open, words: drawn(`${these}[data-there=true]`) ? there : words }]
    })
    for (const [kind, words] of [
      ['waiting', 'Waited for agents'],
      ['asking', 'Asked you'],
    ] as const) {
      if (drawn(`.flab-${kind}`)) keys.push({ kind, open: false, words })
    }
    const shapes = new Set(data.map(shapeOf))
    const names = { round: 'Agent', diamond: 'Run', cloud: 'Elsewhere' }
    const marks = (['round', 'diamond', 'cloud'] as const)
      .filter((shape) => shapes.size > 1 && shapes.has(shape))
      .map((shape) => {
        const item = make('span', 'flab-key')
        const sign = mark('waiting', shape)
        // Only the shape, without what says a state.
        sign.lastElementChild?.remove()
        item.append(sign, names[shape])
        return item
      })
    if (drawn('.flab-working[data-away=true]')) {
      const item = make('span', 'flab-key')
      const bar = make('span', 'flab-bar flab-working')
      bar.dataset.away = 'true'
      item.append(bar, 'As told from elsewhere')
      marks.push(item)
    }
    legend.replaceChildren(
      ...marks,
      ...keys.map(({ kind, open, words }) => {
        const item = make('span', 'flab-key')
        const bar = make('span', `flab-bar flab-${kind}`)
        bar.dataset.open = String(open)
        item.append(bar, words)
        return item
      }),
    )
  }

  function turn(next: 'tree' | 'time') {
    if (next === look) return
    look = next
    paint()
    // The lines are taller over time, and the selected one stays in sight.
    tree.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' })
    now.onLook?.(next)
  }

  /** Lights the way from the selected agent up to the one at the top. */
  function paintChain() {
    for (const old of tree.querySelectorAll('.flab-chain')) old.remove()
    let line = lines.find(({ node }) => node && keyOf(node.agent) === selected)
    for (; line?.parent; line = line.parent) {
      const { parent, depth } = line
      const add = (at: Line, column: number, kind: string) => {
        const guide = make('span', `flab-guide flab-chain flab-${kind}`)
        guide.style.setProperty('--column', String(column))
        rows.get(at.key)?.guides.append(guide)
      }
      add(parent, parent.depth, 'stub')
      for (const between of lines.slice(lines.indexOf(parent) + 1, lines.indexOf(line))) {
        add(between, depth - 1, 'through')
      }
      add(line, depth - 1, 'elbow')
    }
  }

  function paintCounts() {
    const found = countAgents(data)
    header.hidden = found.agents === 0 && found.runs === 0 && found.asking === 0
    setText(total, howMany(found))
    for (const { name, button } of lookButtons) {
      setAttribute(button, 'aria-pressed', String(name === look))
    }
    const all: Element[] = [total]
    for (const one of counted) {
      const {
        count,
        states: [state],
      } = one
      const n = found[count]
      if (n === 0 || state === undefined) continue
      let button = countButtons.get(count)
      if (!button) {
        button = make('button', 'flab-count')
        button.type = 'button'
        button.dataset.state = state
        const chip = make('span', 'flab-chip')
        chip.append(mark(state), make('span'))
        button.append(chip)
        button.onclick = () => next(count)
        countButtons.set(count, button)
      }
      setText(button.firstElementChild?.lastElementChild as Element, countedWords(one, found))
      all.push(button)
    }
    setChildren(counts, all)
  }

  function paint() {
    setAttribute(tree, 'aria-label', now.label ?? 'Agents')
    body.dataset.look = look
    body.dataset.away = String(data.some(({ place }) => place))
    measure()
    overAll = across()
    lines = linesOf(data, { chosen, keep: [selected, current] })
    setChildren(tree, lines.map(paintRow))
    paintChain()
    const known = new Set(lines.map(({ key }) => key))
    for (const key of rows.keys()) if (!known.has(key)) rows.delete(key)
    tabTo(current ?? selected)
    paintCounts()
    paintAxis()
    paintLegend()
    const passing = data.some((agent) => live.has(stateOf(agent)))
    if (passing && !timer) timer = setInterval(tick, 5_000)
    else if (!passing) stop()
  }

  function tick() {
    // What goes on gets longer, and the axis with it.
    if (look === 'time') return paint()
    for (const line of lines) {
      const row = rows.get(line.key)
      const agent = line.node?.agent
      if (!row || !agent) continue
      paintTime(row, agent)
      if (agent.seen) paintWhere(row, line, agent)
    }
  }

  function stop() {
    clearInterval(timer)
    timer = undefined
  }

  /** One line can be reached with Tab, and the arrows go on from there. */
  function tabTo(key: string | null | undefined) {
    const there = lines.some((line) => line.key === key) ? key : lines[0]?.key
    for (const [name, row] of rows) {
      row.element.tabIndex = name === there ? 0 : -1
      if (row.stop) row.stop.tabIndex = row.element.tabIndex
    }
  }

  function go(line: Line | undefined) {
    if (!line) return
    current = line.key
    tabTo(current)
    rows.get(line.key)?.element.focus()
  }

  function fold(line: Line, open: boolean) {
    chosen.set(line.key, open)
    paint()
  }

  function choose(line: Line) {
    const agent = line.node?.agent
    if (!agent || agent.kind === 'group') return fold(line, !line.open)
    if (!now.onSelect) return
    current = line.key
    selected = keyOf(agent)
    paint()
    now.onSelect(agent)
  }

  /** To the next agent that a count is about, also if it is folded away. */
  function next(count: (typeof counted)[number]['count']) {
    const found = counted.find((one) => one.count === count)
    const { nodes } = treeOf(data)
    // The same agents as the number is about, in the order of the tree.
    const counts = new Set(countedAgents(data).found)
    const all = [...nodes.values()].filter(
      ({ agent }) => counts.has(agent) && found?.states.includes(agent.state),
    )
    const at = all.findIndex(({ agent }) => keyOf(agent) === current)
    const node = all[(at + 1) % all.length]
    if (!node) return
    for (let above = node.parent; above; above = above.parent) chosen.set(keyOf(above.agent), true)
    current = keyOf(node.agent)
    paint()
    const line = lines.find(({ key }) => key === current)
    if (!line) return
    go(line)
    // A press on one elsewhere leaves the map, so a count only shows where it is.
    if (!line.node?.agent.place) choose(line)
  }

  const lineAt = (target: EventTarget | null) => {
    const key = (target as Element | null)?.closest<HTMLElement>('.flab-agent')?.dataset.key
    return lines.find((line) => line.key === key)
  }

  tree.addEventListener('click', (event) => {
    const line = lineAt(event.target)
    if (!line) return
    // Its own button, which chooses nothing.
    if ((event.target as Element).closest('.flab-stop-agent')) {
      if (line.node) now.onStop?.(line.node.agent)
      return
    }
    go(line)
    if ((event.target as Element).closest('.flab-fold')) fold(line, !line.open)
    else choose(line)
  })

  tree.addEventListener('focusin', (event) => {
    const line = lineAt(event.target)
    if (!line) return
    current = line.key
    tabTo(current)
  })

  tree.addEventListener('keydown', (event) => {
    if (event.ctrlKey || event.altKey || event.metaKey) return
    // Enter and the space bar press it.
    if ((event.target as Element).closest('.flab-stop-agent')) return
    const line = lineAt(event.target)
    if (!line) return
    const at = lines.indexOf(line)
    const keys: Record<string, () => void> = {
      ArrowDown: () => go(lines[at + 1]),
      ArrowUp: () => go(lines[at - 1]),
      Home: () => go(lines[0]),
      End: () => go(lines.at(-1)),
      ArrowRight: () => {
        if (line.open === false) fold(line, true)
        else if (line.open) go(lines[at + 1])
      },
      ArrowLeft: () => {
        if (line.open) fold(line, false)
        else go(line.parent)
      },
      Enter: () => choose(line),
      ' ': () => choose(line),
    }
    const act = keys[event.key]
    if (!act) return
    event.preventDefault()
    act()
  })

  return createBlock<readonly AgentRow[], AgentsOptions>(place, 'agents', style, options, {
    body,
    scrollers: [tree],
    isEmpty: (data) => !data?.length,
    changed(changes) {
      if (changes.look) look = changes.look
      if (!('selected' in changes)) return
      selected = changes.selected ?? null
      current = selected ?? current
    },
    draw(next, options) {
      data = next
      now = options
      paint()
    },
    remove() {
      stop()
      resized.disconnect()
    },
  })
}

const style = `
.flab-agents { --step: 28px; --pad: 18px; --edge: 8px; --mid: 20px; }
.flab-agents .flab-header { display: flex; flex: none; align-items: start; }
.flab-agents .flab-counts { flex: 1; min-width: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 0 6px; padding: 0 var(--edge) 2px; font-size: var(--flab-type-size-small); }
.flab-agents .flab-total { margin-right: 4px; color: var(--flab-text-quiet); }
/* A finger gets 44 px, and the chip that it sees is smaller. */
.flab-agents .flab-count { display: inline-flex; align-items: center; min-height: 44px; font-weight: 600; }
.flab-agents .flab-chip { display: inline-flex; align-items: center; gap: 5px; min-height: 28px; padding: 0 10px 0 7px; border-radius: var(--flab-shape-button); background: var(--flab-quiet); }
.flab-agents .flab-count[data-state=asking] .flab-chip { background: var(--flab-attention-fill); color: var(--flab-attention-text); }
.flab-agents .flab-count[data-state=failed] .flab-chip { background: var(--flab-bad-fill); color: var(--flab-bad-text); }
.flab-agents .flab-count:hover .flab-chip { box-shadow: inset 0 0 0 1px var(--flab-text-quiet); }
.flab-agents .flab-count:focus-visible { outline: none; }
.flab-agents .flab-count:focus-visible .flab-chip { outline: 2px solid var(--flab-selected-text); outline-offset: 2px; }
.flab-agents .flab-count .flab-mark { width: 14px; height: 14px; }
@media (pointer: coarse) {
  .flab-agents .flab-counts { column-gap: 4px; }
  .flab-agents .flab-chip { gap: 4px; min-height: 34px; padding: 0 8px 0 6px; }
  .flab-agents .flab-total { margin-right: 0; }
}

.flab-agents .flab-agent {
  position: relative; display: flex; align-items: start; gap: 9px; min-height: 40px;
  padding: 9px var(--edge) 9px calc(var(--pad) + var(--depth) * var(--step));
  border-radius: var(--flab-shape-item); line-height: 22px; cursor: default;
}
.flab-agents [aria-selected] { cursor: pointer; }
.flab-agents .flab-agent:hover { background: color-mix(in srgb, var(--flab-quiet) 60%, transparent); }
.flab-agents .flab-agent[data-state=asking] { background: var(--flab-attention-fill); }
.flab-agents .flab-agent[aria-selected=true] { background: var(--flab-selected-fill); box-shadow: inset 0 0 0 1.5px var(--flab-selected-text); }
.flab-agents .flab-agent[data-state=asking][aria-selected=true] { background: var(--flab-attention-fill); }

/* The lines: from below the mark of an agent to the mark of each one that it started. */
.flab-agents .flab-guides { position: absolute; inset: 0; pointer-events: none; }
.flab-agents .flab-guide { position: absolute; left: calc(var(--pad) + 9px + var(--column) * var(--step)); border: 0 solid color-mix(in srgb, var(--flab-text-quiet) 55%, transparent); }
.flab-agents .flab-through, .flab-agents .flab-after { top: 0; bottom: 0; border-left-width: 1.5px; }
.flab-agents .flab-after { top: calc(var(--mid) - 7px); }
.flab-agents .flab-elbow { top: 0; height: var(--mid); width: calc(var(--step) - 12px); border-width: 0 0 1.5px 1.5px; border-bottom-left-radius: 8px; }
.flab-agents .flab-stub { top: calc(var(--mid) + 12px); bottom: 0; border-left-width: 1.5px; }
.flab-agents .flab-guide.flab-chain { border-color: var(--flab-selected-text); }
.flab-agents .flab-chain.flab-elbow, .flab-agents .flab-chain.flab-through, .flab-agents .flab-chain.flab-stub { border-left-width: 2px; }
.flab-agents .flab-chain.flab-elbow { border-bottom-width: 2px; }

.flab-agents .flab-agent > .flab-mark { flex: none; width: 20px; height: 20px; margin-top: 1px; }
.flab-agents .flab-words { display: flex; flex: 1; flex-direction: column; min-width: 0; }
.flab-agents .flab-head { display: flex; align-items: center; gap: 4px; min-width: 0; }
.flab-agents .flab-name { min-width: 0; overflow: hidden; font-weight: 500; text-overflow: ellipsis; unicode-bidi: isolate; white-space: nowrap; }
.flab-agents [data-top=true] > .flab-words .flab-name { font-weight: 700; }
.flab-agents :is([data-state=asking], [data-state=failed], [data-state=working]) .flab-name { font-weight: 600; }
.flab-agents :is([data-state=done], [data-state=stopped], [data-state=queued]):not([data-top=true]) > .flab-words .flab-name { color: var(--flab-text-quiet); font-weight: 400; }
.flab-agents .flab-second { overflow: hidden; color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); line-height: 19px; text-overflow: ellipsis; unicode-bidi: isolate; white-space: nowrap; }
.flab-agents [data-state=asking] .flab-second { color: var(--flab-attention-text); white-space: normal; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; }
.flab-agents [data-state=failed] .flab-second { color: var(--flab-bad-text); white-space: normal; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; }
.flab-agents :is(.flab-second, .flab-where, .flab-inside):empty { display: none; }
.flab-agents [data-kind=group] .flab-second { white-space: normal; }
.flab-agents .flab-where { color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); line-height: 19px; unicode-bidi: isolate; }
/* What was last heard isn't what is now. */
.flab-agents [data-stale=true]:not([data-state=asking]) > .flab-mark { opacity: 0.45; }
/* A question stays one, however old the news are. */
.flab-agents .flab-agent[data-stale=true]:not([data-state=asking]) .flab-state { color: var(--flab-text-quiet); font-weight: 400; }

/* Left of the mark, at the same place on every level, beside the lines and not on them. */
.flab-agents .flab-fold {
  position: absolute; top: calc(var(--mid) - 11px); left: calc(var(--pad) + var(--depth) * var(--step) - 12px);
  display: grid; place-content: center; width: 12px; height: 22px; border-radius: 4px;
  color: var(--flab-text-quiet); cursor: pointer;
}
.flab-agents [aria-expanded] > .flab-guides > .flab-elbow { width: calc(var(--step) - 23px); }
.flab-agents .flab-fold::before { width: 6px; height: 6px; border: solid currentcolor; border-width: 0 1.5px 1.5px 0; content: ''; transform: translateY(-2px) rotate(45deg); }
.flab-agents [aria-expanded=false] > .flab-fold::before { transform: translateX(-1px) rotate(-45deg); }
.flab-agents .flab-fold::after { position: absolute; inset: -4px -1px -4px -5px; content: ''; }
.flab-agents .flab-fold:hover { background: var(--flab-quiet); color: var(--flab-text); }
/* A finger hits 44 px, which end where the mark ends. */
@media (pointer: coarse) {
  .flab-agents { --pad: 24px; --mid: 22px; }
  .flab-agents .flab-agent { min-height: 44px; padding-block: 11px; }
  .flab-agents .flab-fold::after { inset: -11px -20px -11px -12px; }
  .flab-agents .flab-name { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; white-space: normal; }
}
.flab-agents .flab-elsewhere { position: absolute; }

.flab-agents .flab-inside { display: flex; flex-wrap: wrap; align-items: center; column-gap: 5px; color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); line-height: 19px; }
.flab-agents .flab-part { display: inline-flex; align-items: center; gap: 3px; }
.flab-agents .flab-part .flab-mark { width: 13px; height: 13px; }
.flab-agents .flab-part[data-state=asking] { color: var(--flab-attention-text); font-weight: 600; }
.flab-agents .flab-part[data-state=failed] { color: var(--flab-bad-text); font-weight: 600; }

.flab-agents .flab-stop-agent { flex: none; position: relative; align-self: start; margin-block: -3px; min-height: 28px; padding: 0 10px; border: 1px solid color-mix(in srgb, var(--flab-text-quiet) 55%, transparent); border-radius: var(--flab-shape-button); background: var(--flab-panel); color: var(--flab-text); font-size: var(--flab-type-size-small); font-weight: 600; cursor: pointer; }
.flab-agents .flab-stop-agent::after { position: absolute; inset: -6px -4px; content: ''; }
.flab-agents .flab-stop-agent:hover { background: var(--flab-quiet); }
@media (pointer: coarse) { .flab-agents .flab-stop-agent::after { inset: -9px -8px; } }
/* Where there is little room, the name counts for more than how long it has been. */
@container (width < 420px) { .flab-agents .flab-agent:has(> .flab-stop-agent) .flab-time { display: none; } }
.flab-agents .flab-end { display: flex; flex: none; flex-direction: column; align-items: end; font-size: var(--flab-type-size-small); line-height: 22px; text-align: right; white-space: nowrap; }
.flab-agents .flab-state { color: var(--flab-text-quiet); }
.flab-agents :is([data-state=working], [data-state=starting]) .flab-state { color: var(--flab-selected-text); font-weight: 600; }
.flab-agents [data-state=asking] .flab-state { color: var(--flab-attention-text); font-weight: 700; }
.flab-agents [data-state=failed] .flab-state { color: var(--flab-bad-text); font-weight: 700; }
.flab-agents [data-state=unknown] .flab-state { color: var(--flab-attention-text); }
.flab-agents .flab-time { color: var(--flab-text-quiet); font-variant-numeric: tabular-nums; }
.flab-agents [data-low=false] .flab-time { line-height: 19px; }
.flab-agents [data-low=true] .flab-end { flex-direction: row-reverse; gap: 8px; }
.flab-agents [data-state=asking] .flab-time { color: var(--flab-attention-text); }

/* A run and its stages. */
.flab-agents .flab-kind { flex: none; color: var(--flab-text-quiet); font-size: 11px; font-weight: 600; line-height: 16px; letter-spacing: 0.04em; text-transform: uppercase; }
.flab-agents [data-kind=run] .flab-kind { padding: 0 5px; border: 1px solid color-mix(in srgb, var(--flab-text-quiet) 55%, transparent); border-radius: 4px; }
.flab-agents .flab-kind:empty, .flab-agents [data-shared=true] .flab-kind { display: none; }

/* On a narrow one, the choice of the look stands next to how many there are, above the counts. */
@container (width < 500px) {
  .flab-agents .flab-header { position: relative; }
  .flab-agents .flab-looks { position: absolute; top: 0; right: 0; }
  .flab-agents .flab-total { display: flex; flex-basis: 100%; align-items: center; min-height: 44px; padding-right: 132px; line-height: 1.3; }
}

/* Where one is, if that isn't here. */
.flab-agents .flab-place { flex: 0 1 auto; max-width: 9em; min-width: 0; overflow: hidden; padding: 0 6px; border-radius: var(--flab-shape-label); background: var(--flab-quiet); color: var(--flab-text-quiet); font-size: 11px; font-weight: 600; line-height: 16px; text-overflow: ellipsis; unicode-bidi: isolate; white-space: nowrap; }
.flab-agents .flab-place:empty, .flab-agents .flab-heard:empty, .flab-agents [data-look=tree] .flab-heard { display: none; }
.flab-agents [data-look=time] .flab-place { display: none; }
.flab-agents [data-look=time][data-away=true] { --end: 88px; }
.flab-agents [data-look=time] .flab-heard { display: block; color: var(--flab-text-quiet); font-size: 11px; font-weight: 400; line-height: 13px; }

/* Tree or Time. */
.flab-agents .flab-looks { display: inline-flex; flex: none; padding-right: var(--edge); }
.flab-agents .flab-look { display: inline-flex; align-items: center; min-height: 44px; }
.flab-agents .flab-look .flab-chip { gap: 0; min-height: 30px; padding: 0 12px; background: var(--flab-quiet); border-radius: 0; color: var(--flab-text-quiet); font-weight: 600; }
.flab-agents .flab-look:first-child .flab-chip { border-radius: var(--flab-shape-button) 0 0 var(--flab-shape-button); }
.flab-agents .flab-look:last-child .flab-chip { border-radius: 0 var(--flab-shape-button) var(--flab-shape-button) 0; }
.flab-agents .flab-look[aria-pressed=true] .flab-chip { background: var(--flab-selected-fill); box-shadow: inset 0 0 0 1.5px var(--flab-selected-text); color: var(--flab-selected-text); }
.flab-agents .flab-look:focus-visible { outline: none; }
.flab-agents .flab-look:focus-visible .flab-chip { outline: 2px solid var(--flab-selected-text); outline-offset: 2px; }

.flab-agents [data-look=tree] :is(.flab-track, .flab-when, .flab-axis, .flab-legend) { display: none; }

/* Time: the same lines, with a lane in place of the words about now. */
.flab-agents [data-look=time] { --step: 22px; --pad: 16px; --names: 42cqi; --end: 74px; }
.flab-agents [data-look=time] .flab-agent { flex-wrap: wrap; gap: 0 7px; min-height: 34px; padding-block: 6px; }
.flab-agents [data-look=time] .flab-words { flex: 0 0 calc(var(--names) - var(--pad) - var(--depth) * var(--step) - 27px); }
.flab-agents [data-look=time] :is(.flab-second, .flab-where) { display: none; }
.flab-agents [data-look=tree] .flab-agent:not([aria-selected=true], :focus) .flab-raw { display: none; }
.flab-agents [data-look=time] .flab-track { position: relative; flex: 1; height: 22px; min-width: 0; margin-inline: 6px 4px; }
.flab-agents [data-look=time] .flab-end { flex: 0 0 var(--end); flex-direction: column; gap: 0; line-height: 22px; overflow: hidden; }
/* The lane shows it to the eye, and it's still said. */
.flab-agents [data-look=time] .flab-agent:not([data-state=asking], [data-state=failed]) .flab-state { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
.flab-agents [data-look=time] :is([data-state=asking], [data-state=failed]) .flab-state { font-size: 12px; }
.flab-agents [data-look=time] :is([data-state=asking], [data-state=failed]) .flab-time { display: none; }
.flab-agents [data-look=time] .flab-elbow { width: calc(var(--step) - 10px); }
.flab-agents [data-look=time] [aria-expanded] > .flab-guides > .flab-elbow { width: 0; }
.flab-agents [data-look=time] .flab-stub { top: calc(var(--mid) + 10px); }
.flab-agents [data-look=time] { --mid: 17px; }

/* In words, for who can't see the lane, and below it for the one that is chosen. */
.flab-agents .flab-when { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
.flab-agents [data-look=time] [aria-selected=true] > .flab-when {
  position: static; flex-basis: 100%; width: auto; height: auto; overflow: visible; clip-path: none; white-space: normal;
  padding: 2px 0 1px 27px; color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); line-height: 19px;
}
.flab-agents [data-look=time] [aria-selected=true] .flab-said { display: block; color: var(--flab-attention-text); unicode-bidi: isolate; }
.flab-agents [data-look=time] [aria-selected=true][data-state=failed] .flab-said { color: var(--flab-bad-text); }

/* The bars. A shape or a pattern for each, so that the colour is never needed. */
.flab-agents .flab-bar { position: absolute; top: 5px; height: 12px; min-width: 3px; }
.flab-agents .flab-life { top: 10.5px; height: 1.5px; min-width: 0; background: color-mix(in srgb, var(--flab-text-quiet) 45%, transparent); }
.flab-agents .flab-working { border-radius: 3px; background: color-mix(in srgb, var(--flab-text-quiet) 58%, var(--flab-panel)); }
.flab-agents .flab-working[data-open=true] { border-radius: 3px 0 0 3px; background: var(--flab-selected-text); }
.flab-agents .flab-working[data-shared=true] { background: color-mix(in srgb, var(--flab-text-quiet) 28%, transparent); }
.flab-agents .flab-working[data-run=true] { border: 1.5px solid color-mix(in srgb, var(--flab-text-quiet) 70%, transparent); background: none; }
.flab-agents .flab-working[data-run=true][data-open=true] { border-color: var(--flab-selected-text); border-right: 0; }
.flab-agents .flab-life[data-run=true] { top: 5px; height: 12px; border: solid color-mix(in srgb, var(--flab-text-quiet) 60%, transparent); border-width: 1.5px 1.5px; border-radius: 3px; background: none; }
/* Waiting for others: a thin broken line. */
.flab-agents .flab-waiting { top: 9px; height: 4px; background: repeating-linear-gradient(90deg, color-mix(in srgb, var(--flab-text-quiet) 75%, transparent) 0 3px, transparent 3px 7px); }
/* Waiting for you: striped, and it says so. */
.flab-agents .flab-asking {
  top: 3px; height: 16px; min-width: 14px; border: 1.5px solid var(--flab-attention-text); border-radius: 3px;
  background: repeating-linear-gradient(135deg, color-mix(in srgb, var(--flab-attention-text) 40%, var(--flab-attention-fill)) 0 3px, var(--flab-attention-fill) 3px 7px);
}
.flab-agents .flab-asking::after { position: absolute; top: -1px; left: 2px; width: 10px; border-radius: 3px; background: var(--flab-attention-fill); color: var(--flab-attention-text); font-size: 11px; font-weight: 800; line-height: 14px; text-align: center; content: '!'; }
.flab-agents .flab-asking[data-open=true] { border-right: 0; border-radius: 3px 0 0 3px; }
.flab-agents .flab-start { top: 3px; height: 16px; width: 2px; min-width: 0; border-radius: 1px; background: var(--flab-text-quiet); }
.flab-agents .flab-bar.flab-stop { top: 5px; min-width: 0; width: 12px; height: 12px; margin-left: 2px; font-size: 13px; font-weight: 800; line-height: 12px; }
.flab-agents .flab-bar.flab-stop[data-state=failed] { color: var(--flab-bad-text); }
.flab-agents .flab-bar.flab-stop[data-state=failed]::after { content: '✕'; }
.flab-agents .flab-bar.flab-stop[data-state=stopped] { top: 7px; width: 8px; height: 8px; background: var(--flab-text-quiet); }
.flab-agents .flab-bar.flab-stop[data-state=unknown] { color: var(--flab-attention-text); }
.flab-agents .flab-bar.flab-stop[data-state=unknown]::after { content: '?'; }
/* What another side says is a report: a broken edge around it. */
.flab-agents .flab-working[data-away=true] { border: 1.5px dashed var(--flab-text-quiet); background: color-mix(in srgb, var(--flab-text-quiet) 24%, transparent); }
.flab-agents .flab-working[data-away=true][data-open=true] { border-color: var(--flab-selected-text); background: color-mix(in srgb, var(--flab-selected-text) 28%, transparent); }
.flab-agents .flab-unheard { top: 10px; height: 2px; min-width: 0; background: repeating-linear-gradient(90deg, var(--flab-text-quiet) 0 1px, transparent 1px 4px); }
.flab-agents .flab-untimed { color: var(--flab-text-quiet); font-size: 12px; }

.flab-agents .flab-axis { position: relative; flex: none; height: 26px; border-bottom: 1px solid var(--flab-line); color: var(--flab-text-quiet); font-size: 11.5px; font-variant-numeric: tabular-nums; line-height: 20px; white-space: nowrap; }
.flab-agents .flab-axis span { position: absolute; top: 0; translate: -50%; }
.flab-agents .flab-axis .flab-tick::after { position: absolute; top: 21px; left: 50%; height: 4px; border-left: 1px solid var(--flab-text-quiet); content: ''; }
.flab-agents .flab-axis .flab-now { translate: -100%; font-weight: 700; color: var(--flab-text); }
.flab-agents .flab-axis .flab-cut-words { font-weight: 700; }
/* When it goes on, right after the cut. */
.flab-agents .flab-axis .flab-after-cut { translate: none; }
.flab-agents .flab-axis .flab-after-cut::after { left: 0; }
.flab-agents .flab-axis .flab-asked-once { top: auto; bottom: 0; height: 3px; translate: none; background: var(--flab-attention-text); }
/* Over every lane, from one line to the next. */
.flab-agents .flab-held, .flab-agents .flab-cut { position: absolute; top: -6px; bottom: -6px; pointer-events: none; }
.flab-agents .flab-held { background: color-mix(in srgb, var(--flab-attention-text) 10%, transparent); }
/* The axis is cut here, and so is what goes on through it. */
.flab-agents .flab-cut { border-inline: 1px dashed color-mix(in srgb, var(--flab-text-quiet) 60%, transparent); background: color-mix(in srgb, var(--flab-panel) 84%, transparent); }

.flab-agents .flab-legend { display: flex; flex: none; flex-wrap: wrap; gap: 2px 16px; padding: 8px var(--edge) 2px; border-top: 1px solid var(--flab-line); color: var(--flab-text-quiet); font-size: 12px; }
.flab-agents .flab-key-toggle { display: none; }
.flab-agents .flab-key { display: inline-flex; align-items: center; gap: 6px; }
.flab-agents .flab-key .flab-bar { position: relative; top: 0; width: 22px; }
.flab-agents .flab-key .flab-waiting { height: 4px; }
.flab-agents .flab-key .flab-mark { width: 14px; height: 14px; }

/* A title keeps room for a dozen characters, and what stands next to it goes to a second line. */
@container (width < 500px) {
  .flab-agents .flab-head { flex-wrap: wrap; row-gap: 2px; }
  .flab-agents .flab-head > .flab-name { flex: 1 1 12ch; }
  .flab-agents .flab-head > :is(.flab-kind, .flab-place) { order: 1; }
}
@container (width < 500px) {
  .flab-agents [data-look=time] { --step: 12px; --pad: 14px; }
  .flab-agents [data-look=time] .flab-words { flex: 1; }
  .flab-agents [data-look=time] .flab-guides { display: none; }
  .flab-agents [data-look=time] .flab-end { order: 1; flex: none; flex-direction: row; }
  .flab-agents [data-look=time] .flab-track { order: 2; flex: 0 0 calc(100% + var(--depth) * var(--step)); margin: 2px 0 0 calc(-1 * var(--depth) * var(--step)); }
  .flab-agents [data-look=time] .flab-when { order: 3; }
  .flab-agents [data-look=time] [aria-selected=true] > .flab-when { padding-left: 0; }
  .flab-agents [data-look=time] .flab-cut { top: -2px; bottom: -2px; }
  .flab-agents [data-look=time] .flab-end:has(.flab-heard:not(:empty)) { flex-direction: column; align-items: end; }
  /* A third of a small panel, for what is mostly known after the first time. */
  .flab-agents [data-look=time] .flab-key-toggle:not([hidden]) { display: block; flex: none; align-self: start; min-height: 44px; margin: 0; padding: 0 var(--edge); border: 0; background: none; color: var(--flab-text-quiet); font: inherit; font-size: 12px; text-decoration: underline; cursor: pointer; }
  .flab-agents [data-look=time] .flab-key-toggle[aria-expanded=false] + .flab-legend { display: none; }
  /* Broken between two lines, the band would look like something else. The axis says it. */
  .flab-agents .flab-held { display: none; }
}

/* The shapes. */
.flab-mark { fill: currentcolor; color: var(--flab-text-quiet); overflow: visible; }
.flab-mark .ring { fill: none; stroke: currentcolor; stroke-width: 1.6; }
.flab-mark .dots { stroke-dasharray: 0.1 4.3; stroke-linecap: round; stroke-width: 2; }
.flab-mark .dashes { stroke-dasharray: 4 3.3; }
.flab-mark .faint { opacity: 0.45; }
.flab-mark .stroke { fill: none; stroke: currentcolor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.flab-mark .on { fill: none; stroke: var(--flab-panel); stroke-width: 2.2; stroke-linecap: round; }
.flab-agents .flab-agent[data-shared=true] .flab-name { color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); font-weight: 400; }
.flab-mark[data-state=working], .flab-mark[data-state=starting] { color: var(--flab-selected-text); }
.flab-mark[data-state=working] .halo { fill: currentcolor; opacity: 0.18; transform-origin: center; }
.flab-mark[data-state=asking], .flab-mark[data-state=unknown] { color: var(--flab-attention-text); }
.flab-mark[data-state=failed] { color: var(--flab-bad-text); }

/* Movement says that something works, or that something just changed. */
@media (prefers-reduced-motion: no-preference) {
  .flab-agents .flab-agent > .flab-mark .halo { animation: flab-breathe 2.4s ease-in-out infinite; }
  .flab-agents .flab-changed > .flab-words { animation: flab-changed 1.6s ease-out; }
}
@keyframes flab-breathe { 0%, 100% { opacity: 0.08; transform: scale(0.7); } 50% { opacity: 0.3; transform: scale(1.12); } }
@keyframes flab-changed { from { background: var(--flab-selected-fill); box-shadow: 0 0 0 4px var(--flab-selected-fill); } to { background: transparent; box-shadow: 0 0 0 4px transparent; } }
`
