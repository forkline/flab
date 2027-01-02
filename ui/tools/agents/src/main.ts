import '@forkline/flab-tool/base.css'
import './style.css'
import {
  type AgentRef,
  type AgentRow,
  agents,
  type ConnectionAgents,
  connect,
  format,
  keyOf,
  lineage,
  mapRows,
  type Ref,
  type Run,
  type RunRow,
  runRows,
  runsFrom,
  type View,
  visibly,
} from '@forkline/flab-tool'
import { read } from './reading.ts'
import { workingOnWork } from './work.ts'

const flab = await connect<{
  inputs: {
    conversation: 'flab/conversation'
    run: 'flab/run'
    connection: 'flab/connection'
    thing: 'flab/ticket'
    work: 'flab/work'
  }
}>()

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, text = '', id = '') =>
  Object.assign(document.createElement(tag), { textContent: text, id })

/** As `keyOf` names them. */
const nameOf = (parent: RunRow['parent']) =>
  typeof parent === 'string' ? parent : parent ? `${parent.connection}/${parent.id}` : undefined

const note = make('p', '', 'note')
note.setAttribute('role', 'status')
/** What a connection is followed instead of: only there if there is one that gives agents. */
const which = make('div', '', 'which')
which.setAttribute('role', 'group')
which.setAttribute('aria-label', 'Whose agents')
which.hidden = true
/** As of when a connection's agents are, and what else it has to say. */
const asOf = make('p', '', 'as-of')
asOf.setAttribute('role', 'status')
const place = make('div', '', 'map')
const reading = make('section', '', 'reading')
reading.hidden = true
const head = make('header')
const title = make('h2', '', 'reading-title')
const close = make('button', 'Close')
close.type = 'button'
const about = make('p', '', 'about')
const what = make('div', '', 'what')
what.tabIndex = 0
what.setAttribute('role', 'group')
what.setAttribute('aria-label', 'Its words and tool calls')
reading.setAttribute('aria-labelledby', title.id)
head.append(title, close)
reading.append(head, about, what)
document.body.append(which, asOf, note, place, reading)

type Source =
  | { kind: 'conversation'; ref: Ref<'flab/conversation'>; view: View }
  | { kind: 'run'; ref: Ref<'flab/run'>; view: View }
  | { kind: 'connection'; ref: Ref<'flab/connection'>; view: View }
  | { kind: 'thing'; ref: Ref<'flab/ticket'>; view: View }
  | { kind: 'work'; ref: Ref<'flab/work'>; view: View }

/** What each input points at, and which of them moved last. */
const sources: Record<Source['kind'], Source | null> = {
  conversation: null,
  run: null,
  connection: null,
  thing: null,
  work: null,
}
let latest: Source['kind'] = 'conversation'
/** What the person chose here, which goes on until an input moves. */
let followed: Source | undefined
const current = () =>
  followed ??
  sources[latest] ??
  sources.conversation ??
  sources.run ??
  sources.connection ??
  sources.thing ??
  sources.work
/** The connections that give agents. */
let connections: ConnectionAgents[] = []
/** The conversation whose map had the one that was opened, with what its conversation is now. */
let home: { ref: Ref<'flab/conversation'>; view: View; opened: string } | undefined
/** The last conversation here that the panel showed, to go back to. */
let lastHere: Ref<'flab/conversation'> | undefined

/** What is on the map. */
let shown = ''
let all: RunRow[] = []
/** The run of each row that belongs to one, by `keyOf`. */
let runOf = new Map<string, Run>()
/** Runs that have finished don't change, and aren't read again. */
const finished = new Map<string, Run>()
let selected: string | null = null
let following: AbortController | undefined

const noAgents = 'No agents here yet. Those of this conversation or run show up here.'
const nothingWorks = 'Nothing works on this ticket.'
const nothingOnIt = 'Nothing works on this work item, or on one below it.'
const nothingThere = 'Nothing is open there, and nothing ended lately.'
const map = agents(place, {
  label: 'Agents',
  empty: noAgents,
  onSelect(row) {
    // What is elsewhere has no words here: its conversation is where it is read and written to.
    if (row.place && row.ref && row.ref.connection !== 'local') open(row.ref)
    else select(keyOf(row))
  },
  // One alone, and only below the main agent of a conversation of this computer.
  canStop: (row) =>
    !row.place &&
    row.id !== 'main' &&
    row.can?.includes('stop') === true &&
    !runOf.has(keyOf(row)) &&
    conversationOf(row) !== undefined,
  onStop: (row) => void stop(row),
})

