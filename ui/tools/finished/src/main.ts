import '@forkline/flab-tool/base.css'
import './style.css'
import {
  asTimePasses,
  connect,
  dateOf,
  type Facts,
  format,
  inWords,
  list,
  moment,
  type Outcome,
  type Run,
  readFacts,
  readWhen,
  type Since,
  sinceYouLooked,
  startOfDay,
  type View,
  visibly,
} from '@forkline/flab-tool'

interface Row {
  id: string
  title: string
  note: string
  state: string
  /** The run may have finished its work item. */
  canClose: boolean
  outcome: Outcome
}
/**
 * All day long, this shows what came out since the last look on an earlier day. So a reload doesn't
 * take it away, and nobody has to say that they have seen it.
 */
interface Looked {
  /** The day of the last look, such as `2026-12-24`. */
  day: string
  /** What happened after this moment is shown on that day. */
  since: number
  /** The last look. */
  at: number
}
/** Claude's cloud is only known from pull requests. Said to who has had one, until they close it. */
interface Claude {
  seen?: boolean
  closed?: boolean
}
const often = 5 * 60_000
/** So many runs are read for their branch and checks. */
const mostRead = 100

const flab = await connect()
const make = <K extends keyof HTMLElementTagNameMap>(tag: K, id = '', className = '') =>
  Object.assign(document.createElement(tag), { id, className })
const words = make('p', 'since', 'small quiet')
words.textContent = 'Loading…'
words.setAttribute('role', 'status')
const place = make('div')
const left = make('button', 'left', 'flab-button')
left.type = 'button'
const leftPlace = make('div')
const gapsLine = make('p', 'gaps', 'small quiet')
gapsLine.setAttribute('role', 'status')
const claudeLine = make('p', 'claude', 'small quiet')
const dismiss = make('button', '', 'flab-button')
dismiss.type = 'button'
dismiss.textContent = 'Don’t say this again'
claudeLine.append('Of Claude’s cloud, Flab sees only what reached a pull request. ', dismiss)
document.body.append(words, place, left, leftPlace, gapsLine, claudeLine)

const listOf = (at: Element, label: string, first: number) => {
  const rows = list<Row>(at, {
    label,
    first,
    actions: [{ name: 'close', title: 'Close the work item', when: 'canClose' }],
    onSelect({ outcome: { url, ref } }) {
      rows.change({ selected: null })
      void (url ? flab.open(url) : flab.show(ref))
    },
    async onAction(_, { outcome: { closable } }) {
      const done = closable && (await flab.request('flab/work.close', closable))
      if (done && 'reason' in done && done.reason) words.textContent = done.reason
    },
  })
  return rows
}
const rows = listOf(place, 'Since you looked', 10)
const nothing = listOf(leftPlace, 'What left nothing', 10)
for (const one of [place, left, leftPlace, gapsLine, claudeLine]) one.hidden = true

let facts: Facts | undefined
let gaps = ''
let looked: Looked | undefined
let claude: Claude = {}
let isOpen = false
/** What has ended doesn't change, so it is read once. */
const details = new Map<string, Run>()
/** Whether the panel is on the screen. Another workspace takes it away. */
let isSeen = false
new IntersectionObserver((entries) => {
  isSeen = entries.at(-1)?.isIntersecting ?? false
  if (facts) draw()
}).observe(document.body)

flab.watch(async (_, view) => {
  const kinds = [
    'flab/run',
    'flab/work',
    'flab/conversation',
    'flab/ticket',
    'flab/connection',
  ] as const
  const [read, kept, said] = await Promise.all([
    readFacts(view, kinds),
    looked ?? flab.store.get<Looked>('looked').catch(() => undefined),
    flab.store.get<Claude>('claude').catch(() => undefined),
  ])
  ;({ facts, gaps } = read)
  looked = kept
  claude = { ...claude, ...said }
  draw()
  await readRuns(view)
  draw()
})
asTimePasses(() => facts && draw())

async function readRuns(view: View) {
  const { since } = look(Date.now())
  const ended = (facts?.runs ?? []).filter(
    (run) => run.state === 'finished' && !details.has(run.ref.id) && timeOf(run.ended) > since,
  )
  // Without it, the row still says how the run ended.
  await Promise.allSettled(
    ended.slice(0, mostRead).map(async ({ ref }) => details.set(ref.id, await view.read(ref))),
  )
}

const timeOf = (text: string | undefined) => readWhen(text)?.start ?? 0

function look(now: number): Looked {
  const day = dateOf(now)
  const yesterday = startOfDay(now, -1)
  // The first time, or the clock was wrong.
  if (!looked || looked.at > now + often) return { day, since: yesterday, at: now }
  if (looked.day !== day) return { day, since: looked.at, at: now }
  return isSeen && now - looked.at >= often ? { ...looked, at: now } : looked
}

function draw() {
  const now = Date.now()
  const next = look(now)
  if (next !== looked) {
    looked = next
    void flab.store.set('looked', looked).catch(() => {})
  }
  const { since } = next
  const found = sinceYouLooked({ ...facts, details }, since, now)
  show(found, since, now)
  sayClaude()
}

function show({ rows: outcomes, nothing: empty }: Since, since: number, now: number) {
  const missing = [gaps, ...unseen(since, now)].filter(Boolean).join(' ')
  gapsLine.textContent = missing
  gapsLine.hidden = !missing
  const start = moment(new Date(since).toISOString())
  const none = missing
    ? `Flab knows of nothing that came out since ${start}.`
    : `Nothing came out since ${start}.`
  words.textContent = outcomes.length || empty.length ? `Since ${start}` : none
  place.hidden = outcomes.length === 0
  rows.show(outcomes.map(rowOf))
  left.hidden = empty.length === 0
  left.textContent = `${empty.length} left nothing`
  left.setAttribute('aria-expanded', String(isOpen))
  leftPlace.hidden = !isOpen || empty.length === 0
  nothing.show(empty.map(rowOf))
}

left.onclick = () => {
  isOpen = !isOpen
  draw()
}

/** What no source failed to answer, and Flab still can't see. */
function unseen(since: number, now: number) {
  const { agents = [], connections = [], conversations = [] } = facts ?? {}
  const lines: string[] = []
  for (const { title, back_days: days } of agents) {
    if (days && since < now - days * 86_400_000) {
      lines.push(`“${visibly(title)}” is read only ${days} days back, so older ends aren’t here.`)
    }
  }
  const open = connections.filter(({ only_open }) => only_open)
  if (open.length) {
    const names = inWords(open.map(({ title }) => `“${visibly(title)}”`))
    const give = open.length === 1 ? 'gives' : 'give'
    lines.push(`${names} ${give} only open pull requests, so merged and closed ones aren’t here.`)
  }
  if (conversations.length >= 500) lines.push('Only the newest 500 conversations are here.')
  return lines
}

function sayClaude() {
  if (!claude.seen && facts?.tickets?.some(({ made_by }) => made_by === 'claude')) {
    claude = { ...claude, seen: true }
    void flab.store.set('claude', claude).catch(() => {})
  }
  claudeLine.hidden = !claude.seen || !!claude.closed
}

dismiss.onclick = () => {
  claude = { ...claude, closed: true }
  void flab.store.set('claude', claude).catch(() => {})
  sayClaude()
}

function rowOf(outcome: Outcome): Row {
  const { key, title, at, said, state, closable } = outcome
  return {
    id: key,
    title,
    note: [format(at, { format: 'time' }), ...said].join(' · '),
    state,
    canClose: !!closable,
    outcome,
  }
}
