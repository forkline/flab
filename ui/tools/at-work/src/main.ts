import '@forkline/flab-tool/base.css'
import './style.css'
import {
  asTimePasses,
  connect,
  type Facts,
  factsIn,
  list,
  type Ref,
  readFacts,
  visibly,
} from '@forkline/flab-tool'

/** What the person reads on the right of each row. */
interface Row {
  key: string
  title: string
  note: string
  state: string
  ref: Ref
  url?: string
}

/** The rest is one press away. */
const first = 8

const flab = await connect<{ inputs: { repository: 'flab/repository' } }>()
const summary = document.createElement('p')
summary.setAttribute('role', 'status')
const place = document.createElement('div')
const gapsLine = document.createElement('p')
gapsLine.id = 'gaps'
gapsLine.className = 'small quiet'
gapsLine.setAttribute('role', 'status')
document.body.append(summary, place, gapsLine)

const rows = list<Row>(place, {
  label: 'At work',
  id: 'key',
  first,
  onSelect: ({ ref, url }) => {
    // It's a way to go there and not a choice, so nothing stays selected.
    rows.change({ selected: null })
    void (url ? flab.open(url) : flab.show(ref))
  },
})
place.hidden = true
summary.textContent = 'Loading…'

let facts: Facts = {}
let gaps = ''
let isLoaded = false

flab.watch('repository', async (repository, view) => {
  const read = await readFacts(view, ['flab/run', 'flab/conversation', 'flab/connection'])
  facts = factsIn(read.facts, repository?.id)
  gaps = read.gaps
  isLoaded = true
  draw()
})
asTimePasses(() => isLoaded && draw())

function working(): Row[] {
  const { conversations = [], runs = [], agents = [] } = facts
  const there = agents.flatMap((connection) =>
    (connection.agents ?? [])
      .filter(({ state }) => state === 'working' || state === 'starting' || state === 'waiting')
      .map((agent): Row => {
        const { ref, id, title, url, state } = agent as typeof agent & { url?: string }
        const at = ref?.connection ?? connection.ref.id
        return {
          key: `agent ${at} ${ref?.id ?? id}`,
          title: title ? visibly(title) : 'An agent',
          note: `Agent on ${visibly(connection.title)}`,
          state: state === 'waiting' ? 'Waits' : 'Works',
          ref: { connection: at, kind: 'flab/conversation', id: ref?.id ?? id },
          ...(url && { url }),
        }
      }),
  )
  return [
    ...conversations
      .filter(({ state }) => state === 'working')
      .map(({ ref, title }): Row => {
        return {
          key: `conversation ${ref.id}`,
          title,
          note: 'Conversation',
          state: 'Works',
          ref,
        }
      }),
    ...runs
      .filter(({ state }) => state === 'running' || state === 'queued')
      .map(({ ref, title, state }): Row => {
        return {
          key: `run ${ref.id}`,
          title,
          note: 'Run',
          state: state === 'queued' ? 'Waits' : 'Works',
          ref,
        }
      }),
    ...there,
  ]
}

function draw() {
  const all = working()
  summary.textContent = all.length
    ? `${all.length} at work.`
    : gaps
      ? 'Flab knows of nothing that works.'
      : 'Nothing works right now.'
  gapsLine.textContent = gaps
  gapsLine.hidden = !gaps
  place.hidden = all.length === 0
  rows.show(all)
}