async function stop(agent: RunRow) {
  const conversation = conversationOf(agent)
  if (!conversation) return
  const answer = await flab.request('flab/conversation.stop_agent', conversation, {
    agent: agent.id,
  })
  if (answer.result === 'refused' || answer.result === 'unknown')
    note.textContent = answer.reason ?? 'It didn’t work.'
}

function open({ connection, id }: AgentRef) {
  const source = current()
  select(null)
  if (source?.kind === 'conversation') home = { ...source, opened: `${connection} ${id}` }
  void flab.show({ connection, kind: 'flab/conversation', id })
}

/** "This conversation" and each connection, to follow one or the other. */
function paintWhich() {
  const source = current()
  const here = home?.ref ?? lastHere
  /** A work item that the panel was opened for is one more thing to go back to. */
  const work = sources.work
  const isOfWork = source?.kind === 'work'
  const choices = [
    ...(work ? [{ key: 'work', words: 'This work item', isOn: isOfWork }] : []),
    ...(here && here.connection === 'local'
      ? [{ key: 'here', words: 'This conversation', isOn: source?.kind === 'conversation' }]
      : source?.kind === 'run'
        ? [{ key: 'here', words: 'This run', isOn: true }]
        : []),
    ...connections.map(({ ref, title }) => ({
      key: `on ${ref.id}`,
      words: visibly(title),
      isOn: source?.kind === 'connection' && source.ref.id === ref.id,
    })),
  ]
  // One alone is no choice.
  which.hidden = connections.length === 0 || choices.length < 2
  const key = JSON.stringify(choices)
  if (which.dataset.key === key) return
  which.dataset.key = key
  const focused = (document.activeElement as HTMLElement | null)?.dataset.choice
  which.replaceChildren(
    ...choices.map(({ key, words, isOn }) => {
      const button = make('button', words)
      button.type = 'button'
      button.dataset.choice = key
      button.setAttribute('aria-pressed', String(isOn))
      button.onclick = () => choose(key)
      return button
    }),
  )
  if (focused) which.querySelector<HTMLElement>(`[data-choice="${CSS.escape(focused)}"]`)?.focus()
}

let list: View | undefined

function choose(key: string) {
  const to = connections.find(({ ref }) => `on ${ref.id}` === key)
  if (to && list) followed = { kind: 'connection', ref: to.ref, view: list }
  else if (key === 'work') followed = sources.work ?? undefined
  else if (home) {
    const view = sources.conversation?.view ?? home.view
    followed = { kind: 'conversation', ref: home.ref, view }
  } else if (lastHere && sources.conversation) {
    followed = { kind: 'conversation', ref: lastHere, view: sources.conversation.view }
  } else {
    followed = undefined
    latest = sources.conversation ? 'conversation' : 'run'
  }
  void load()
}

/** The time, and the day too if that isn't today. */
function clock(at: string) {
  const then = new Date(at)
  if (then.toDateString() !== new Date().toDateString()) return format(at, { format: 'time' })
  return then.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })
}

/** The person asked for the technical part, which stays open through the next look. */
let isExplained = false

/** Why what is shown of a connection isn't newer, in the words that are below a conversation there. */
function behind({ title, at, wait_until, problem }: ConnectionAgents, to = '') {
  if (wait_until) {
    const seen = at ? `You see the state of ${clock(at)}.` : 'Nothing could be read yet.'
    return `${visibly(title)} asked Flab to wait until ${clock(wait_until)}. ${seen}`
  }
  if (!problem) return ''
  return at
    ? `No connection${to} since ${clock(at)}. You see the last state.`
    : `No connection${to}. Nothing could be read yet.`
}

/** How current a connection's list is, and why it isn't newer. Nothing is guessed. */
function sayAsOf(found: ConnectionAgents) {
  const { title, at, asking, problem, todo, notes = [], more, wait_until } = found
  const name = visibly(title)
  const late = behind(found)
  const lines = [late || (at ? `${name}, as of ${clock(at)}` : asking ? `Asking ${name}…` : '')]
  if (more) lines.push(`${more} more aren’t here.`)
  lines.push(...notes.map((words) => visibly(words)))
  const why = problem && !wait_until ? visibly(`${problem} ${todo ?? ''}`) : ''
  say(lines.filter(Boolean), why, !!late)
}

/** On the map of a conversation, only what isn't current is said, and about which connection. */
function sayBehind(found: ConnectionAgents[]) {
  const lines = found.map((one) => behind(one, ` to ${visibly(one.title)}`)).filter(Boolean)
  say(lines, '', lines.length > 0)
}

function say(lines: string[], why: string, isBehind: boolean) {
  asOf.dataset.problem = String(isBehind)
  const key = JSON.stringify([lines, why])
  if (asOf.dataset.said === key) return
  asOf.dataset.said = key
  const parts: HTMLElement[] = lines.map((line) => make('span', line))
  if (why) {
    const details = make('button', 'Details')
    const technical = Object.assign(make('span', why), { className: 'technical' })
    const show = () => {
      details.setAttribute('aria-expanded', String(isExplained))
      technical.hidden = !isExplained
    }
    details.type = 'button'
    details.onclick = () => {
      isExplained = !isExplained
      show()
    }
    show()
    parts.splice(1, 0, details, technical)
  }
  asOf.replaceChildren(...parts)
}

/** Those that ask you first, then what goes on, then what ended. Each keeps what is below it. */
function byUrgency(rows: AgentRow[]) {
  const rank = ({ state }: AgentRow) =>
    state === 'asking' ? 0 : state === 'done' || state === 'stopped' || state === 'failed' ? 2 : 1
  return rows.toSorted((a, b) => rank(a) - rank(b))
}

// The pane takes room from the map, also while it fills, and must not cover the one that it's about.
new ResizeObserver(() =>
  place.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' }),
).observe(reading)

function select(key: string | null) {
  if (key === selected) return
  selected = key
  map.change({ selected })
  following?.abort()
  following = undefined
  what.replaceChildren()
  const agent = all.find((one) => keyOf(one) === key)
  reading.hidden = !agent
  if (!agent) return
  describe(agent)
  const source = current()
  const conversation = conversationOf(agent)
  if (source && conversation && !runOf.has(keyOf(agent))) {
    following = new AbortController()
    const { signal } = following
    const other = (id: string) => {
      const next = all.find(
        (one) =>
          one.id === id && !runOf.has(keyOf(one)) && conversationOf(one)?.id === conversation.id,
      )
      if (!next) return
      select(keyOf(next))
      what.focus()
    }
    read(what, source.view, conversation, agent.id, signal, other).catch((error: Error) => {
      if (!signal.aborted) what.replaceChildren(make('p', `It can’t be read. ${error.message}`))
    })
  } else ofRun(agent)
}

/** The conversation that an agent here is in. A ticket and a work item can have several. */
function conversationOf({ ref }: RunRow): Ref<'flab/conversation'> | undefined {
  const source = current()
  if (source?.kind === 'conversation') return source.ref
  const isOfMany = source?.kind === 'thing' || source?.kind === 'work'
  if (!isOfMany || ref?.connection !== 'local') return undefined
  return { connection: 'local', kind: 'flab/conversation', id: ref.id.split('/')[0] ?? '' }
}

/** A run keeps what the agent of a stage said, and not what its agents said. */
function ofRun(agent: RunRow) {
  if (agent.kind === 'run' || agent.kind === 'step') {
    const words =
      agent.kind === 'run' ? 'Its stages are below it on the map.' : 'No agent works on this stage.'
    what.replaceChildren(make('p', words))
    return
  }
  const run = runOf.get(keyOf(agent))
  const visit = run?.visits.find(({ agents }) => agents?.some((one) => keyOf(one) === keyOf(agent)))
  const said = agent.id === 'main' ? (visit?.said ?? []) : []
  const words = said.map((text) => Object.assign(make('p', visibly(text)), { className: 'words' }))
  const none =
    agent.id === 'main'
      ? 'It said nothing that the run has kept.'
      : 'A run keeps what the agent of a stage said, and not what the agents that it started said.'
  what.replaceChildren(...(words.length ? words : [make('p', none)]))
}

/** Flab goes to where it shows the run, which is where it asks about it. */
function toRun(agent: RunRow, words: string) {
  const button = make('button', words)
  button.type = 'button'
  button.onclick = () => {
    const run = runOf.get(keyOf(agent))
    if (run) void flab.show(run.ref)
  }
  return button
}

function describe(agent: RunRow) {
  title.textContent = visibly(agent.title || agent.role || 'Untitled agent')
  const by = all.find((one) => keyOf(one) === nameOf(agent.parent))
  const lines: Node[] = []
  if (by) lines.push(make('p', lineage(agent, visibly(by.title || by.role || 'another agent'))))
  const source = current()
  if (agent.kind === 'run') {
    if (agent.state === 'asking') {
      const box = make('div')
      box.className = 'asks'
      const words = make('p', 'The run asks you something. Flab asks you on the run.')
      box.append(words, toRun(agent, 'Show the question'))
      lines.push(box)
    } else lines.push(toRun(agent, 'Show the run'))
  } else if (agent.state === 'asking' && conversationOf(agent)) {
    const box = make('div')
    box.className = 'asks'
    const go = make('button', 'Show the question')
    go.type = 'button'
    // Only Flab's own part of the page can answer it.
    // What is shown when it's pressed, and not what was when the button was made.
    go.onclick = () => {
      const now = conversationOf(agent)
      if (now) void flab.show(now)
    }
    box.append(make('p', 'It asks you something. Flab asks you below the conversation.'), go)
    lines.push(box)
  }
  if (agent.cannot?.message) lines.push(make('p', `${agent.cannot.message}.`))
  // The same words stay as they are, so that the focus stays on the button.
  const now = [source?.ref.id, agent.id, ...lines.map((line) => (line as Node).textContent)].join(
    '\n',
  )
  if (about.dataset.said === now) return
  about.dataset.said = now
  about.replaceChildren(...lines)
}

close.onclick = () => {
  const row = place.querySelector<HTMLElement>('[aria-selected=true]')
  select(null)
  row?.focus()
}

async function load() {
  paintWhich()
  const source = current()
  if (source?.kind !== 'connection') map.change({ of: undefined })
  if (!source || source.kind === 'run' || source.kind === 'thing') say([], '', false)
  const now = source ? `${source.kind} ${source.ref.id}` : ''
  if (now !== shown) {
    shown = now
    all = []
    runOf = new Map()
    select(null)
    note.textContent = ''
    map.loading()
    say([], '', false)
  }
  if (!source) {
    note.textContent = 'Choose a conversation or a run, and its agents are here.'
    return map.show(undefined)
  }
  if (source.kind !== 'connection') {
    const empty = { thing: nothingWorks, work: nothingOnIt, conversation: noAgents, run: noAgents }
    map.change({ empty: empty[source.kind] })
  }
  try {
    let runs: Run[]
    let missing = ''
    if (source.kind === 'connection') {
      const found = await source.view.read(source.ref)
      if (shown !== now) return
      sayAsOf(found)
      map.change({ of: found.title })
      // Only an answer says that there is nothing.
      map.change({ empty: found.at ? nothingThere : noAgents })
      runs = []
      all = byUrgency(found.agents ?? [])
    } else if (source.kind === 'thing') {
      const found = await workingOn(source.view, source.ref)
      if (shown !== now) return
      runs = found.runs
      all = found.rows
    } else if (source.kind === 'work') {
      const found = await workingOnWork(source.view, source.ref, finished)
      if (shown !== now) return
      say(found.lines, '', false)
      runs = found.runs
      all = found.rows
    } else if (source.kind === 'run') {
      runs = [await source.view.read(source.ref)]
      if (shown !== now) return
      all = runs.flatMap((run) => runRows(run))
    } else {
      const conversation = await source.view.read(source.ref)
      // Without the runs, the agents are still there.
      const made = await runsFrom(source.view, source.ref.id, finished).catch((error: Error) => {
        missing = `The runs of this conversation can’t be read. ${error.message}`
        return []
      })
      if (shown !== now) return
      runs = made
      // Another look can go on meanwhile, so the list is put together before it takes the place.
      const found = conversation.started_elsewhere?.length
        ? await source.view.list('flab/connection', source.ref).catch(() => [])
        : []
      if (shown !== now) return
      sayBehind(found)
      all = [
        ...mapRows(conversation.agents ?? [], source.ref, runs),
        ...found.flatMap(({ agents = [] }) => agents),
      ]
    }
    runOf = new Map(
      runs.flatMap((run) => runRows(run).map((row) => [keyOf(row), run] as [string, Run])),
    )
    map.show(all)
    toTree()
    // Nothing is guessed about agents that nobody told of.
    note.textContent =
      missing ||
      (source.kind === 'conversation' && all.length === 1
        ? 'Only the agent that you talk to is here. Either it started no others, or its engine doesn’t tell Flab about them.'
        : '')
    const agent = all.find((one) => keyOf(one) === selected)
    if (agent) describe(agent)
    if (agent && runOf.has(keyOf(agent))) ofRun(agent)
  } catch (error) {
    map.fail(`The agents can’t be read. ${(error as Error).message}`, '', () => void load())
  }
}

/**
 * The trees of all that works on a ticket: the conversations that a person sent it to, and the runs
 * of the work items made from it or from one of those.
 */
async function workingOn(view: View, ticket: Ref<'flab/ticket'>) {
  const [{ url }, conversations, works] = await Promise.all([
    view.read(ticket),
    view.list('flab/conversation'),
    view.list('flab/work'),
  ])
  const talked = conversations.filter(({ works_on }) => works_on?.includes(url))
  const trees = await Promise.all(
    talked.map(async ({ ref }) => {
      const { agents = [] } = await view.read(ref)
      const runs = await runsFrom(view, ref.id, finished)
      return { runs, rows: mapRows(agents, ref, runs) }
    }),
  )
  const made = works.filter(
    ({ source }) => source?.kind.endsWith('/ticket') && 'url' in source && source.url === url,
  )
  const summaries = made.length ? await view.list('flab/run') : []
  const runs: Run[] = await Promise.all(
    summaries
      .filter(({ work }) => made.some(({ ref }) => ref.id === work?.id))
      .map(({ ref }) => view.read(ref)),
  )
  return {
    runs: [...trees.flatMap((tree) => tree.runs), ...runs],
    rows: [...trees.flatMap((tree) => tree.rows), ...runs.flatMap((run) => runRows(run))],
  }
}

/**
 * Somebody who asked for the map has the keyboard here, and the tree is what they asked for. A press
 * on a row brings the keyboard too, so nothing scrolls: the row would move away from the pointer.
 */
function toTree() {
  if (document.hasFocus() && document.activeElement === document.body)
    place
      .querySelector<HTMLElement>('[role=treeitem][tabindex="0"]')
      ?.focus({ preventScroll: true })
}
addEventListener('focus', toTree)
// WebKit doesn't let a tool that nobody has used move the keyboard to a row by itself, so a new map
// has it on none. There the first of these keys brings it to the tree.
addEventListener('keydown', (event) => {
  if (event.ctrlKey || event.altKey || event.metaKey) return
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
  if (document.activeElement !== document.body) return
  toTree()
  if (document.activeElement !== document.body) event.preventDefault()
})

/** The connections, which also say whether there is a choice to show. */
async function readNames(view: View) {
  list = view
  connections = await view.list('flab/connection').catch(() => connections)
  paintWhich()
}

// Last, because these call back at once, and need all of the above.
for (const kind of ['conversation', 'run', 'connection', 'thing', 'work'] as const) {
  flab.watch(kind, (ref, view) => {
    const was = current()
    const before = sources[kind]
    sources[kind] = ref ? ({ kind, ref, view } as Source) : null
    if (kind === 'conversation' && ref?.connection === 'local')
      lastHere = ref as Ref<'flab/conversation'>
    // What is read has to be told to the view that goes on.
    if (followed?.kind === kind) {
      followed = { ...followed, view } as Source
    }
    if (ref && before?.ref.id !== ref.id) {
      if (ref.kind === 'flab/conversation' && ref.connection !== 'local') follow(ref, view, was)
      else {
        latest = kind
        followed = undefined
        if (kind === 'conversation') home = undefined
      }
    }
    if (kind === 'connection') void readNames(view)
    void load()
  })
}

/**
 * The conversation panel shows one of a connection. The map that it was opened from stays, so that
 * there is a way on. Any other one is followed with all that its connection has.
 */
function follow({ connection, id }: Ref, view: View, was: Source | null | undefined) {
  latest = 'conversation'
  const to = connections.find(({ ref }) => ref.id === connection)
  if (home?.opened === `${connection} ${id}`)
    followed = { kind: 'conversation', ref: home.ref, view }
  else if (was?.kind === 'connection') followed = was
  else followed = to && list ? { kind: 'connection', ref: to.ref, view: list } : undefined
}
